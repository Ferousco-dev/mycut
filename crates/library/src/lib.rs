//! Open-licence media from the internet: music and sound effects through
//! `Openverse`, stickers from `OpenMoji` and film looks from a CC0 colour table
//! set. Only the hosts in [`HOSTS`] are ever contacted (RULE.md PLT-2), and
//! only files a search returned are downloaded.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use mycut_media::{ExportError, fetch};
use mycut_project::{Credit, FilmLook};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[cfg(test)]
mod tests;

/// Every host `MyCut` may download from.
pub const HOSTS: [&str; 4] = [
    "api.openverse.org",
    "prod-1.storage.jamendo.com",
    "cdn.freesound.org",
    "raw.githubusercontent.com",
];

/// Only licences that allow any use, money-making videos included.
const LICENSES: &str = "cc0,by,by-sa";
const OPENMOJI: &str = "https://raw.githubusercontent.com/hfg-gmuend/openmoji/15.1.0";
const FILMS: &str = "https://raw.githubusercontent.com/scernst13/HaldCLUT-Cube-Files/5efa3aa58b765919b4f40a4d7d2ae39990107744/Kodak%20Converted";
const PAGE: usize = 20;
const STICKERS_PER_PAGE: usize = 60;

/// Which shelf of the library to search.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shelf {
    Music,
    Effects,
    Stickers,
}

/// One search result, with what the licence asks us to credit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Found {
    /// Unique within the source, safe to use in a file name.
    pub id: String,
    pub shelf: Shelf,
    pub title: String,
    pub creator: String,
    /// Short licence name, like "CC BY 4.0".
    pub license: String,
    /// The full credit line.
    pub line: String,
    /// The work's own page.
    pub page: String,
    /// The file to download.
    pub file: String,
    /// A small picture or the sound itself, for a quick look or listen.
    pub preview: String,
    pub seconds: Option<f64>,
    /// File extension to save it with.
    pub ext: String,
}

impl Found {
    pub fn credit(&self) -> Credit {
        Credit {
            title: self.title.clone(),
            creator: self.creator.clone(),
            license: self.license.clone(),
            url: self.page.clone(),
            line: self.line.clone(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("{0}")]
    Fetch(#[from] ExportError),
    #[error("The search came back unreadable. Try again in a moment.")]
    Unreadable,
    #[error("MyCut won't download from that address.")]
    NotAllowed,
}

impl LibraryError {
    pub fn code(&self) -> &str {
        match self {
            Self::Fetch(e) => e.code(),
            Self::Unreadable => "unreadable",
            Self::NotAllowed => "not_allowed",
        }
    }
}

/// Whether a URL is https on an allowed host.
pub fn allowed(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .is_some_and(|host| HOSTS.contains(&host))
}

/// Percent-encodes a search for a URL query.
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.trim().bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// Searches one shelf. `page` starts at 1.
pub fn search(shelf: Shelf, query: &str, page: usize) -> Result<Vec<Found>, LibraryError> {
    let page = page.clamp(1, 12);
    match shelf {
        Shelf::Stickers => Ok(stickers(&openmoji_index()?, query, page)),
        Shelf::Music | Shelf::Effects => {
            let source = if shelf == Shelf::Music {
                "jamendo"
            } else {
                "freesound"
            };
            let q = if query.trim().is_empty() {
                if shelf == Shelf::Music {
                    "background"
                } else {
                    "whoosh"
                }
            } else {
                query
            };
            let url = format!(
                "https://api.openverse.org/v1/audio/?q={}&source={source}&license={LICENSES}&page_size={PAGE}&page={page}",
                encode(q)
            );
            let body = get(&url, 2 * 1024 * 1024)?;
            Ok(openverse(&body, shelf))
        }
    }
}

/// Reads an `Openverse` audio answer, keeping only results `MyCut` can play
/// and download from an allowed host.
pub fn openverse(body: &[u8], shelf: Shelf) -> Vec<Found> {
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    let text = |v: &Value, key: &str| {
        v.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let mut out = Vec::new();
    for r in value
        .get("results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let ext = match text(r, "filetype").as_str() {
            "mp3" | "mp32" => "mp3",
            "wav" => "wav",
            "flac" => "flac",
            "m4a" => "m4a",
            "aiff" | "aif" => "aiff",
            _ => continue,
        };
        let file = text(r, "url");
        let id = text(r, "id");
        let line = text(r, "attribution");
        if !allowed(&file)
            || id.is_empty()
            || line.is_empty()
            || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            continue;
        }
        let code = text(r, "license");
        let version = text(r, "license_version");
        let license = if code == "cc0" {
            "CC0".to_owned()
        } else {
            format!("CC {} {version}", code.to_uppercase())
                .trim()
                .to_owned()
        };
        #[allow(clippy::cast_precision_loss)] // durations are minutes, not 2^52 ms
        let seconds = r
            .get("duration")
            .and_then(Value::as_u64)
            .map(|ms| ms as f64 / 1000.0);
        out.push(Found {
            id,
            shelf,
            title: cap(&text(r, "title"), 200),
            creator: cap(&text(r, "creator"), 200),
            license,
            line: cap(&line, 590),
            page: cap(&text(r, "foreign_landing_url"), 590),
            preview: file.clone(),
            file,
            seconds,
            ext: ext.to_owned(),
        });
    }
    out
}

fn cap(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// The `OpenMoji` list (about 2 MB), downloaded once and kept.
fn openmoji_index() -> Result<Vec<u8>, LibraryError> {
    let path = mycut_media::cache_dir()?.join("openmoji-15.1.0.json");
    if let Ok(bytes) = fs::read(&path) {
        return Ok(bytes);
    }
    let cancel = AtomicBool::new(false);
    fetch(
        &format!("{OPENMOJI}/data/openmoji.json"),
        &path,
        5 * 1024 * 1024,
        &cancel,
    )?;
    Ok(fs::read(&path).map_err(ExportError::Io)?)
}

/// Stickers whose name or tags contain every word of the search.
pub fn stickers(index: &[u8], query: &str, page: usize) -> Vec<Found> {
    let Ok(Value::Array(all)) = serde_json::from_slice::<Value>(index) else {
        return Vec::new();
    };
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let text = |v: &Value, key: &str| match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    // Closest names first: "fire" before "heart on fire".
    let rank = |m: &Value| {
        let name = text(m, "annotation").to_lowercase();
        let q = words.join(" ");
        u8::from(name != q)
            + u8::from(!name.starts_with(&q))
            + u8::from(!words.iter().all(|w| name.contains(w.as_str())))
    };
    let mut matches: Vec<&Value> = all.iter().collect();
    if !words.is_empty() {
        matches.sort_by_key(|m| rank(m));
    }
    matches
        .into_iter()
        .filter(|m| text(m, "skintone").is_empty())
        .filter(|m| {
            let hay = format!("{} {} {}", text(m, "annotation"), text(m, "tags"), text(m, "openmoji_tags")).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .filter_map(|m| {
            let hex = text(m, "hexcode");
            if hex.is_empty() || !hex.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
                return None;
            }
            let name = text(m, "annotation");
            let author = text(m, "openmoji_author");
            Some(Found {
                id: hex.clone(),
                shelf: Shelf::Stickers,
                line: format!("\"{name}\" emoji by OpenMoji ({author}), openmoji.org, licensed under CC BY-SA 4.0."),
                title: name,
                creator: if author.is_empty() { "OpenMoji".into() } else { author },
                license: "CC BY-SA 4.0".into(),
                page: "https://openmoji.org".into(),
                file: format!("{OPENMOJI}/color/618x618/{hex}.png"),
                preview: format!("{OPENMOJI}/color/72x72/{hex}.png"),
                seconds: None,
                ext: "png".into(),
            })
        })
        .skip((page - 1) * STICKERS_PER_PAGE)
        .take(STICKERS_PER_PAGE)
        .collect()
}

/// Downloads a search result into `dir` (once) and returns where it is.
pub fn download(found: &Found, dir: &Path, cancel: &AtomicBool) -> Result<PathBuf, LibraryError> {
    if !allowed(&found.file) {
        return Err(LibraryError::NotAllowed);
    }
    let folder = dir.join(match found.shelf {
        Shelf::Music => "Music",
        Shelf::Effects => "Sound effects",
        Shelf::Stickers => "Stickers",
    });
    let name: String = found
        .title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '-' {
                c
            } else {
                ' '
            }
        })
        .take(60)
        .collect();
    let short: String = found.id.chars().take(8).collect();
    let path = folder.join(format!(
        "{} {short}.{}",
        name.split_whitespace().collect::<Vec<_>>().join(" "),
        found.ext
    ));
    if !path.exists() {
        fetch(&found.file, &path, mycut_media::MAX_FETCH_BYTES, cancel)?;
    }
    Ok(path)
}

/// Makes sure a film look's colour table is on this Mac (about 1 MB).
pub fn ensure_film(look: FilmLook) -> Result<PathBuf, LibraryError> {
    let path = mycut_media::film_path(look)?;
    if fs::metadata(&path).is_ok_and(|m| m.len() > 0) {
        return Ok(path);
    }
    let url = format!("{FILMS}/{}", encode(look.file()));
    let cancel = AtomicBool::new(false);
    fetch(&url, &path, 3 * 1024 * 1024, &cancel)?;
    if curves(&fs::read_to_string(&path).map_err(ExportError::Io)?).is_none() {
        let _ = fs::remove_file(&path);
        return Err(LibraryError::Unreadable);
    }
    Ok(path)
}

/// Red, green and blue along the grey axis of a downloaded film look, for
/// the live preview (close to the export, not exact).
pub fn film_curves(look: FilmLook) -> Result<[Vec<f32>; 3], LibraryError> {
    let path = ensure_film(look)?;
    curves(&fs::read_to_string(path).map_err(ExportError::Io)?).ok_or(LibraryError::Unreadable)
}

/// Reads a .cube table's grey axis: entry (i, i, i) for each step i.
pub fn curves(cube: &str) -> Option<[Vec<f32>; 3]> {
    let mut size = 0usize;
    let mut rows: Vec<[f32; 3]> = Vec::new();
    for line in cube.lines().map(str::trim) {
        if let Some(n) = line.strip_prefix("LUT_3D_SIZE") {
            size = n.trim().parse().ok().filter(|n| (2..=128).contains(n))?;
            continue;
        }
        let v: Vec<f32> = line
            .split_whitespace()
            .filter_map(|p| p.parse().ok())
            .collect();
        if size > 0 && v.len() == 3 && line.split_whitespace().count() == 3 {
            rows.push([v[0], v[1], v[2]]);
        }
    }
    if size == 0 || rows.len() != size * size * size {
        return None;
    }
    let mut out = [Vec::new(), Vec::new(), Vec::new()];
    for i in 0..size {
        let row = rows[i + i * size + i * size * size];
        for (channel, value) in out.iter_mut().zip(row) {
            channel.push(value.clamp(0.0, 1.0));
        }
    }
    Some(out)
}

fn get(url: &str, max: u64) -> Result<Vec<u8>, LibraryError> {
    if !allowed(url) {
        return Err(LibraryError::NotAllowed);
    }
    let path = std::env::temp_dir().join(format!("mycut-search-{}.json", std::process::id()));
    let cancel = AtomicBool::new(false);
    let result = fetch(url, &path, max, &cancel)
        .map_err(LibraryError::from)
        .and_then(|()| fs::read(&path).map_err(|e| LibraryError::Fetch(ExportError::Io(e))));
    let _ = fs::remove_file(&path);
    result
}
