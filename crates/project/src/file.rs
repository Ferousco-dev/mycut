//! Saving and opening projects as JSON.
//!
//! A project file is never trusted: opening one checks every rule the
//! commands keep (sorted clips, no overlaps, a gap-free main track, known
//! media, values in range), so a hand-edited or AI-written file can't put
//! the editor in a state no command could reach.

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::Path;

use mycut_time::MediaTime;
use serde::{Deserialize, Serialize};

use crate::History;
use crate::command::{MAX_SIZE_PX, MAX_TEXT_CHARS};
use crate::model::{ClipContent, Id, Project, Track, TrackKind};

/// The `format` field every project file carries.
pub const FORMAT: &str = "mycut-project";
/// The newest file version this build reads and writes.
pub const VERSION: u32 = 1;
/// Project files are small; anything bigger is refused before parsing.
pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct FileRef<P> {
    format: String,
    version: u32,
    project: P,
}

/// Why a project file couldn't be opened or saved.
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("The project file couldn't be read or written.")]
    Io(#[from] std::io::Error),
    #[error("The project file is too big to be a MyCut project.")]
    TooBig,
    #[error("This isn't a MyCut project file.")]
    NotAProject,
    #[error("This project was saved by a newer MyCut. Update MyCut to open it.")]
    TooNew,
    #[error("The project file is damaged: {0}")]
    Invalid(String),
}

impl FileError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io(_) => "io",
            Self::TooBig => "too_big",
            Self::NotAProject => "not_a_project",
            Self::TooNew => "too_new",
            Self::Invalid(_) => "invalid_project",
        }
    }
}

/// The project as pretty JSON, ready to write to disk.
pub fn to_json(project: &Project) -> Result<String, FileError> {
    let file = FileRef {
        format: FORMAT.to_owned(),
        version: VERSION,
        project,
    };
    serde_json::to_string_pretty(&file).map_err(|e| FileError::Invalid(e.to_string()))
}

/// Reads and checks a project from JSON text.
pub fn from_json(text: &str) -> Result<Project, FileError> {
    #[derive(Deserialize)]
    struct Head {
        format: String,
        version: u32,
    }
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(FileError::TooBig);
    }
    let head: Head = serde_json::from_str(text).map_err(|_| FileError::NotAProject)?;
    if head.format != FORMAT {
        return Err(FileError::NotAProject);
    }
    if head.version > VERSION {
        return Err(FileError::TooNew);
    }
    let file: FileRef<Project> =
        serde_json::from_str(text).map_err(|e| FileError::Invalid(e.to_string()))?;
    validate(&file.project).map_err(|why| FileError::Invalid(why.to_owned()))?;
    Ok(file.project)
}

/// Opens a project file from disk.
pub fn open(path: &Path) -> Result<Project, FileError> {
    if fs::metadata(path)?.len() > MAX_FILE_BYTES {
        return Err(FileError::TooBig);
    }
    from_json(&fs::read_to_string(path)?)
}

/// Saves safely: writes a temporary file next to the target, then renames
/// it over the old one, so a crash never leaves half a project behind.
pub fn save(project: &Project, path: &Path) -> Result<(), FileError> {
    write_atomic(path, &to_json(project)?)
}

/// Where a project's undo history lives: next to it, with `.history` added.
pub fn history_path(path: &Path) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".history");
    name.into()
}

const MAX_HISTORY_BYTES: u64 = 200 * 1024 * 1024;

/// Reads the undo history saved next to a project. A missing or damaged
/// history just means nothing to undo; it never stops the project opening.
pub fn open_history(path: &Path) -> History {
    let path = history_path(path);
    let readable = fs::metadata(&path).is_ok_and(|m| m.len() <= MAX_HISTORY_BYTES);
    if !readable {
        return History::default();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_history(history: &History, path: &Path) -> Result<(), FileError> {
    let json = serde_json::to_string(history).map_err(|e| FileError::Invalid(e.to_string()))?;
    write_atomic(&history_path(path), &json)
}

fn write_atomic(path: &Path, json: &str) -> Result<(), FileError> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".saving");
    let tmp = Path::new(&tmp);
    {
        let mut file = fs::File::create(tmp)?;
        file.write_all(json.as_bytes())?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }
    fs::rename(tmp, path)?;
    Ok(())
}

/// Checks every rule the commands keep. Returns a short reason on failure.
pub fn validate(project: &Project) -> Result<(), &'static str> {
    let s = &project.settings;
    if !(16..=MAX_SIZE_PX).contains(&s.width) || !(16..=MAX_SIZE_PX).contains(&s.height) {
        return Err("the canvas size is out of range");
    }

    let mut ids = HashSet::new();
    let mut take = |id: Id| -> Result<(), &'static str> {
        if id.0 >= project.next_id || !ids.insert(id) {
            return Err("two things share an id");
        }
        Ok(())
    };

    for m in &project.media {
        take(m.id)?;
        if m.path.is_empty() {
            return Err("a media file has no path");
        }
        if m.duration.is_some_and(|d| d <= MediaTime::ZERO) {
            return Err("a media file has no length");
        }
        if m.credit.as_ref().is_some_and(|c| !c.is_valid()) {
            return Err("a media credit is too long or empty");
        }
    }

    let tl = &project.timeline;
    if tl.main.kind != TrackKind::Main
        || tl.overlays.iter().any(|t| t.kind != TrackKind::Overlay)
        || tl.audio.iter().any(|t| t.kind != TrackKind::Audio)
    {
        return Err("a track is in the wrong place");
    }
    if tl.markers.len() > crate::model::MAX_MARKERS
        || tl.markers.windows(2).any(|w| w[0].at > w[1].at)
        || tl
            .markers
            .iter()
            .any(|m| m.at.is_negative() || m.note.chars().count() > crate::model::MAX_NOTE_CHARS)
    {
        return Err("the markers are out of order or too long");
    }
    for m in &tl.markers {
        take(m.id)?;
    }
    for track in tl.tracks() {
        take(track.id)?;
        for clip in &track.clips {
            take(clip.id)?;
        }
        check_track(project, track)?;
    }
    Ok(())
}

fn check_track(project: &Project, track: &Track) -> Result<(), &'static str> {
    let mut cursor = MediaTime::ZERO;
    for clip in &track.clips {
        if clip.duration <= MediaTime::ZERO || clip.start.is_negative() {
            return Err("a clip has no length or starts before zero");
        }
        if clip.source_start.is_negative() {
            return Err("a clip starts before its media does");
        }
        if track.kind == TrackKind::Main && clip.start != cursor {
            return Err("the main track has a gap");
        }
        if clip.start < cursor {
            return Err("two clips overlap");
        }
        cursor = clip
            .start
            .checked_add(clip.duration)
            .ok_or("a clip is too long")?;

        if !track.accepts(&clip.content) {
            return Err("a clip is on a track that can't hold it");
        }
        match &clip.content {
            ClipContent::Media { media, kind } => {
                let asset = project.media(*media).ok_or("a clip uses missing media")?;
                if !kind.plays(asset.kind) {
                    return Err("a clip's media type doesn't match its file");
                }
                if let Some(length) = asset.duration
                    && clip.source_start + clip.source_len() > length + crate::model::ROUNDING
                {
                    return Err("a clip runs past the end of its media");
                }
            }
            ClipContent::Text(style) => {
                if style.text.chars().count() > MAX_TEXT_CHARS {
                    return Err("a text clip is too long");
                }
                if !style.is_valid() {
                    return Err("a text style is out of range");
                }
            }
        }
        let t = clip.transform;
        if !(0.0..=4.0).contains(&clip.volume)
            || !(0.0..=1.0).contains(&clip.opacity)
            || ![t.x, t.y, t.rotation_deg].iter().all(|v| v.is_finite())
            || !t.scale.is_finite()
            || t.scale <= 0.0
        {
            return Err("a clip setting is out of range");
        }
        if !clip.look.is_valid() {
            return Err("a clip's look is out of range");
        }
        if !(clip.speed == 0.0 || crate::model::SPEED_RANGE.contains(&clip.speed)) {
            return Err("a clip's speed is out of range");
        }
        if clip
            .transition
            .is_some_and(|t| t.length <= MediaTime::ZERO || t.length > crate::model::MAX_TRANSITION)
        {
            return Err("a clip's transition is too long or too short");
        }
        if !clip.keys.is_valid() {
            return Err("a clip's keyframes are out of order or out of range");
        }
        if clip.fade_in.is_negative()
            || clip.fade_out.is_negative()
            || clip.fade_in + clip.fade_out > clip.duration
        {
            return Err("a clip's fades are longer than the clip");
        }
    }
    Ok(())
}
