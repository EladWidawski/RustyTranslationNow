//! Microphone -> engine -> virtual microphone, on one thread that never waits for the network.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::{mpsc as std_mpsc, Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use tokio::sync::{mpsc, watch};

use crate::audio::{Input, Output, Want};
use crate::dsp::{self, Gate, Player, Resampler, FRAME, RATE};
use crate::engine::{self, Cloud, Event, Mode};
use crate::settings::{self, Settings, Usage};
use crate::{hybrid, lang, local};

pub const TRANSLATE: u8 = 0;
pub const PASS: u8 = 1;
pub const MUTE: u8 = 2;

/// Messages to the window.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    Status(&'static str),
    Text { kind: &'static str, text: String, mode: Mode },
    Latency(f32),
    Steps([f32; 5]),
    Notice(String),
    Error { code: String, detail: String, incoming: bool },
}

pub type Notify = Arc<dyn Fn(Out) + Send + Sync>;

pub struct Shared {
    pub settings: RwLock<Settings>,
    pub usage: Mutex<Usage>,
    pub mode: AtomicU8,
    pub ptt: AtomicBool,
    mic_level: AtomicU32,
    out_level: AtomicU32,
    behind: AtomicU32,
}

fn put(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Relaxed);
}

impl Shared {
    pub fn new(settings: Settings) -> Arc<Self> {
        let quiet = || AtomicU32::new((-100f32).to_bits());
        Arc::new(Self { settings: RwLock::new(settings), usage: Mutex::new(Usage::load()),
            mode: AtomicU8::new(TRANSLATE), ptt: AtomicBool::new(false),
            mic_level: quiet(), out_level: quiet(), behind: AtomicU32::new(0) })
    }

    /// Microphone and output in dB, and seconds of translation waiting to be played.
    pub fn levels(&self) -> (f32, f32, f32) {
        let get = |a: &AtomicU32| f32::from_bits(a.load(Relaxed));
        (get(&self.mic_level), get(&self.out_level), get(&self.behind))
    }
}

/// Cuts speech into blocks for an engine and stops during long silence, which saves quota.
pub struct Feeder {
    resampler: Resampler,
    block: usize,
    seconds: f64,
    rest: Vec<f32>,
    before: VecDeque<[f32; FRAME]>,
    silent: u32,
    send: mpsc::Sender<Vec<i16>>,
}

const IDLE: u32 = 1000; // 10 s of frames
const BEFORE: usize = 20; // 200 ms

impl Feeder {
    pub fn new(rate: usize, block_ms: usize, send: mpsc::Sender<Vec<i16>>) -> Self {
        Self { resampler: Resampler::new(RATE, rate), block: rate * block_ms / 1000,
               seconds: block_ms as f64 / 1000.0, rest: vec![],
               before: VecDeque::new(), silent: IDLE, send }
    }

    /// Returns how many seconds were sent.
    pub fn feed(&mut self, frame: &[f32; FRAME], open: bool, opened: bool) -> f64 {
        if opened {
            while let Some(f) = self.before.pop_front() {
                self.resampler.process(&f, &mut self.rest);
            }
        }
        if open {
            self.silent = 0;
            self.resampler.process(frame, &mut self.rest);
        } else {
            if self.before.len() == BEFORE {
                self.before.pop_front();
            }
            self.before.push_back(*frame);
            if self.silent >= IDLE {
                return 0.0;
            }
            self.silent += 1;
            self.resampler.process(&[0.0; FRAME], &mut self.rest);
        }
        let mut sent = 0.0;
        while self.rest.len() >= self.block {
            let _ = self.send.try_send(dsp::to_i16(&self.rest[..self.block]));
            self.rest.drain(..self.block);
            sent += self.seconds;
        }
        sent
    }
}

struct Running {
    stop: watch::Sender<bool>,
    current: Arc<AtomicBool>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.current.store(false, Relaxed); // late messages of a replaced engine are ignored
        let _ = self.stop.send(true);
    }
}

enum Command {
    Voice(Vec<i16>, usize),
    Restart,
    Devices,
    Clear,
    Stop,
}

pub struct Pipeline {
    shared: Arc<Shared>,
    commands: std_mpsc::Sender<Command>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Pipeline {
    /// Opens the devices and starts. Fails with a code: no_mic, no_cable, no_key, language, device.
    pub fn start(shared: Arc<Shared>, runtime: tokio::runtime::Handle, notify: Notify) -> Result<Self> {
        let (tx, rx) = std_mpsc::channel();
        let (ready_tx, ready_rx) = std_mpsc::channel();
        let (inner, own) = (shared.clone(), tx.clone());
        let thread = std::thread::Builder::new().name("sound".into()).spawn(move || {
            raise_priority();
            match Worker::new(inner, runtime, notify, own) {
                Ok(mut w) => {
                    let _ = ready_tx.send(Ok(()));
                    w.run(rx);
                }
                Err(e) => { let _ = ready_tx.send(Err(e)); }
            }
        })?;
        ready_rx.recv().map_err(|_| anyhow!("device"))??;
        Ok(Self { shared, commands: tx, thread: Some(thread) })
    }

    /// New language, engine or key.
    pub fn restart_engine(&self) {
        let _ = self.commands.send(Command::Restart);
    }

    /// New microphone, headphones or virtual microphone.
    pub fn reopen_devices(&self) {
        let _ = self.commands.send(Command::Devices);
    }

    pub fn set_mode(&self, mode: u8) {
        self.shared.mode.store(mode, Relaxed);
        let _ = self.commands.send(Command::Clear);
    }

    pub fn finished(&self) -> bool {
        self.thread.as_ref().is_none_or(|t| t.is_finished())
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.shared.usage.lock().unwrap().save();
        put(&self.shared.mic_level, -100.0);
        put(&self.shared.out_level, -100.0);
        put(&self.shared.behind, 0.0);
    }
}

#[cfg(windows)]
fn raise_priority() {
    use windows_sys::Win32::System::Threading::*;
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
}

#[cfg(not(windows))]
fn raise_priority() {}

struct Devices {
    mic: Input,
    mic_rate: Resampler,
    out: Output,
    out_rate: Resampler,
    monitor: Option<(Output, Resampler)>,
    friends: Option<(Input, Resampler)>,
}

/// Not on a Mac yet: opening the sound that it plays took minutes there and then failed.
fn hears_others(s: &Settings) -> bool {
    s.incoming && s.engine != "local" && !cfg!(target_os = "macos")
}

impl Devices {
    fn open(s: &Settings) -> Result<Self> {
        crate::virtual_mic::prepare();
        let mic = Input::open(Want::Named(&s.mic))?;
        let out = Output::open(Want::Virtual(&s.virtual_out))?;
        let monitor = if s.monitor {
            let m = Output::open(Want::Named(&s.headphones))?;
            (m.name != out.name).then(|| { let r = m.rate; (m, Resampler::new(RATE, r)) })
        } else { None };
        let friends = if hears_others(s) {
            let f = Input::loopback(&s.headphones)?;
            let r = f.rate;
            Some((f, Resampler::new(r, RATE)))
        } else { None };
        Ok(Self { mic_rate: Resampler::new(mic.rate, RATE), mic, out_rate: Resampler::new(RATE, out.rate), out,
                  monitor, friends })
    }

    fn alive(&self) -> bool {
        self.mic.alive() && self.out.alive() && self.monitor.as_ref().is_none_or(|m| m.0.alive())
            && self.friends.as_ref().is_none_or(|f| f.0.alive())
    }
}

struct Worker {
    shared: Arc<Shared>,
    runtime: tokio::runtime::Handle,
    notify: Notify,
    commands: std_mpsc::Sender<Command>,
    s: Settings,
    devices: Option<Devices>,
    lost: Option<Instant>,
    engine: Option<Running>,
    feeder: Option<Feeder>,
    friends: Option<(Running, Feeder, Gate)>,
    voice: Player,
    voice_rate: (usize, Resampler),
    original: Player,
    gate: Gate,
    denoiser: Box<nnnoiseless::DenoiseState<'static>>,
    spoke_at: Option<Instant>,
    unsaved: f64,
}

impl Worker {
    fn new(shared: Arc<Shared>, runtime: tokio::runtime::Handle, notify: Notify,
           commands: std_mpsc::Sender<Command>) -> Result<Self> {
        let s = shared.settings.read().unwrap().clone();
        let mut w = Self { devices: Some(Devices::open(&s)?), s, shared, runtime, notify, commands, lost: None,
            engine: None, feeder: None, friends: None, voice: Player::new(60),
            voice_rate: (24_000, Resampler::new(24_000, RATE)), original: Player::new(20), gate: Gate::default(),
            denoiser: nnnoiseless::DenoiseState::new(), spoke_at: None, unsaved: 0.0 };
        w.start_engine()?;
        Ok(w)
    }

    fn cloud(&self, source: &str, target: &str, echo: bool) -> Result<Cloud> {
        let key = settings::key(&self.s.engine);
        if key.is_empty() {
            return Err(anyhow!("no_key"));
        }
        lang::target_code(&self.s.engine, target).ok_or_else(|| anyhow!("language"))?;
        Ok(Cloud { engine: self.s.engine.clone(), key, source: source.into(), target: target.into(), echo,
                   clone_voice: self.s.clone_voice, url: if cfg!(debug_assertions) { std::env::var("RUSTYTRANSLATIONNOW_TEST_URL").ok() } else { None } })
    }

    fn start_engine(&mut self) -> Result<()> {
        self.engine = None;
        self.feeder = None;
        self.friends = None;
        self.voice.clear();
        self.spoke_at = None;
        let current = Arc::new(AtomicBool::new(true));
        let (stop, stop_rx) = watch::channel(false);
        let (alive, notify, commands) = (current.clone(), self.notify.clone(), self.commands.clone());
        let sink: engine::Sink = Arc::new(move |e| {
            if !alive.load(Relaxed) {
                return;
            }
            match e {
                Event::Connecting => notify(Out::Status("connecting")),
                Event::Ready => notify(Out::Status("ready")),
                Event::Reconnecting => notify(Out::Status("reconnecting")),
                Event::Audio(pcm, rate) => { let _ = commands.send(Command::Voice(pcm, rate)); }
                Event::Text { target, text, mode } =>
                    notify(Out::Text { kind: if target { "target" } else { "source" }, text, mode }),
                Event::Steps(steps) => notify(Out::Steps(steps)),
                Event::Notice(code) => notify(Out::Notice(code)),
                Event::Failed(code, detail) => notify(Out::Error { code, detail, incoming: false }),
            }
        });
        if self.s.engine == "local" {
            lang::target_code("local", &self.s.target).ok_or_else(|| anyhow!("language"))?;
            let (tx, rx) = mpsc::channel(300);
            self.feeder = Some(Feeder::new(16_000, 40, tx));
            self.runtime.spawn(local::run(self.s.clone(), rx, stop_rx, sink));
        } else {
            let cloud = self.cloud(&self.s.source, &self.s.target, self.s.echo)?;
            let (tx, rx) = mpsc::channel(4000 / cloud.block_ms());
            self.feeder = Some(Feeder::new(cloud.input_rate(), cloud.block_ms(), tx));
            self.runtime.spawn(hybrid::run(cloud, self.s.clone(), rx, stop_rx, sink, false));
        }
        self.engine = Some(Running { stop, current });
        if hears_others(&self.s) {
            self.start_friends()?;
        }
        Ok(())
    }

    /// Captions for what others say: the same engine, in the other direction, without its voice.
    fn start_friends(&mut self) -> Result<()> {
        if lang::target_code(&self.s.engine, &self.s.source).is_none() {
            (self.notify)(Out::Error { code: "language".into(), detail: String::new(), incoming: true });
            return Ok(());
        }
        let cloud = self.cloud(&self.s.target, &self.s.source, false)?;
        let current = Arc::new(AtomicBool::new(true));
        let (stop, stop_rx) = watch::channel(false);
        let (alive, notify) = (current.clone(), self.notify.clone());
        let sink: engine::Sink = Arc::new(move |e| if alive.load(Relaxed) {
            match e {
                Event::Text { target: true, text, mode } => notify(Out::Text { kind: "incoming", text, mode }),
                Event::Failed(code, detail) => notify(Out::Error { code, detail, incoming: true }),
                _ => {}
            }
        });
        let (tx, rx) = mpsc::channel(4000 / cloud.block_ms());
        let feeder = Feeder::new(cloud.input_rate(), cloud.block_ms(), tx);
        self.runtime.spawn(engine::run(cloud, rx, stop_rx, sink));
        self.friends = Some((Running { stop, current }, feeder, Gate::default()));
        Ok(())
    }

    fn fail(&self, e: anyhow::Error) {
        (self.notify)(Out::Error { code: e.to_string(), detail: String::new(), incoming: false });
    }

    fn run(&mut self, commands: std_mpsc::Receiver<Command>) {
        let (mut mic, mut friends, mut raw) = (vec![], vec![], vec![]);
        loop {
            // Waiting on the channel, not sleeping: translated speech is handled at once.
            let mut next = commands.recv_timeout(Duration::from_millis(3));
            while let Ok(command) = next {
                match command {
                    Command::Stop => return,
                    Command::Voice(pcm, rate) => self.on_voice(&pcm, rate),
                    Command::Clear => { self.voice.clear(); self.original.clear(); }
                    Command::Restart => {
                        self.s = self.shared.settings.read().unwrap().clone();
                        if let Err(e) = self.start_engine() { self.fail(e); return; }
                    }
                    Command::Devices => {
                        self.s = self.shared.settings.read().unwrap().clone();
                        self.devices = None;
                        self.lost = Some(Instant::now() - Duration::from_secs(9));
                    }
                }
                next = commands.try_recv().map_err(|_| std_mpsc::RecvTimeoutError::Timeout);
            }
            if let Ok(s) = self.shared.settings.try_read() {
                if *s != self.s {
                    self.s = s.clone();
                }
            }
            self.watch_devices();
            let Some(d) = &mut self.devices else { continue };
            raw.clear();
            d.mic.read(&mut raw);
            d.mic_rate.process(&raw, &mut mic);
            if let Some((input, rate)) = &mut d.friends {
                raw.clear();
                input.read(&mut raw);
                rate.process(&raw, &mut friends);
            }
            for frame in drain(&mut mic) {
                self.on_mic(&frame);
            }
            for frame in drain(&mut friends) {
                self.on_friends(frame);
            }
            self.play();
            if self.unsaved > 0.0 {
                let mut usage = self.shared.usage.lock().unwrap();
                usage.add(&self.s.engine, self.unsaved);
                self.unsaved = 0.0;
                let limit = self.s.daily_limit as f64 * 60.0;
                if limit > 0.0 && settings::price(&self.s.engine).is_some() && usage.of(&self.s.engine) >= limit {
                    drop(usage);
                    self.fail(anyhow!("limit"));
                    return;
                }
            }
        }
    }

    /// Unplugged headphones or a changed default device: open everything again, once a second.
    fn watch_devices(&mut self) {
        if self.devices.as_ref().is_some_and(|d| !d.alive()) {
            self.devices = None;
            self.lost = Some(Instant::now() - Duration::from_millis(700));
            (self.notify)(Out::Status("device_lost"));
        }
        if self.devices.is_none() && self.lost.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.lost = Some(Instant::now());
            match Devices::open(&self.s) {
                Ok(d) => {
                    self.devices = Some(d);
                    self.lost = None;
                    (self.notify)(Out::Status("device_back"));
                    if hears_others(&self.s) && self.friends.is_none() {
                        let _ = self.start_friends();
                    } else if !self.s.incoming {
                        self.friends = None;
                    }
                }
                Err(e) => {
                    log::warn!("devices: {e}");
                    (self.notify)(Out::Status("device_lost"));
                }
            }
        }
    }

    fn on_mic(&mut self, frame: &[f32; FRAME]) {
        let level = dsp::db(frame);
        put(&self.shared.mic_level, level);
        let (mut sound, mut clean) = (*frame, *frame);
        let mut speech = level > self.s.gate_db;
        if self.s.denoise {
            let scaled = frame.map(|v| v * 32768.0);
            let likely = self.denoiser.process_frame(&mut sound, &scaled);
            sound.iter_mut().for_each(|v| *v /= 32768.0);
            speech &= likely > if self.gate.open { 0.3 } else { 0.6 };
            clean = sound;
            // Speech recognition hears worse through the filter. It only decides when someone speaks.
            if self.s.engine == "local" { sound = *frame; }
        }
        let ptt = self.s.ptt.then(|| self.shared.ptt.load(Relaxed));
        let opened = self.gate.update(speech, ptt);
        let mode = self.shared.mode.load(Relaxed);
        if mode == PASS || (mode == TRANSLATE && self.s.original_mix > 0.0) {
            self.original.push(if self.gate.open { &clean } else { &[0.0; FRAME] });
        }
        if mode == TRANSLATE {
            if opened {
                self.spoke_at = Some(Instant::now());
            }
            if let Some(f) = &mut self.feeder {
                let sent = f.feed(&sound, self.gate.open, opened);
                if self.s.engine != "local" { self.unsaved += sent; }
            }
        }
    }

    fn on_friends(&mut self, mut frame: [f32; FRAME]) {
        if self.s.monitor && self.voice.seconds() + self.original.seconds() > 0.0 {
            frame = [0.0; FRAME]; // our own sound in the headphones is not a friend
        }
        if let Some((_, feeder, gate)) = &mut self.friends {
            let opened = gate.update(dsp::db(&frame) > -55.0, None);
            self.unsaved += feeder.feed(&frame, gate.open, opened);
        }
    }

    fn on_voice(&mut self, pcm: &[i16], rate: usize) {
        if self.shared.mode.load(Relaxed) != TRANSLATE {
            return;
        }
        if self.voice_rate.0 != rate {
            self.voice_rate = (rate, Resampler::new(rate, RATE));
        }
        let mut sound = vec![];
        self.voice_rate.1.process(&dsp::to_f32(pcm), &mut sound);
        if dsp::db(&sound) > -45.0 {
            // The local engine reports its own, exact times.
            if let Some(t) = self.spoke_at.take().filter(|_| self.s.engine != "local") {
                (self.notify)(Out::Latency(t.elapsed().as_secs_f32()));
            }
        }
        self.voice.push(&sound);
    }

    fn play(&mut self) {
        let mode = self.shared.mode.load(Relaxed);
        let Some(d) = &mut self.devices else { return };
        let mut buffer = vec![];
        while d.out.hungry() {
            let mut voice = [0f32; FRAME];
            self.voice.mix_into(&mut voice);
            let mut original = [0f32; FRAME];
            self.original.mix_into(&mut original);
            let mix = if mode == PASS { 1.0 } else { self.s.original_mix };
            let mut out = [0f32; FRAME];
            for i in 0..FRAME {
                voice[i] += original[i] * mix;
                out[i] = soft(voice[i] * self.s.output_volume);
            }
            put(&self.shared.out_level, dsp::db(&out));
            buffer.clear();
            d.out_rate.process(&out, &mut buffer);
            d.out.write(&buffer);
            // The user hears what the others hear, in every mode.
            if let Some((monitor, rate)) = &mut d.monitor {
                voice.iter_mut().for_each(|v| *v = soft(*v * self.s.monitor_volume));
                buffer.clear();
                rate.process(&voice, &mut buffer);
                monitor.follow(&buffer);
            }
        }
        put(&self.shared.behind, self.voice.seconds());
    }
}

/// Leaves normal levels alone and rounds peaks off instead of cutting them.
fn soft(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.8 { x } else { x.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh()) }
}

fn drain(buffer: &mut Vec<f32>) -> Vec<[f32; FRAME]> {
    let n = buffer.len() / FRAME;
    let frames = buffer.chunks_exact(FRAME).map(|c| c.try_into().unwrap()).collect();
    buffer.drain(..n * FRAME);
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feeder_adds_the_start_of_the_word_and_rests_in_silence() {
        let (tx, mut rx) = mpsc::channel(10_000);
        let mut f = Feeder::new(16_000, 40, tx);
        let mut count = move || { let mut n = 0; let mut last = vec![]; while let Ok(b) = rx.try_recv() { n += 1; last = b; } (n, last) };
        let loud = [0.5; FRAME];
        for _ in 0..50 { assert_eq!(f.feed(&loud, false, false), 0.0); }
        assert_eq!(count().0, 0);
        let mut sent = 0.0;
        for i in 0..100 { sent += f.feed(&loud, true, i == 0); }
        assert!((1.1..=1.21).contains(&sent), "{sent}");
        let (n, last) = count();
        assert!((28..=30).contains(&n) && last.len() == 640, "{n}");
        for _ in 0..3000 { f.feed(&loud, false, false); }
        let (n, last) = count();
        assert!((248..=252).contains(&n), "{n}");
        assert!(last.iter().all(|v| *v == 0));
    }

    #[test]
    fn soft_limit() {
        assert_eq!(soft(0.5), 0.5);
        assert!(soft(5.0) <= 1.0 && soft(-5.0) >= -1.0);
    }
}
