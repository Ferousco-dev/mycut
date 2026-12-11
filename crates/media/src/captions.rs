//! Turning recognised words into caption lines people can read.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ExportError;

/// One recognised word, with timeline times in seconds.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Word {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

/// One caption on screen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    pub text: String,
    pub at: f64,
    pub length: f64,
    /// When each word starts, in seconds from the line's start.
    pub words: Vec<f64>,
}

#[derive(Deserialize)]
struct Words {
    words: Vec<Word>,
}

pub(crate) fn read_words(path: &Path) -> Result<Vec<Word>, ExportError> {
    let bytes = fs::read(path)?;
    let parsed: Words = serde_json::from_slice(&bytes).map_err(|_| ExportError::Helper {
        code: "transcribe_failed".into(),
        message: "The captions came back unreadable.".into(),
    })?;
    Ok(parsed
        .words
        .into_iter()
        .filter(|w| {
            !w.text.trim().is_empty()
                && w.start.is_finite()
                && w.end.is_finite()
                && w.end >= w.start
        })
        .collect())
}

/// A pause this long (seconds) starts a new caption.
const PAUSE: f64 = 0.7;
/// No caption stays up longer than this (seconds).
const LONGEST: f64 = 4.0;
/// No caption is shorter than this (seconds), unless the next one starts.
const SHORTEST: f64 = 0.6;

/// Groups words into lines of at most `max_chars`, breaking at pauses,
/// after sentence ends, and before a line stays up too long. Lines never
/// overlap.
pub fn lines(words: &[Word], max_chars: usize) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let mut text = String::new();
    let mut starts: Vec<f64> = Vec::new();
    let mut start = 0.0;
    let mut end = 0.0;
    for w in words {
        // A word with a space inside would throw the times off by one.
        let joined = w.text.split_whitespace().collect::<Vec<_>>().join("-");
        let word = joined.as_str();
        if word.is_empty() {
            continue;
        }
        let breaks = !text.is_empty()
            && (text.chars().count() + 1 + word.chars().count() > max_chars
                || w.start - end > PAUSE
                || w.end - start > LONGEST
                || text.ends_with(['.', '?', '!']));
        if breaks {
            out.push(Line {
                text: std::mem::take(&mut text),
                at: start,
                length: end - start,
                words: std::mem::take(&mut starts),
            });
        }
        if text.is_empty() {
            start = w.start;
        } else {
            text.push(' ');
        }
        text.push_str(word);
        starts.push((w.start - start).max(0.0));
        end = w.end;
    }
    if !text.is_empty() {
        out.push(Line {
            text,
            at: start,
            length: end - start,
            words: starts,
        });
    }
    // Give short lines time to be read, without running into the next one.
    for i in 0..out.len() {
        let next = out.get(i + 1).map_or(f64::INFINITY, |n| n.at);
        let line = &mut out[i];
        line.length = line.length.max(SHORTEST).min(next - line.at);
    }
    out.retain(|l| l.length > 0.05);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, start: f64, end: f64) -> Word {
        Word {
            text: text.into(),
            start,
            end,
        }
    }

    #[test]
    fn words_become_short_lines_that_never_overlap() {
        let words = vec![
            w("Yeah,", 0.4, 1.0),
            w("so", 1.0, 1.3),
            w("I", 1.3, 1.6),
            w("took", 1.6, 1.9),
            w("your", 1.9, 2.2),
            w("bottle.", 2.2, 2.6),
            w("Then", 2.7, 3.0),
            w("later", 5.0, 5.2),
        ];
        let out = lines(&words, 42);
        let texts: Vec<&str> = out.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(
            texts,
            ["Yeah, so I took your bottle.", "Then", "later"],
            "breaks after a sentence and at a pause"
        );
        assert!((out[0].at - 0.4).abs() < 1e-9);
        for pair in out.windows(2) {
            assert!(pair[0].at + pair[0].length <= pair[1].at + 1e-9);
        }
        assert!(
            out[1].length >= SHORTEST - 1e-9,
            "a one-word line stays up long enough to read"
        );
    }

    #[test]
    fn long_speech_wraps_at_the_character_limit() {
        let words: Vec<Word> = (0..30)
            .map(|i| w("word", f64::from(i) * 0.1, f64::from(i) * 0.1 + 0.09))
            .collect();
        for line in lines(&words, 20) {
            assert!(line.text.chars().count() <= 20, "{line:?}");
        }
    }

    #[test]
    fn no_words_no_lines() {
        assert!(lines(&[], 42).is_empty());
    }
}
