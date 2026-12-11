//! Finding the quiet parts of the main track, so pauses can be cut out.
//!
//! The idea comes from capcut-cli (MIT): measure loudness, keep stretches
//! below a floor that last long enough, and leave a little padding so
//! words aren't clipped. `MyCut` measures with Apple's audio reader instead
//! of `FFmpeg`.

use std::fs;
use std::path::Path;

use mycut_time::MediaTime;
use serde::Deserialize;

use crate::ExportError;

/// Loudness every `step` seconds, in dBFS, as the helper writes it.
#[derive(Debug, Deserialize)]
pub struct Levels {
    pub step: f64,
    pub db: Vec<f32>,
}

/// How quiet, and for how long, counts as a pause.
#[derive(Clone, Copy, Debug)]
pub struct Quiet {
    /// At or below this loudness counts as quiet.
    pub floor_db: f32,
    /// Shortest pause worth cutting, in seconds.
    pub min_secs: f64,
    /// Sound kept each side of a cut, in seconds.
    pub pad_secs: f64,
}

impl Default for Quiet {
    fn default() -> Self {
        Self {
            floor_db: -35.0,
            min_secs: 0.6,
            pad_secs: 0.12,
        }
    }
}

impl Quiet {
    pub fn is_valid(&self) -> bool {
        (-80.0..=-10.0).contains(&self.floor_db)
            && (0.2..=10.0).contains(&self.min_secs)
            && (0.0..=1.0).contains(&self.pad_secs)
    }
}

/// The quiet stretches to cut, in timeline time, in order.
pub fn quiet_spans(levels: &Levels, q: Quiet) -> Vec<(MediaTime, MediaTime)> {
    if levels.step <= 0.0 || !levels.step.is_finite() {
        return Vec::new();
    }
    let total = levels.step * as_f64(levels.db.len());
    let mut spans = Vec::new();
    let mut start: Option<usize> = None;
    // A trailing loud sample closes the last run.
    for (i, &db) in levels.db.iter().chain(std::iter::once(&0.0)).enumerate() {
        match (db <= q.floor_db, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                start = None;
                let (a, b) = (levels.step * as_f64(s), levels.step * as_f64(i));
                if b - a < q.min_secs {
                    continue;
                }
                // No padding where the pause meets the very start or end.
                let a = if s == 0 { 0.0 } else { a + q.pad_secs };
                let b = if b >= total { total } else { b - q.pad_secs };
                if b - a >= 0.05
                    && let (Some(a), Some(b)) =
                        (MediaTime::from_secs_f64(a), MediaTime::from_secs_f64(b))
                {
                    spans.push((a, b));
                }
            }
            _ => {}
        }
    }
    spans
}

/// The stretches with sound (speech), in timeline time: everything that
/// isn't a pause. Shorter than 0.1 s is dropped.
pub fn loud_spans(levels: &Levels, q: Quiet) -> Vec<(MediaTime, MediaTime)> {
    let Some(total) = MediaTime::from_secs_f64(levels.step * as_f64(levels.db.len())) else {
        return Vec::new();
    };
    let mut spans = Vec::new();
    let mut cursor = MediaTime::ZERO;
    for (a, b) in quiet_spans(levels, q)
        .into_iter()
        .chain(std::iter::once((total, total)))
    {
        if a - cursor >= MediaTime::from_millis(100) {
            spans.push((cursor, a));
        }
        cursor = cursor.max(b);
    }
    spans
}

#[allow(clippy::cast_precision_loss)]
fn as_f64(n: usize) -> f64 {
    n as f64
}

pub(crate) fn read_levels(path: &Path) -> Result<Levels, ExportError> {
    let bytes = fs::read(path)?;
    serde_json::from_slice(&bytes).map_err(|_| ExportError::Helper {
        code: "levels_failed".into(),
        message: "Couldn't read the sound levels.".into(),
    })
}
