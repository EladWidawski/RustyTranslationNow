//! Decides when the user speaks. The microphone also hears the headphones: the translation itself, friends and games.
//! Such sound is far quieter than the user, but loud enough to be taken for words, which were then translated again.
use std::collections::VecDeque;

use crate::dsp::{self, Gate, Resampler, FRAME, RATE};

/// How much quieter than the user's usual voice a sound may be, in dB.
const QUIETER: f32 = 22.0;
/// Frames of 10 ms without the user, during the translation, after which nothing more is passed on.
const ONLY_HEADPHONES: u32 = 40;

/// Compares the microphone with what was played, and learns how much of it comes back.
struct Echo {
    /// The microphone and the headphones, at a low rate that is enough to compare them.
    mic: (Resampler, Vec<f32>),
    played: (Resampler, Vec<f32>),
    /// Loudness of each played frame, newest last.
    levels: VecDeque<f32>,
    /// How loud the echo is, compared with what was played, in dB.
    leak: f32,
    /// How often it was measured.
    learned: u32,
    until_check: u32,
}

const LOW: usize = 8_000;
const COMPARED: usize = LOW * 32 / 100;
/// The longest way through the sound system and back.
const LONGEST: usize = LOW * 45 / 100;
/// How alike an echo and its origin are at least. Two different voices stay under it.
const ALIKE: f32 = 0.5;
/// Before anything was learned: headphones are seldom heard louder than this.
const USUAL_LEAK: f32 = -20.0;
/// An echo is not exactly as loud as expected.
const MARGIN: f32 = 8.0;

impl Echo {
    fn new() -> Self {
        let low = || (Resampler::new(RATE, LOW), vec![]);
        Self { mic: low(), played: low(), levels: VecDeque::new(), leak: USUAL_LEAK, learned: 0, until_check: 0 }
    }

    fn played(&mut self, frame: &[f32; FRAME]) {
        self.played.0.process(frame, &mut self.played.1);
        let extra = self.played.1.len().saturating_sub(COMPARED + LONGEST);
        self.played.1.drain(..extra);
        self.levels.push_back(dsp::db(frame));
        if self.levels.len() > 50 {
            self.levels.pop_front();
        }
    }

    /// The loudness that the echo may have now, or almost nothing when nothing was played.
    fn expect(&mut self, frame: &[f32; FRAME]) -> f32 {
        self.mic.0.process(frame, &mut self.mic.1);
        let extra = self.mic.1.len().saturating_sub(COMPARED);
        self.mic.1.drain(..extra);
        let loudest = self.levels.iter().copied().fold(-100.0, f32::max);
        if loudest < -50.0 {
            return -100.0;
        }
        self.until_check = self.until_check.saturating_sub(1);
        if self.until_check == 0 {
            self.until_check = 10;
            if let Some(leak) = self.compare() {
                // The user speaking as well makes it seem louder, so a louder echo is believed more slowly.
                let change = leak.clamp(-60.0, 6.0) - self.leak;
                self.leak += change * if change < 0.0 || self.learned < 4 { 0.5 } else { 0.15 };
                self.learned += 1;
            }
        }
        loudest + self.leak + MARGIN
    }

    /// When the microphone hears what was played: how loud, compared with it.
    fn compare(&self) -> Option<f32> {
        // Differences between samples: otherwise the deep part of any two voices looks alike.
        let sharp = |x: &[f32]| x.windows(2).map(|w| w[1] - w[0]).collect::<Vec<f32>>();
        let (mic, played) = (sharp(&self.mic.1), sharp(&self.played.1));
        let n = mic.len();
        if n + 1 < COMPARED || played.len() < n {
            return None;
        }
        let power = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
        let (own, audible) = (power(&mic), n as f32 * 1e-5);
        let (mut best, mut at, mut around) = (0.0, 0, power(&played[..n]));
        for start in 0..=played.len() - n {
            if start > 0 {
                around += played[start + n - 1].powi(2) - played[start - 1].powi(2);
            }
            let alike = dot(&mic, &played[start..start + n]).powi(2) / (own * around.max(1e-9) + 1e-20);
            // Beside a pause in the translation, any sound of the user would look like a huge echo.
            if alike > best && around > audible { (best, at) = (alike, start); }
        }
        (best > ALIKE * ALIKE).then(|| 10.0 * (power(&self.mic.1) / power(&self.played.1[at..at + n]).max(1e-12)).log10())
    }
}

/// In lanes, which the compiler turns into fast instructions.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut lanes = [0f32; 16];
    for (x, y) in a.chunks_exact(16).zip(b.chunks_exact(16)) {
        for i in 0..16 { lanes[i] += x[i] * y[i]; }
    }
    lanes.iter().sum()
}

pub struct Hearing {
    denoiser: Box<nnnoiseless::DenoiseState<'static>>,
    gate: Gate,
    /// The user's usual loudness in dB, once known.
    voice: Option<f32>,
    others: u32,
    echo: Echo,
}

pub struct Heard {
    /// For the engine, and for people.
    pub sound: [f32; FRAME],
    pub clean: [f32; FRAME],
    pub open: bool,
    /// True exactly when the gate opens.
    pub opened: bool,
}

impl Default for Hearing {
    fn default() -> Self {
        Self { denoiser: nnnoiseless::DenoiseState::new(), gate: Gate::default(), voice: None, others: 0, echo: Echo::new() }
    }
}

impl Hearing {
    /// 10 ms of the translation, as it is sent to the headphones.
    pub fn played(&mut self, frame: &[f32; FRAME]) {
        self.echo.played(frame);
    }

    /// `ptt`: the state of the push-to-talk key, if it is used.
    pub fn hear(&mut self, frame: &[f32; FRAME], gate_db: f32, denoise: bool, ptt: Option<bool>) -> Heard {
        let level = dsp::db(frame);
        let mut clean = [0.0; FRAME];
        let likely = self.denoiser.process_frame(&mut clean, &frame.map(|v| v * 32768.0));
        clean.iter_mut().for_each(|v| *v /= 32768.0);
        let echo = self.echo.expect(frame);
        let playing = echo > -100.0;
        let near = self.near(level, likely, gate_db, playing) && level > echo;
        let mut speech = level > gate_db && near;
        if denoise {
            speech &= likely > if self.gate.open { 0.3 } else { 0.6 };
        } else {
            clean = *frame;
        }
        let opened = self.gate.update(speech, ptt);
        self.others = if playing && !near && ptt.is_none() { self.others + 1 } else { 0 };
        let mut sound = *frame;
        if self.others > ONLY_HEADPHONES {
            (sound, clean) = ([0.0; FRAME], [0.0; FRAME]);
        }
        Heard { sound, clean, open: self.gate.open, opened }
    }

    /// Is this loud enough to be the user? Learns from everything that is, slowly enough that one shout changes little.
    fn near(&mut self, level: f32, likely: f32, gate_db: f32, playing: bool) -> bool {
        let spoken = likely > 0.8 && level > gate_db;
        let Some(voice) = self.voice else {
            if spoken && !playing { self.voice = Some(level); }
            return true;
        };
        let near = level > voice - QUIETER;
        if spoken {
            // Settles where a quarter of the speech is louder. Someone who moves away is heard again after a while.
            self.voice = Some(voice + if near { if level > voice { 0.3 } else { -0.1 } } else if playing { 0.0 } else { -0.001 });
        }
        near
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Something like a voice: a changing pitch with overtones, in syllables.
    fn voice(n: usize, loud: f32) -> [f32; FRAME] {
        std::array::from_fn(|i| {
            let t = (n * FRAME + i) as f32 / 48_000.0;
            let pitch = 130.0 * t + 3.0 * (t * 9.0).sin();
            let tone: f32 = (1..14).map(|h| (std::f32::consts::TAU * pitch * h as f32).sin() / h as f32).sum();
            tone * loud * (0.6 + 0.4 * (t * 25.0).sin())
        })
    }

    fn quiet(x: &[f32; FRAME], db: f32) -> [f32; FRAME] {
        x.map(|v| v * 10f32.powf(db / 20.0))
    }

    #[test]
    fn the_translation_in_the_headphones_is_not_the_user() {
        // From well closed headphones to loudspeakers, 120 ms later. The user speaks first, and at the end over it.
        for leak in [-30.0, -20.0, -12.0] {
            let mut h = Hearing::default();
            for n in 0..200 { h.hear(&voice(n, 0.1), -60.0, false, None); }
            for _ in 0..100 { h.played(&[0.0; FRAME]); h.hear(&[0.0; FRAME], -60.0, false, None); }
            let other = |n: usize| voice(n * 13 / 10 + 5000, 0.1);
            let mut open = |from: usize, user: f32| (from..from + 200).filter(|n| {
                h.played(&other(*n));
                let (echo, me) = (quiet(&other(n.saturating_sub(12)), leak), voice(*n, user));
                h.hear(&std::array::from_fn(|i| echo[i] + me[i]), -60.0, false, None).open
            }).count();
            open(1000, 0.0); // here it learns
            assert_eq!(open(1200, 0.0), 0, "{leak} dB");
            if leak <= -20.0 { assert!(open(1400, 0.15) > 190, "over the translation, {leak} dB"); }
        }
    }

    #[test]
    fn friends_in_the_headphones_and_the_key() {
        let mut h = Hearing { voice: Some(-20.0), ..Default::default() };
        let mut open = |from: usize, loud: f32, ptt: Option<bool>| (0..200).filter(|n| h.hear(&voice(from + n, loud), -60.0, false, ptt).open).count();
        assert_eq!(open(0, 0.1, None), 200);
        open(200, 0.002, None);
        assert_eq!(open(400, 0.002, None), 0);
        assert_eq!(open(600, 0.002, Some(true)), 200, "the key decides");
    }

    #[test]
    fn a_quiet_user_is_heard_from_the_first_word() {
        let mut h = Hearing::default();
        assert!((0..100).filter(|n| h.hear(&voice(*n, 0.003), -60.0, false, None).open).count() > 95);
    }
}
