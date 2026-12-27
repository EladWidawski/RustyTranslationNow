//! Sound processing. Everything here runs on one thread and works at 48 kHz mono.
use std::collections::VecDeque;

pub const RATE: usize = 48_000;
pub const FRAME: usize = 480; // 10 ms

/// How much of a recording is louder than a whisper, from 0 to 1. A click in silence is loud
/// for a moment, but it is not speech.
pub fn speech_share(sound: &[f32], rate: usize) -> f32 {
    let frames = sound.chunks_exact((rate / 10).max(1));
    let all = frames.len().max(1) as f32;
    frames.filter(|f| db(f) > -44.0).count() as f32 / all
}

pub fn db(x: &[f32]) -> f32 {
    if x.is_empty() {
        return -100.0;
    }
    let power = x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
    (10.0 * (power + 1e-10).log10()).max(-100.0)
}

pub fn to_i16(x: &[f32]) -> Vec<i16> {
    x.iter().map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16).collect()
}

pub fn to_f32(x: &[i16]) -> Vec<f32> {
    x.iter().map(|v| *v as f32 / 32768.0).collect()
}

/// Streaming resampler: windowed sinc read from a table of 256 fractional positions.
pub struct Resampler {
    from: usize,
    to: usize,
    half: usize,
    table: Vec<f32>,
    history: Vec<f32>,
    /// Position of the next output sample in `history`, in units of 1/to input samples.
    at: usize,
}

const PHASES: usize = 256;

impl Resampler {
    pub fn new(from: usize, to: usize) -> Self {
        let cutoff = 0.94 * (to as f64 / from as f64).min(1.0);
        let half = (16.0 / cutoff).ceil() as usize;
        let taps = half * 2;
        let mut table = vec![0f32; (PHASES + 1) * taps];
        for p in 0..=PHASES {
            let row = &mut table[p * taps..(p + 1) * taps];
            let mut sum = 0.0;
            for (i, out) in row.iter_mut().enumerate() {
                let x = i as f64 - (half as f64 - 1.0) - p as f64 / PHASES as f64;
                let w = 0.5 + 0.5 * (std::f64::consts::PI * x / half as f64).cos();
                let a = std::f64::consts::PI * x * cutoff;
                let v = if x.abs() >= half as f64 { 0.0 } else if a.abs() < 1e-9 { 1.0 } else { a.sin() / a * w };
                *out = v as f32;
                sum += v;
            }
            row.iter_mut().for_each(|v| *v /= sum as f32);
        }
        Self { from, to, half, table, history: vec![0.0; half - 1], at: 0 }
    }

    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if self.from == self.to {
            out.extend_from_slice(input);
            return;
        }
        self.history.extend_from_slice(input);
        let taps = self.half * 2;
        loop {
            let index = self.at / self.to;
            if index + taps > self.history.len() {
                break;
            }
            let phase = ((self.at % self.to) * PHASES + self.to / 2) / self.to;
            let row = &self.table[phase * taps..(phase + 1) * taps];
            out.push(row.iter().zip(&self.history[index..index + taps]).map(|(a, b)| a * b).sum());
            self.at += self.from;
        }
        let used = (self.at / self.to).min(self.history.len());
        self.history.drain(..used);
        self.at -= used * self.to;
    }
}

/// Opens on speech, or while the push-to-talk key is held. Counts time in 10 ms frames.
#[derive(Default)]
pub struct Gate {
    left: u32,
    pub open: bool,
}

impl Gate {
    /// True exactly when the gate opens.
    pub fn update(&mut self, speech: bool, ptt: Option<bool>) -> bool {
        let (active, hang) = match ptt {
            Some(held) => (held, 30),
            None => (speech, 60),
        };
        self.left = if active { hang } else { self.left.saturating_sub(1) };
        let was = std::mem::replace(&mut self.open, self.left > 0);
        self.open && !was
    }
}

/// Plays translated speech and catches up when it falls behind: long pauses are shortened first,
/// then whole pitch periods are spliced out, which speeds speech up without changing its pitch.
pub struct Player {
    data: VecDeque<f32>,
    playing: bool,
    waited: usize,
    quiet: usize,
    until_splice: usize,
    cushion: usize,
}

const SPLICE: usize = 480; // crossfade, 10 ms
const MIN_CUT: usize = 160;
const MAX_CUT: usize = 720;

impl Player {
    pub fn new(cushion_ms: usize) -> Self {
        Self { data: VecDeque::new(), playing: false, waited: 0, quiet: 0, until_splice: 0,
               cushion: cushion_ms * RATE / 1000 }
    }

    pub fn push(&mut self, x: &[f32]) {
        self.data.extend(x);
        let limit = RATE * 60;
        if self.data.len() > limit {
            self.data.drain(..self.data.len() - limit);
        }
    }

    pub fn clear(&mut self) {
        self.data.clear();
        self.playing = false;
    }

    pub fn seconds(&self) -> f32 {
        self.data.len() as f32 / RATE as f32
    }

    /// Being understood comes first. A sentence arrives faster than it is spoken, so a few waiting seconds
    /// are normal: only a real delay, more than 6 seconds, is made up for, and never by more than a tenth.
    fn speed(&self) -> f32 {
        (1.0 + (self.seconds() - 6.0) * 0.05).clamp(1.0, 1.1)
    }

    /// Adds 10 ms to `out`.
    pub fn mix_into(&mut self, out: &mut [f32; FRAME]) {
        if !self.playing {
            self.waited += FRAME;
            let tail = !self.data.is_empty() && self.waited > RATE / 5;
            if self.data.len() < self.cushion && !tail {
                return;
            }
            self.playing = true;
        }
        self.trim_pause();
        let speed = self.speed();
        if speed > 1.01 && self.until_splice == 0 && self.data.len() > MAX_CUT + SPLICE * 2 {
            let cut = self.splice();
            self.until_splice = (cut as f32 / (speed - 1.0)) as usize;
        }
        let mut frame = [0f32; FRAME];
        let n = FRAME.min(self.data.len());
        for (slot, v) in frame.iter_mut().zip(self.data.drain(..n)) {
            *slot = v;
        }
        for (o, v) in out.iter_mut().zip(&frame) {
            *o += v;
        }
        self.until_splice = self.until_splice.saturating_sub(FRAME);
        self.quiet = if db(&frame) < -46.0 { self.quiet + n } else { 0 };
        if n < FRAME {
            self.playing = false;
            self.waited = 0;
        }
    }

    /// While behind, no pause is longer than 250 ms.
    fn trim_pause(&mut self) {
        while self.quiet >= RATE / 4 && self.data.len() > RATE * 6 {
            let head: Vec<f32> = self.data.iter().take(FRAME).copied().collect();
            if db(&head) >= -46.0 {
                break;
            }
            self.data.drain(..FRAME);
        }
    }

    /// Removes the stretch of sound whose end looks most like its beginning.
    fn splice(&mut self) -> usize {
        let d = self.data.make_contiguous();
        let base = &d[..SPLICE];
        let mut best = (f32::MIN, MIN_CUT);
        for cut in (MIN_CUT..=MAX_CUT).step_by(4) {
            let other = &d[cut..cut + SPLICE];
            let (mut dot, mut energy) = (0f32, 1e-6f32);
            for i in (0..SPLICE).step_by(4) {
                dot += base[i] * other[i];
                energy += other[i] * other[i];
            }
            let score = dot / energy.sqrt();
            if score > best.0 {
                best = (score, cut);
            }
        }
        let cut = best.1;
        for i in 0..SPLICE {
            let t = i as f32 / SPLICE as f32;
            d[cut + i] = d[i] * (1.0 - t) + d[cut + i] * t;
        }
        self.data.drain(..cut);
        cut
    }
}

/// Share of the energy that lies at `freq`, 0..1.
pub fn tone_share(x: &[f32], rate: usize, freq: f32) -> f32 {
    let energy: f32 = x.iter().map(|v| v * v).sum();
    if energy < 1e-6 {
        return 0.0;
    }
    let (mut re, mut im) = (0f64, 0f64);
    for (i, v) in x.iter().enumerate() {
        let a = std::f64::consts::TAU * freq as f64 * i as f64 / rate as f64;
        re += *v as f64 * a.cos();
        im += *v as f64 * a.sin();
    }
    (2.0 * (re * re + im * im) / (x.len() as f64 * energy as f64)) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_in_silence_is_not_speech() {
        let mut sound = vec![0.0; 48_000 * 12];
        sound[5000..5200].fill(0.8);
        assert!(speech_share(&sound, 48_000) < 0.05);
        assert!(speech_share(&vec![0.1; 48_000], 48_000) > 0.9);
        assert_eq!(speech_share(&[], 48_000), 0.0);
    }

    fn tone(rate: usize, freq: f32, seconds: f32) -> Vec<f32> {
        (0..(rate as f32 * seconds) as usize)
            .map(|i| 0.5 * (std::f32::consts::TAU * freq * i as f32 / rate as f32).sin()).collect()
    }

    #[test]
    fn resampler_keeps_pitch_length_and_level() {
        for (from, to) in [(44100, 48000), (48000, 16000), (24000, 48000), (48000, 44100), (96000, 48000)] {
            let mut r = Resampler::new(from, to);
            let mut out = vec![];
            for part in tone(from, 1000.0, 1.0).chunks(from / 100) {
                r.process(part, &mut out);
            }
            assert!((out.len() as i64 - to as i64).abs() < to as i64 / 50, "{from}->{to}: {}", out.len());
            let mid = &out[to / 10..to * 9 / 10];
            assert!(tone_share(mid, to, 1000.0) > 0.999, "{from}->{to}");
            assert!((db(mid) + 9.03).abs() < 0.1, "{from}->{to}: {}", db(mid));
        }
    }

    #[test]
    fn resampler_removes_what_would_alias() {
        let mut out = vec![];
        Resampler::new(48000, 16000).process(&tone(48000, 11000.0, 1.0), &mut out);
        assert!(db(&out[1000..]) < -60.0);
    }

    fn play(p: &mut Player, frames: usize) -> Vec<f32> {
        (0..frames).flat_map(|_| { let mut f = [0f32; FRAME]; p.mix_into(&mut f); f }).collect()
    }

    #[test]
    fn player_is_transparent_when_on_time() {
        let mut p = Player::new(60);
        let x = tone(RATE, 220.0, 0.5);
        p.push(&x);
        assert_eq!(&play(&mut p, 50)[..], &x[..]);
        assert_eq!(play(&mut p, 5), vec![0.0; 5 * FRAME]);
    }

    #[test]
    fn player_waits_for_a_cushion_but_plays_a_short_tail() {
        let mut p = Player::new(60);
        p.push(&[0.5; 100]);
        assert!(play(&mut p, 10).iter().all(|v| *v == 0.0));
        assert!(play(&mut p, 20).iter().any(|v| *v > 0.0));
    }

    #[test]
    fn player_catches_up_without_changing_pitch_or_clicking() {
        let mut p = Player::new(60);
        p.push(&tone(RATE, 200.0, 5.0));
        assert_eq!(p.speed(), 1.0); // a sentence that is still being spoken is no delay
        p.push(&tone(RATE, 200.0, 7.0));
        let mut out = vec![];
        while p.seconds() > 0.0 {
            out.extend(play(&mut p, 1));
        }
        let seconds = out.len() as f32 / RATE as f32;
        assert!((11.0..11.8).contains(&seconds), "{seconds}");
        let step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(step < 0.03, "click {step}");
        for part in out[..RATE * 3].chunks(RATE / 5) {
            assert!(tone_share(part, RATE, 200.0) > 0.9);
        }
    }

    #[test]
    fn player_shortens_long_pauses() {
        let mut p = Player::new(60);
        p.push(&tone(RATE, 200.0, 0.3));
        p.push(&vec![0.0; RATE * 3]);
        p.push(&tone(RATE, 200.0, 7.0));
        let mut frames = 0;
        while p.seconds() > 0.0 {
            play(&mut p, 1);
            frames += 1;
        }
        assert!(frames < 800, "{frames}");
    }

    #[test]
    fn gate_holds_after_speech_and_follows_the_key() {
        let mut g = Gate::default();
        assert!(g.update(true, None));
        for _ in 0..59 { assert!(!g.update(false, None) && g.open); }
        g.update(false, None);
        assert!(!g.open);
        g.update(true, Some(false));
        assert!(!g.open);
        assert!(g.update(false, Some(true)));
    }
}
