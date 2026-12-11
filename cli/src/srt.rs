//! `mycut srt`: the captions as an SRT file, for video sites.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use mycut_project::{ClipContent, Project, file};
use serde_json::{Value, json};

use crate::Failure;

/// SRT text for the newest caption track, or `None` when there isn't one.
pub(crate) fn srt_text(project: &Project) -> Option<String> {
    let track = project
        .timeline
        .overlays
        .iter()
        .rev()
        .find(|t| t.captions)?;
    let mut out = String::new();
    let mut n = 0;
    for c in &track.clips {
        let ClipContent::Text(style) = &c.content else {
            continue;
        };
        let text = if style.caps {
            style.text.to_uppercase()
        } else {
            style.text.clone()
        };
        n += 1;
        let _ = write!(
            out,
            "{n}\n{} --> {}\n{}\n\n",
            stamp(c.start.as_secs_f64()),
            stamp(c.end().as_secs_f64()),
            text.trim()
        );
    }
    (n > 0).then_some(out)
}

/// `HH:MM:SS,mmm`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn stamp(secs: f64) -> String {
    let ms = (secs.max(0.0) * 1000.0).round() as u64;
    format!(
        "{:02}:{:02}:{:02},{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

pub(crate) fn srt(path: &Path, out: Option<PathBuf>) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let text = srt_text(&project).ok_or_else(|| {
        Failure::Usage("There are no captions yet. Run `mycut captions` first.".into())
    })?;
    let out = out.unwrap_or_else(|| mycut_media::free_path(&path.with_extension("srt")));
    std::fs::write(&out, text).map_err(|e| Failure::Export(e.into()))?;
    Ok(json!({ "srt": out }))
}

#[cfg(test)]
mod tests {
    use super::stamp;

    #[test]
    fn stamps_read_like_srt() {
        assert_eq!(stamp(0.0), "00:00:00,000");
        assert_eq!(stamp(3725.4567), "01:02:05,457");
    }
}
