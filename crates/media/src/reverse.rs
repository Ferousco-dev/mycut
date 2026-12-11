//! Backwards copies of video clips.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use mycut_project::{ClipContent, Id, MediaKind, Project};
use mycut_time::MediaTime;

use crate::{ExportError, fnv, helper, run_helper, s};

/// Renders the part of a video clip it plays, backwards, into `dir`.
/// Returns the new file and its length, ready for the `clip.use_reversed`
/// tool. The copy is silent.
pub fn reverse_copy(
    project: &Project,
    clip: Id,
    dir: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64),
) -> Result<(PathBuf, MediaTime), ExportError> {
    let not_video = || ExportError::Helper {
        code: "bad_clip".into(),
        message: "Only a moving video clip can be reversed.".into(),
    };
    let (_, c) = project.timeline.find_clip(clip).ok_or_else(not_video)?;
    let ClipContent::Media {
        media,
        kind: MediaKind::Video,
    } = &c.content
    else {
        return Err(not_video());
    };
    if c.speed <= 0.0 {
        return Err(not_video());
    }
    let asset = project.media(*media).ok_or_else(not_video)?;
    let played = c.source_len();
    fs::create_dir_all(dir)?;
    let stem = Path::new(&asset.path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("clip");
    let tag = fnv(format!(
        "{}:{}:{}",
        asset.path,
        c.source_start.ticks(),
        played.ticks()
    )
    .as_bytes());
    let out = dir.join(format!("{stem} reversed {:08x}.mov", tag & 0xffff_ffff));
    if !fs::metadata(&out).is_ok_and(|m| m.len() > 0) {
        let helper = helper()?;
        let (from, len) = (s(c.source_start).to_string(), s(played).to_string());
        let args = [
            OsStr::new("reverse"),
            OsStr::new(&asset.path),
            OsStr::new(&from),
            OsStr::new(&len),
            out.as_os_str(),
        ];
        run_helper(&helper, &args, &out, cancel, &mut progress)?;
    }
    Ok((out, played))
}
