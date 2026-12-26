//! What was said, kept here so that the window can be closed and opened again without losing it.
use std::time::Instant;

use serde::Serialize;

use crate::engine::Mode;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Line {
    pub id: u64,
    /// source | target | incoming
    pub kind: &'static str,
    pub text: String,
    /// Seconds since 1970.
    pub at: u64,
}

struct Open {
    kind: &'static str,
    index: u64,
    settled: String,
    touched: Instant,
}

#[derive(Default)]
pub struct Transcript {
    pub lines: Vec<Line>,
    open: Vec<Open>,
    next: u64,
}

impl Transcript {
    /// Adds words and returns the line as it now reads.
    pub fn add(&mut self, kind: &'static str, text: &str, mode: Mode) -> Line {
        let fresh = match self.open.iter().find(|o| o.kind == kind) {
            None => true,
            Some(o) => o.touched.elapsed().as_secs_f32() > 2.5
                || (o.settled.chars().count() > 140 && o.settled.trim_end().ends_with(['.', '?', '!', '。', '？'])),
        };
        if fresh {
            self.next += 1;
            self.open.retain(|o| o.kind != kind);
            self.open.push(Open { kind, index: self.next, settled: String::new(), touched: Instant::now() });
            let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            self.lines.push(Line { id: self.next, kind, text: String::new(), at });
            if self.lines.len() > 1000 {
                self.lines.remove(0);
            }
        }
        let open = self.open.iter_mut().find(|o| o.kind == kind).unwrap();
        open.touched = Instant::now();
        let shown = match mode {
            Mode::Append => { open.settled.push_str(text); open.settled.clone() }
            Mode::Partial => format!("{}{text}", open.settled),
            Mode::Final => { open.settled.push_str(text); let t = open.settled.clone(); open.settled.push(' '); t }
        };
        let line = self.lines.iter_mut().rev().find(|l| l.id == open.index).unwrap();
        line.text = shown.trim_start().to_string();
        line.clone()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.open.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deltas_grow_and_partials_are_replaced() {
        let mut t = Transcript::default();
        t.add("source", "של", Mode::Append);
        t.add("target", "Hel", Mode::Partial);
        assert_eq!(t.add("source", "ום", Mode::Append).text, "שלום");
        assert_eq!(t.add("target", "Hello", Mode::Final).text, "Hello");
        assert_eq!(t.add("target", "you", Mode::Partial).text, "Hello you");
        assert_eq!(t.lines.len(), 2);
    }
}
