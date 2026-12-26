//! The full check: a recorded sentence goes to the engine that the user chose, its translation is
//! played into the virtual microphone, and is recorded again from the side that calls listen to.
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, watch};

use crate::audio::{self, Input, Output, Want};
use crate::check::Item;
use crate::dsp::{self, Resampler, RATE};
use crate::engine::{self, Cloud, Event};
use crate::settings::Settings;
use crate::transcript::Transcript;
use crate::{hybrid, lang, local};

/// The steps, in order. The window shows them all from the start.
pub const STEPS: [&str; 5] = ["f_connect", "f_heard", "f_said", "f_voice", "f_cable"];

/// Computer voices, 16 kHz PCM16: nobody's real voice is in the app. Other languages are
/// checked with the English sentence.
const SENTENCES: [(&str, &[u8]); 2] =
    [("he", include_bytes!("../speech/he.pcm")), ("en", include_bytes!("../speech/en.pcm"))];
const SENTENCE_RATE: usize = 16_000;
const AUDIBLE: f32 = -45.0;

fn step(id: &'static str, status: &'static str, why: &str, info: impl Into<String>) -> Item {
    Item { id, status, why: why.into(), info: info.into(), scope: "full" }
}

/// The recorded sentence, its language, and a language to translate it to.
fn sentence(engine: &str, source: &str, target: &str) -> (&'static str, Vec<f32>, String) {
    let (code, bytes) = SENTENCES.iter().find(|s| s.0 == source).unwrap_or(&SENTENCES[1]);
    let pcm: Vec<i16> = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    let target = if target != *code && lang::target_code(engine, target).is_some() { target }
                 else if *code == "en" { "es" } else { "en" };
    (code, dsp::to_f32(&pcm), target.into())
}

#[derive(Default)]
struct Reply {
    connected: Option<f32>,
    heard: String,
    said: String,
    /// 48 kHz, from the first audible moment.
    voice: Vec<f32>,
    /// Seconds from the start of the sentence to the start of the translated voice.
    delay: Option<f32>,
    failed: Option<(String, String)>,
    sent: f64,
}

/// Speaks the sentence to a running engine at normal speed, and collects what comes back.
async fn talk(mut events: mpsc::UnboundedReceiver<Event>, audio: mpsc::Sender<Vec<i16>>, blocks: Vec<Vec<i16>>,
              block_ms: usize, patience: (Duration, Duration), now: &(dyn Fn(usize) + Sync)) -> Reply {
    let mut r = Reply::default();
    let started = Instant::now();
    loop {
        match tokio::time::timeout(patience.0.saturating_sub(started.elapsed()), events.recv()).await {
            Ok(Some(Event::Ready)) => break,
            Ok(Some(Event::Failed(code, detail))) => { r.failed = Some((code, detail)); return r; }
            Ok(Some(_)) => {}
            Ok(None) | Err(_) => { r.failed = Some(("slow".into(), String::new())); return r; }
        }
    }
    r.connected = Some(started.elapsed().as_secs_f32());
    now(1);
    let mut text = Transcript::default();
    let mut tick = tokio::time::interval(Duration::from_millis(block_ms as u64));
    let (spoke, speech) = (Instant::now(), blocks.len());
    let quiet = vec![0i16; blocks.first().map_or(0, Vec::len)];
    let mut blocks = blocks.into_iter();
    let mut last: Option<Instant> = None;
    let mut rate: Option<(usize, Resampler)> = None;
    let end = Duration::from_millis((speech * block_ms) as u64) + patience.1;
    while spoke.elapsed() < end && !last.is_some_and(|t| t.elapsed() > Duration::from_millis(1800)) {
        tokio::select! {
            _ = tick.tick() => {
                if audio.try_send(blocks.next().unwrap_or_else(|| quiet.clone())).is_ok() {
                    r.sent += block_ms as f64 / 1000.0;
                }
            }
            e = events.recv() => match e {
                Some(Event::Text { target, text: t, mode }) => {
                    text.add(if target { "target" } else { "source" }, &t, mode);
                    now(if target { 3 } else { 2 });
                }
                Some(Event::Audio(pcm, hz)) => {
                    if rate.as_ref().is_none_or(|x| x.0 != hz) { rate = Some((hz, Resampler::new(hz, RATE))); }
                    let mut sound = vec![];
                    rate.as_mut().unwrap().1.process(&dsp::to_f32(&pcm), &mut sound);
                    let audible = dsp::db(&sound) > AUDIBLE;
                    if audible {
                        // The local engine sends a whole sentence at once: wait for the rest as long as it lasts.
                        last = Some(Instant::now());
                        r.delay.get_or_insert(spoke.elapsed().as_secs_f32());
                    }
                    if audible || !r.voice.is_empty() { r.voice.extend(sound); }
                }
                Some(Event::Failed(code, detail)) => { r.failed = Some((code, detail)); break; }
                Some(_) => {}
                None => break,
            }
        }
    }
    let all = |kind: &str| text.lines.iter().filter(|l| l.kind == kind).map(|l| l.text.trim()).collect::<Vec<_>>().join(" ");
    (r.heard, r.said) = (all("source"), all("target"));
    r
}

/// Loudness of each 10 ms, which survives resampling, volume and a small delay.
fn outline(x: &[f32]) -> Vec<f32> {
    x.chunks_exact(RATE / 100).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect()
}

/// How much `recorded` contains `played`, from 0 to 1, for a delay of up to 1.5 seconds.
fn likeness(played: &[f32], recorded: &[f32]) -> f32 {
    let (a, b) = (outline(played), outline(recorded));
    (0..150).filter(|lag| b.len() >= a.len() + lag).map(|lag| {
        let b = &b[lag..lag + a.len()];
        let mean = |x: &[f32]| x.iter().sum::<f32>() / x.len().max(1) as f32;
        let (ma, mb) = (mean(&a), mean(b));
        let (mut ab, mut aa, mut bb) = (0f32, 1e-9f32, 1e-9f32);
        for (x, y) in a.iter().zip(b) {
            ab += (x - ma) * (y - mb);
            aa += (x - ma) * (x - ma);
            bb += (y - mb) * (y - mb);
        }
        ab / (aa * bb).sqrt()
    }).fold(0.0, f32::max)
}

/// Plays into the output that the app uses and listens where calls listen.
fn through_cable(voice: &[f32], virtual_out: &str) -> Item {
    let id = STEPS[4];
    let outs = audio::list(false);
    match audio::virtual_output(&outs, virtual_out) {
        None => return step(id, "fail", "none", ""),
        // Another product's virtual device: where its sound comes out is not known.
        Some(i) if !outs[i].cable => return step(id, "warn", "other", outs[i].name.clone()),
        _ => {}
    }
    let run = || -> anyhow::Result<(Vec<f32>, String)> {
        let (mut mic, mut out) = (Input::open(Want::Cable)?, Output::open(Want::Virtual(virtual_out))?);
        let mut sound = vec![];
        Resampler::new(RATE, out.rate).process(voice, &mut sound);
        let seconds = sound.len() as f32 / out.rate as f32 + 1.8;
        let (start, mut at, mut heard, mut raw) = (Instant::now(), 0, vec![], vec![]);
        let mut back = Resampler::new(mic.rate, RATE);
        while start.elapsed().as_secs_f32() < seconds {
            while out.hungry() {
                let next = (at + out.rate / 100).min(sound.len());
                if next == at { out.write(&vec![0.0; out.rate / 100]); } else { out.write(&sound[at..next]); }
                at = next;
            }
            raw.clear();
            mic.read(&mut raw);
            back.process(&raw, &mut heard);
            std::thread::sleep(Duration::from_millis(4));
        }
        Ok((heard, mic.name))
    };
    match run() {
        Err(e) => step(id, "fail", "error", e.to_string()),
        Ok((heard, name)) => {
            let peak = heard.iter().fold(0f32, |a, v| a.max(v.abs()));
            let same = likeness(voice, &heard);
            log::info!("full check: the virtual microphone gave {:.0}% of the voice, peak {peak:.3}", same * 100.0);
            if peak < 0.002 { step(id, "fail", "silent", name) }
            else if same < 0.7 { step(id, "fail", "mixed", name) }
            else { step(id, "ok", "", name) }
        }
    }
}

/// Up to a minute, or a few while the local engine loads. Translation must be stopped.
/// Returns the seconds that were sent to a cloud engine.
pub fn run(s: &Settings, key: &str, runtime: &tokio::runtime::Handle, add: &(dyn Fn(Item) + Sync)) -> f64 {
    let (source, sound, target) = sentence(&s.engine, &s.source, &s.target);
    let is_local = s.engine == "local";
    let missing = if is_local && !local::installed(&s.local_root()) { Some("local_missing") }
                  else if !is_local && key.is_empty() { Some("missing") } else { None };
    add(step(STEPS[0], "run", "", ""));
    let reply = if let Some(why) = missing {
        Reply { failed: Some((why.into(), String::new())), ..Default::default() }
    } else {
        let cloud = Cloud { engine: s.engine.clone(), key: key.into(), source: source.into(), target: target.clone(),
            echo: false, clone_voice: false, url: if cfg!(debug_assertions) { std::env::var("RUSTYTRANSLATIONNOW_TEST_URL").ok() } else { None } };
        let (rate, block_ms) = if is_local { (16_000, 40) } else { (cloud.input_rate(), cloud.block_ms()) };
        let size = rate * block_ms / 1000;
        let mut speech = vec![];
        Resampler::new(SENTENCE_RATE, rate).process(&sound, &mut speech);
        let blocks: Vec<Vec<i16>> = speech.chunks(size)
            .map(|c| { let mut b = dsp::to_i16(c); b.resize(size, 0); b }).collect();
        let patience = if is_local || s.own_speaker { (Duration::from_secs(240), Duration::from_secs(60)) }
                       else { (Duration::from_secs(30), Duration::from_secs(20)) };
        let settings = Settings { source: source.into(), target: target.clone(), ..s.clone() };
        crate::wait(runtime, async {
            let (tx, events) = mpsc::unbounded_channel();
            let sink: engine::Sink = Arc::new(move |e| { let _ = tx.send(e); });
            let (audio, audio_rx) = mpsc::channel(400);
            let (stop, stop_rx) = watch::channel(false);
            let task = if is_local { tokio::spawn(local::run(settings, audio_rx, stop_rx, sink)) }
                       else { tokio::spawn(hybrid::run(cloud, settings, audio_rx, stop_rx, sink, true)) };
            let shown = std::sync::atomic::AtomicUsize::new(0);
            let reply = talk(events, audio, blocks, block_ms, patience, &|i| {
                if shown.fetch_max(i, std::sync::atomic::Ordering::Relaxed) < i { add(step(STEPS[i], "run", "", "")); }
            }).await;
            let _ = stop.send(true);
            let _ = tokio::time::timeout(Duration::from_secs(5), task).await;
            reply
        })
    };
    for item in explain(&reply) {
        add(item);
    }
    add(step(STEPS[4], "run", "", ""));
    // Without a translation the sentence itself still shows whether the cable works.
    let mut voice = reply.voice;
    if voice.is_empty() { Resampler::new(SENTENCE_RATE, RATE).process(&sound, &mut voice); }
    voice.truncate(RATE * 8);
    let peak = voice.iter().fold(0.001f32, |a, v| a.max(v.abs()));
    voice.iter_mut().for_each(|v| *v *= 0.6 / peak);
    add(through_cable(&voice, &s.virtual_out));
    if is_local { 0.0 } else { reply.sent }
}

/// The first four steps. Steps after a failure were not reached, and say so.
fn explain(r: &Reply) -> Vec<Item> {
    let cut = |t: &str| t.chars().take(200).collect::<String>();
    let failure = |id, fallback: &str| match &r.failed {
        Some((code, detail)) => step(id, "fail", code, cut(detail)),
        None => step(id, "fail", fallback, ""),
    };
    let mut out = vec![];
    match r.connected {
        Some(t) => out.push(step(STEPS[0], "ok", "", format!("{t:.1}s"))),
        None => out.push(failure(STEPS[0], "slow")),
    }
    if r.connected.is_some() {
        let translated = !r.said.is_empty() || !r.voice.is_empty();
        // Some engines do not send the words they heard. A translation proves that they heard.
        out.push(if !r.heard.is_empty() { step(STEPS[1], "ok", "", cut(&r.heard)) }
                 else if translated { step(STEPS[1], "ok", "no_text", "") }
                 else { failure(STEPS[1], "deaf") });
        if translated {
            out.push(if r.said.is_empty() { step(STEPS[2], "ok", "no_text", "") } else { step(STEPS[2], "ok", "", cut(&r.said)) });
            out.push(match r.delay {
                Some(t) => step(STEPS[3], "ok", "delay", format!("{t:.1}s")),
                None => failure(STEPS[3], "no_voice"),
            });
        } else if !r.heard.is_empty() {
            out.push(failure(STEPS[2], "no_words"));
        }
    }
    for id in &STEPS[out.len()..4] {
        out.push(step(id, "skip", "skipped", ""));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sentence_is_short_audible_speech() {
        for (code, _) in SENTENCES {
            let (got, sound, target) = sentence("gemini", code, code);
            let seconds = sound.len() as f32 / SENTENCE_RATE as f32;
            assert!(got == code && target != code && (1.5..8.0).contains(&seconds) && dsp::db(&sound) > -30.0, "{code} {seconds}");
        }
        // No recording in this language, and a target that the engine cannot speak.
        let (code, _, target) = sentence("openai", "uk", "he");
        assert_eq!((code, target.as_str()), ("en", "es"));
    }

    #[test]
    fn knows_the_same_voice_from_silence_and_from_another_voice() {
        let voice = |code: &str| { let mut v = vec![]; Resampler::new(SENTENCE_RATE, RATE).process(&sentence("gemini", code, "en").1, &mut v); v };
        let (a, other) = (voice("he"), voice("en"));
        let mut late = vec![0.0; RATE / 3];
        late.extend(a.iter().map(|v| v * 0.4));
        late.extend(vec![0.0; RATE]);
        assert!(likeness(&a, &late) > 0.95);
        assert!(likeness(&a, &vec![0.0; a.len() + RATE]) < 0.1);
        let mut wrong = vec![0.0; RATE / 3];
        wrong.extend(other);
        wrong.extend(vec![0.0; a.len()]);
        assert!(likeness(&a, &wrong) < 0.7);
    }

    #[test]
    fn a_failure_is_shown_where_it_happened() {
        let status = |r: Reply| explain(&r).iter().map(|i| format!("{}:{}", i.status, i.why)).collect::<Vec<_>>().join(" ");
        assert_eq!(status(Reply { failed: Some(("auth".into(), "no".into())), ..Default::default() }),
                   "fail:auth skip:skipped skip:skipped skip:skipped");
        let on = || Reply { connected: Some(0.5), ..Default::default() };
        assert_eq!(status(on()), "ok: fail:deaf skip:skipped skip:skipped");
        assert_eq!(status(Reply { heard: "x".into(), ..on() }), "ok: ok: fail:no_words skip:skipped");
        assert_eq!(status(Reply { heard: "x".into(), said: "y".into(), ..on() }), "ok: ok: ok: fail:no_voice");
        assert_eq!(status(Reply { voice: vec![0.1], delay: Some(1.0), ..on() }), "ok: ok:no_text ok:no_text ok:delay");
    }
}
