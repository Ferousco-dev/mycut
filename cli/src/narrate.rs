//! `mycut narrate`: one flowing passage per recorded piece. Each passage is
//! spoken in one go, so it sounds like a person talking, and each piece is
//! sped up, slowed down or trimmed so the footage fits the voice, not the
//! other way round.

use std::path::Path;

use mycut_project::{Author, file};
use serde_json::{Value, json};

use crate::Failure;
use crate::project::run_tool;
use crate::voice::{place_line, speak_line};

/// Quiet before the voice starts on each piece, in seconds.
const LEAD: f64 = 0.2;
/// Quiet after it ends, before the next piece.
const TAIL: f64 = 0.35;
/// Slowest and fastest a piece is played to fit its passage. Screen
/// footage is mostly still, so slowing it down reads fine.
const SLOWEST: f64 = 0.25;
const FASTEST: f64 = 4.0;
/// Closer than this to the current speed is left alone.
const CLOSE: f64 = 0.03;

/// How to play `source` seconds of footage so it lasts `target` seconds:
/// the speed, and where to trim it if even the fastest speed is too long.
pub(crate) fn fit(source: f64, target: f64) -> (f64, Option<f64>) {
    let speed = (source / target).clamp(SLOWEST, FASTEST);
    let lasts = source / speed;
    let trim = (lasts > target + 0.05).then_some(target);
    (speed, trim)
}

pub(crate) fn narrate(
    path: &Path,
    lines: &[String],
    voice: Option<&str>,
    author: &Author,
) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let path = std::fs::canonicalize(path).map_err(|e| Failure::Export(e.into()))?;
    let pieces = project.timeline.main.clips.len();
    if lines.is_empty() || lines.len() > pieces {
        return Err(Failure::Usage(format!(
            "Give one passage per recorded piece, in order. There are {pieces} pieces."
        )));
    }
    // Speak everything first, so a failure changes nothing.
    let spoken = lines
        .iter()
        .map(|l| speak_line(&path, l, voice))
        .collect::<Result<Vec<_>, _>>()?;
    let mut fitted = Vec::new();
    for (i, line) in spoken.iter().enumerate() {
        let project = file::open(&path).map_err(Failure::File)?;
        let Some(c) = project.timeline.main.clips.get(i) else {
            break;
        };
        let (id, start, now) = (c.id.0, c.start.as_secs_f64(), f64::from(c.speed));
        if now <= 0.0 {
            fitted.push(json!({ "clip": id, "note": "a held frame, left as it is" }));
            continue;
        }
        let (speed, trim) = fit(c.source_len().as_secs_f64(), line.seconds + LEAD + TAIL);
        if (speed - now).abs() > CLOSE {
            run_tool(
                &path,
                "clip.speed",
                &json!({ "clip": id, "speed": speed }),
                author.clone(),
            )?;
        }
        if let Some(t) = trim {
            run_tool(
                &path,
                "clip.trim",
                &json!({ "clip": id, "end": format!("{:.3}s", start + t) }),
                author.clone(),
            )?;
        }
        fitted.push(json!({ "clip": id, "voice": round2(line.seconds), "speed": round2(speed), "trimmed": trim.is_some() }));
    }
    let project = file::open(&path).map_err(Failure::File)?;
    let mut placed = Vec::new();
    // A piece too short even when slowed lets its passage run on; the next
    // passage then waits its turn, so two never talk over each other.
    let mut free_from = 0.0_f64;
    for (line, c) in spoken.iter().zip(&project.timeline.main.clips) {
        let at = (c.start.as_secs_f64() + LEAD).max(free_from);
        free_from = at + line.seconds + TAIL;
        placed.push(place_line(&path, line, &format!("{at:.3}s"), author.clone())?["clip"].clone());
    }
    Ok(json!({ "pieces": fitted, "voice_clips": placed }))
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn footage_fits_the_voice() {
        // 6 s of footage, 3 s of talking: play it twice as fast.
        assert_eq!(fit(6.0, 3.0), (2.0, None));
        // 2 s of footage, 4 s of talking: slow it down.
        assert_eq!(fit(2.0, 4.0), (0.5, None));
        // 40 s of footage, 4 s of talking: as fast as allowed, then trim.
        assert_eq!(fit(40.0, 4.0), (4.0, Some(4.0)));
        // Far too short footage stays at the slowest speed, untrimmed.
        assert_eq!(fit(0.5, 4.0), (0.25, None));
    }
}
