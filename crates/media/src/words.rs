//! Captions whose words appear as they're spoken. The helper draws each
//! text clip as one still picture, so an animated caption becomes a run
//! of short text pieces, one per word.

use mycut_project::{Clip, ClipContent, WordStyle};

use crate::plan::{Item, Motion, unit};
use crate::s;

/// How long a word takes to pop in, in seconds.
const POP: f64 = 0.16;
/// Word-pop text is this much bigger than the line it came from.
const POP_SIZE: f64 = 1.3;

/// The pieces for clip `c`, whose whole-line item is `base`. A clip with
/// no word animation, or no word times, stays one piece.
pub(crate) fn word_items(c: &Clip, base: Item) -> Vec<Item> {
    let ClipContent::Text(style) = &c.content else {
        return vec![base];
    };
    let times = style.word_times();
    if style.animate == WordStyle::None || times.is_empty() || c.speed <= 0.0 {
        return vec![base];
    }
    let length = s(c.duration);
    let speed = f64::from(c.speed);
    // When each word starts, in seconds from the clip's start on screen.
    let starts: Vec<f64> = times
        .iter()
        .map(|t| ((s(*t) - s(c.source_start)) / speed).clamp(0.0, length))
        .collect();
    let shown = if style.caps {
        style.text.to_uppercase()
    } else {
        style.text.clone()
    };
    let spans = word_spans(&shown);
    if spans.len() != starts.len() {
        return vec![base];
    }
    let mut out = Vec::new();
    // Karaoke shows the plain line until the first word.
    if style.animate == WordStyle::Karaoke && starts[0] > 0.0 {
        out.push(piece(&base, 0.0, starts[0], length));
    }
    for (k, &from) in starts.iter().enumerate() {
        let to = starts.get(k + 1).copied().unwrap_or(length);
        if to - from < 0.001 {
            continue;
        }
        let mut p = piece(&base, from, to, length);
        let Some(text) = p.text.as_mut() else {
            continue;
        };
        let (at, len, word) = &spans[k];
        match style.animate {
            WordStyle::Karaoke => {
                text.mark = Some([*at, *len]);
                text.highlight = Some(unit(style.highlight));
            }
            WordStyle::Pop | WordStyle::None => {
                text.text.clone_from(word);
                text.caps = false; // already in capitals if it should be
                text.size *= POP_SIZE;
                p.motion = Some(pop_motion(&base, from, to - from));
            }
        }
        out.push(p);
    }
    if out.is_empty() { vec![base] } else { out }
}

/// Each word of `text`: where it starts and how long it is, in UTF-16
/// units, and the word itself.
fn word_spans(text: &str) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let mut at = 0;
    let mut current: Option<(usize, String)> = None;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if let Some((start, w)) = current.take() {
                out.push((start, at - start, w));
            }
        } else {
            current
                .get_or_insert_with(|| (at, String::new()))
                .1
                .push(ch);
        }
        at += ch.len_utf16();
    }
    if let Some((start, w)) = current {
        out.push((start, at - start, w));
    }
    out
}

/// `base` cut down to [from, to) seconds of the clip, keeping its own fades
/// only at the clip's real ends.
fn piece(base: &Item, from: f64, to: f64, length: f64) -> Item {
    let mut p = base.clone();
    p.at = base.at + from;
    p.length = to - from;
    p.fade_in = if from <= 0.0 { base.fade_in } else { 0.0 };
    p.fade_out = if to >= length { base.fade_out } else { 0.0 };
    p.trans_in = None;
    p.trans_out = None;
    p.motion = base.motion.as_ref().map(|m| slice(m, from, to - from));
    p
}

/// Frames of `m` from `from` seconds, `length` long.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn slice(m: &Motion, from: f64, length: f64) -> Motion {
    let first = (from * m.fps).round() as usize;
    let count = (length * m.fps).ceil() as usize + 1;
    let last = m.frames.len().saturating_sub(1);
    let frames = (0..count)
        .filter_map(|i| m.frames.get((first + i).min(last)).copied())
        .collect();
    Motion { fps: m.fps, frames }
}

/// A word growing in with a small overshoot, on top of the clip's own movement.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn pop_motion(base: &Item, from: f64, length: f64) -> Motion {
    let fps = base.motion.as_ref().map_or(60.0, |m| m.fps);
    let own = base.motion.as_ref().map(|m| slice(m, from, length));
    let count = (length * fps).ceil() as usize + 1;
    let frames = (0..count)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f64 / fps;
            let grow = if t >= POP {
                1.0
            } else {
                // Ease out with a little overshoot: 0.6 up to about 1.02, then 1.
                let u = t / POP;
                let back = 1.0 + 2.2 * (u - 1.0).powi(3) + 1.2 * (u - 1.0).powi(2);
                0.6 + 0.4 * back
            };
            let mut f = own
                .as_ref()
                .and_then(|m| {
                    m.frames
                        .get(i.min(m.frames.len().saturating_sub(1)))
                        .copied()
                })
                .unwrap_or([
                    base.x as f32,
                    base.y as f32,
                    base.scale as f32,
                    base.rotation as f32,
                    base.opacity as f32,
                ]);
            f[2] = (f64::from(f[2]) * grow).max(0.0001) as f32;
            f
        })
        .collect();
    Motion { fps, frames }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_spans_count_like_the_helper() {
        let spans = word_spans("Héllo  wörld 👋");
        assert_eq!(spans.len(), 3);
        assert_eq!((spans[0].0, spans[0].1), (0, 5));
        assert_eq!((spans[1].0, spans[1].1), (7, 5));
        assert_eq!(
            (spans[2].0, spans[2].1),
            (13, 2),
            "the emoji is two UTF-16 units"
        );
    }
}
