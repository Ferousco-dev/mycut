//! Sound waves for the timeline: how loud a file is every 10 ms.

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::{ExportError, cache_dir, fnv, helper, run_helper};

/// Loudness values per second of sound.
pub const PEAKS_PER_SECOND: u32 = 100;
/// Longest file read for a wave: 3 hours, 1 MB of peaks.
const MAX_PEAKS: u64 = 3 * 3600 * PEAKS_PER_SECOND as u64;

/// How loud `file` is every 10 ms, 0 (silent, -60 dB or less) to 255
/// (full scale). Empty when the file has no sound. Kept in the cache, so
/// each file is read once until it changes.
pub fn peaks(file: &Path) -> Result<Vec<u8>, ExportError> {
    let meta = fs::metadata(file)?;
    let changed = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    let key = format!("{}|{}|{changed}", file.display(), meta.len());
    let dir = cache_dir()?.join("peaks");
    fs::create_dir_all(&dir)?;
    let cached = dir.join(format!("{:016x}.bin", fnv(key.as_bytes())));
    if let Ok(bytes) = fs::read(&cached) {
        return Ok(bytes);
    }
    let partial = cached.with_extension("partial");
    let cancel = AtomicBool::new(false);
    run_helper(
        &helper()?,
        &[OsStr::new("peaks"), file.as_os_str(), partial.as_os_str()],
        &partial,
        &cancel,
        &mut |_| {},
    )?;
    let mut bytes = fs::read(&partial)?;
    #[allow(clippy::cast_possible_truncation)]
    bytes.truncate(MAX_PEAKS as usize);
    fs::rename(&partial, &cached)?;
    Ok(bytes)
}
