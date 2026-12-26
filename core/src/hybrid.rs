//! Translation in the cloud, spoken by the local voice. Until the local voice is loaded, and when
//! it fails, the service's own voice is heard, so that a call never falls silent.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, watch};

use crate::engine::{self, Cloud, Event, Mode, Sink};
use crate::settings::Settings;
use crate::{lang, local};

/// Turns text that arrives in small pieces into sentences.
#[derive(Default)]
pub struct Cutter {
    text: String,
    touched: Option<Instant>,
}

/// A text without an end mark is spoken after this pause.
const IDLE: Duration = Duration::from_millis(450);

impl Cutter {
    pub fn add(&mut self, text: &str, mode: Mode) -> Vec<String> {
        match mode {
            Mode::Partial => return vec![], // will still change
            Mode::Final => {
                let whole = text.trim().to_string();
                return if whole.is_empty() { vec![] } else { vec![whole] };
            }
            Mode::Append => {}
        }
        self.text += text;
        self.touched = Some(Instant::now());
        let (mut out, mut start, mut length) = (vec![], 0, 0);
        let marks: Vec<(usize, char)> = self.text.char_indices().collect();
        for (i, (at, c)) in marks.iter().enumerate() {
            length += 1;
            let spaced = marks.get(i + 1).is_some_and(|n| n.1.is_whitespace()); // not "3.5"
            let end = "。！？".contains(*c) || (spaced && (".!?…".contains(*c) || (length >= 50 && ",;:".contains(*c))));
            if end && length >= 4 {
                let next = at + c.len_utf8();
                out.push(self.text[start..next].trim().to_string());
                (start, length) = (next, 0);
            }
        }
        self.text.drain(..start);
        out
    }

    /// What is left when nothing more has come for a moment.
    pub fn idle(&mut self) -> Option<String> {
        if self.touched.is_none_or(|t| t.elapsed() < IDLE) {
            return None;
        }
        self.touched = None;
        let rest = std::mem::take(&mut self.text);
        // Punctuation alone is not speech.
        rest.chars().any(char::is_alphanumeric).then(|| rest.trim().to_string())
    }
}

/// Why the local voice cannot speak here, as a code that the window explains.
pub fn obstacle(s: &Settings) -> Option<&'static str> {
    if !local::installed(&s.local_root()) { Some("hybrid_missing") }
    else if lang::target_code("local", &s.target).is_none() { Some("hybrid_language") }
    else { None }
}

/// Like `engine::run`, with the local voice when the user chose it. With `wait`, "ready" is
/// announced only when it is known which voice will speak.
pub async fn run(cloud: Cloud, s: Settings, audio: mpsc::Receiver<Vec<i16>>, stop: watch::Receiver<bool>, sink: Sink, wait: bool) {
    if !s.own_speaker {
        return engine::run(cloud, audio, stop, sink).await;
    }
    if let Some(why) = obstacle(&s) {
        sink(Event::Notice(why.into()));
        return engine::run(cloud, audio, stop, sink).await;
    }
    with_speaker(cloud, audio, stop, sink, wait, move |texts, stop, sink| local::speak(s, texts, stop, sink)).await
}

pub async fn with_speaker<F, T>(cloud: Cloud, audio: mpsc::Receiver<Vec<i16>>, stop: watch::Receiver<bool>, sink: Sink, wait: bool, speaker: F)
where F: FnOnce(mpsc::UnboundedReceiver<String>, watch::Receiver<bool>, Sink) -> T, T: std::future::Future<Output = anyhow::Result<()>> + Send + 'static {
    let speaks = Arc::new(AtomicBool::new(false));
    let settled = Arc::new(watch::channel(!wait).0);
    let (say, texts) = mpsc::unbounded_channel::<String>();
    let (flag, known, out) = (speaks.clone(), settled.clone(), sink.clone());
    let voice: Sink = Arc::new(move |e| match e {
        Event::Ready => { flag.store(true, Relaxed); known.send_replace(true); }
        Event::Audio(..) | Event::Notice(_) => out(e),
        _ => {}
    });
    let work = speaker(texts, stop.clone(), voice);
    let (flag, known, out, over) = (speaks.clone(), settled.clone(), sink.clone(), stop.clone());
    let speaking = tokio::spawn(async move {
        let result = work.await;
        flag.store(false, Relaxed);
        known.send_replace(true);
        if !*over.borrow() {
            log::warn!("the local voice ended, the service speaks: {:?}", result.err());
            out(Event::Notice("hybrid_failed".into()));
        }
    });
    let cutter = Arc::new(Mutex::new(Cutter::default()));
    let (words, flag, tell) = (cutter.clone(), speaks.clone(), say.clone());
    let breath = tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let rest = words.lock().unwrap().idle();
            if let Some(text) = rest.filter(|_| flag.load(Relaxed)) { let _ = tell.send(text); }
        }
    });
    let (known, out) = (settled.subscribe(), sink.clone());
    let from_cloud: Sink = Arc::new(move |e| match e {
        Event::Audio(..) if speaks.load(Relaxed) => {}
        Event::Ready if !*known.borrow() => {
            let (mut known, out) = (known.clone(), out.clone());
            tokio::spawn(async move { let _ = known.wait_for(|k| *k).await; out(Event::Ready); });
        }
        Event::Text { target: true, ref text, mode } => {
            for piece in cutter.lock().unwrap().add(text, mode) {
                if speaks.load(Relaxed) { let _ = say.send(piece); }
            }
            out(e);
        }
        e => out(e),
    });
    engine::run(cloud, audio, stop, from_cloud).await;
    breath.abort();
    speaking.abort();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_from_pieces() {
        let mut c = Cutter::default();
        assert!(c.add("Hello, how", Mode::Append).is_empty());
        assert_eq!(c.add(" are you? I have 3.", Mode::Append), ["Hello, how are you?"]);
        assert!(c.add("5 apples", Mode::Append).is_empty() && c.idle().is_none());
        assert_eq!(c.add(". Bye", Mode::Append), ["I have 3.5 apples."]);
        std::thread::sleep(IDLE);
        assert_eq!(c.idle().as_deref(), Some("Bye"));
        assert!(c.idle().is_none());
        assert_eq!(c.add("你好。再见", Mode::Append), Vec::<String>::new()); // too short alone
        std::thread::sleep(IDLE);
        assert_eq!(c.idle().as_deref(), Some("你好。再见"));
        let long = "This is a rather long part of a sentence that goes on, and on";
        assert_eq!(c.add(long, Mode::Append).len(), 1);
        assert!(c.add("Hel", Mode::Partial).is_empty());
        assert_eq!(c.add(" Hello ", Mode::Final), ["Hello"]);
    }
}
