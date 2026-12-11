//! "Your sounds": a folder the owner fills with their own music and sound
//! effects. Claude lists it, asks for what's missing, and imports from it.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use serde::Serialize;

use crate::{ExportError, helper, run_helper};

/// File types the folder may hold.
const KINDS: [&str; 8] = ["m4a", "mp3", "wav", "aif", "aiff", "caf", "aac", "flac"];
/// How deep to look into subfolders.
const MAX_DEPTH: usize = 4;
/// Most files read from the folder.
const MAX_FILES: usize = 5000;
/// Most results returned, so a broad search stays quick.
pub const MAX_RESULTS: usize = 50;

#[derive(Debug, Serialize)]
pub struct OwnSound {
    /// Path inside the folder, like `whoosh/fast 2.wav`.
    pub name: String,
    pub path: PathBuf,
    /// `None` when the Mac can't read the file.
    pub seconds: Option<f64>,
}

/// `~/Music/MyCut Sounds`, made if missing.
pub fn folder() -> Result<PathBuf, ExportError> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| ExportError::Io(std::io::Error::other("HOME is not set")))?;
    let dir = home.join("Music/MyCut Sounds");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Sound files in `dir` whose path holds every word, at most
/// [`MAX_RESULTS`], with their lengths.
pub fn find(dir: &Path, words: &[String]) -> Result<Vec<OwnSound>, ExportError> {
    let mut files = Vec::new();
    walk(dir, 0, &mut files);
    files.sort();
    let words: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let matched: Vec<(String, PathBuf)> = files
        .into_iter()
        .filter_map(|path| {
            let name = path.strip_prefix(dir).ok()?.to_string_lossy().into_owned();
            let lower = name.to_lowercase();
            words
                .iter()
                .all(|w| lower.contains(w.as_str()))
                .then_some((name, path))
        })
        .take(MAX_RESULTS)
        .collect();
    if matched.is_empty() {
        return Ok(Vec::new());
    }
    let seconds = lengths(matched.iter().map(|(_, p)| p.as_path()))?;
    Ok(matched
        .into_iter()
        .zip(seconds)
        .map(|((name, path), seconds)| OwnSound {
            name,
            path,
            seconds,
        })
        .collect())
}

/// Sound files under `dir`. Skips hidden files and links, so it never leaves the folder.
pub(crate) fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_FILES {
            return;
        }
        let path = entry.path();
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if hidden || kind.is_symlink() {
            continue;
        }
        if kind.is_dir() && depth < MAX_DEPTH {
            walk(&path, depth + 1, out);
        } else if kind.is_file() && is_sound(&path) {
            out.push(path);
        }
    }
}

fn is_sound(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|e| KINDS.contains(&e.to_lowercase().as_str()))
}

/// Lengths in seconds, read by the helper in one go.
pub fn lengths<'a>(paths: impl Iterator<Item = &'a Path>) -> Result<Vec<Option<f64>>, ExportError> {
    let paths: Vec<&Path> = paths.collect();
    let tmp = std::env::temp_dir();
    let list = tmp.join(format!("mycut-sounds-{}.txt", std::process::id()));
    let out = tmp.join(format!("mycut-lengths-{}.txt", std::process::id()));
    // A newline in a file name would split the list, so those go unread.
    let lines: Vec<String> = paths
        .iter()
        .map(|p| p.to_string_lossy().replace('\n', ""))
        .collect();
    fs::write(&list, lines.join("\n"))?;
    let cancel = AtomicBool::new(false);
    let result = run_helper(
        &helper()?,
        &[OsStr::new("lengths"), list.as_os_str(), out.as_os_str()],
        &out,
        &cancel,
        &mut |_| {},
    )
    .and_then(|()| Ok(fs::read_to_string(&out)?));
    let _ = fs::remove_file(&list);
    let _ = fs::remove_file(&out);
    let text = result?;
    let mut seconds: Vec<Option<f64>> = text
        .lines()
        .map(|l| l.parse::<f64>().ok().filter(|s| *s > 0.0))
        .collect();
    seconds.resize(paths.len(), None);
    Ok(seconds)
}
