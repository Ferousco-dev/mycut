//! Light preview copies of big videos, so the editor's viewer plays
//! smoothly. A screen recording on a Retina Mac is about 3600 by 2300;
//! played two or three times faster, that is more than the viewer can
//! decode, and playback freezes. Export always reads the original file.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use crate::{ExportError, cache_dir, fnv, helper, run_helper};

/// The long side of a preview copy, in pixels.
pub const PREVIEW_SIDE: u32 = 1280;

/// One copy is made at a time; a second ask for the same file waits and
/// then finds it made.
static MAKING: Mutex<()> = Mutex::new(());

/// Where the preview copy of `source` lives. The name changes when the
/// file does, so an edited file gets a fresh copy.
fn copy_path(source: &Path) -> Result<PathBuf, ExportError> {
    let meta = fs::metadata(source)?;
    let age = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let key = format!("{}|{}|{age}|{PREVIEW_SIDE}", source.display(), meta.len());
    Ok(cache_dir()?
        .join("previews")
        .join(format!("{:016x}.mp4", fnv(key.as_bytes()))))
}

/// The file the viewer should play for the video `source`: a copy
/// [`PREVIEW_SIDE`] pixels on its long side when the original is bigger
/// than 1920 (made once, then reused), or `source` itself otherwise.
pub fn preview_copy(source: &Path) -> Result<PathBuf, ExportError> {
    let out = copy_path(source)?;
    // Written when the helper decides the original is fine as it is.
    let fine = out.with_extension("original");
    let _one = MAKING.lock().unwrap_or_else(PoisonError::into_inner);
    if out.exists() {
        return Ok(out);
    }
    if fine.exists() {
        return Ok(source.to_path_buf());
    }
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir)?;
    }
    let partial = out.with_extension("partial.mp4");
    let side = PREVIEW_SIDE.to_string();
    let args = [
        "proxy".as_ref(),
        source.as_os_str(),
        partial.as_os_str(),
        side.as_ref(),
    ];
    let made = run_helper(
        &helper()?,
        &args,
        &partial,
        &AtomicBool::new(false),
        &mut |_| {},
    );
    if let Err(e) = made {
        let _ = fs::remove_file(&partial);
        return Err(e);
    }
    if partial.exists() {
        fs::rename(&partial, &out)?;
        Ok(out)
    } else {
        fs::write(&fine, b"")?;
        Ok(source.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_file_gets_a_new_copy() {
        let dir = std::env::temp_dir().join(format!("mycut-preview-{}", std::process::id()));
        fs::create_dir_all(&dir).ok();
        let file = dir.join("clip.mov");
        fs::write(&file, b"one").ok();
        let first = copy_path(&file).ok();
        fs::write(&file, b"longer").ok();
        let second = copy_path(&file).ok();
        let _ = fs::remove_dir_all(&dir);
        assert!(first.is_some());
        assert_ne!(first, second);
    }
}
