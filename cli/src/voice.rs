//! `mycut voice`: Claude writes a line and it's spoken onto the timeline.

use std::path::Path;

use mycut_project::{Author, ClipContent, Project, TrackKind, file};
use serde_json::{Value, json};

use crate::Failure;
use crate::project::run_tool;

/// A spoken line, saved but not on the timeline yet.
pub(crate) struct Spoken {
    pub file: std::path::PathBuf,
    pub seconds: f64,
    /// "your voice" or the built-in voice's name.
    pub who: String,
}

/// The voice to use: the one named, else the owner's own, else alba.
fn pick_voice(voice: Option<&str>) -> String {
    match voice {
        Some(v) => v.to_owned(),
        None => mycut_media::default_voice().map_or_else(
            || mycut_media::FALLBACK_VOICE.to_owned(),
            |p| p.display().to_string(),
        ),
    }
}

/// Speaks `text` into the project's voice folder. `path` is absolute.
pub(crate) fn speak_line(path: &Path, text: &str, voice: Option<&str>) -> Result<Spoken, Failure> {
    let dir = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(mycut_media::VOICE_FOLDER);
    std::fs::create_dir_all(&dir).map_err(|e| Failure::Export(e.into()))?;
    let out = mycut_media::free_path(&dir.join("Line.wav"));
    let voice = pick_voice(voice);
    eprintln!("speaking on this Mac");
    mycut_media::speak(text, &voice, &out).map_err(Failure::Export)?;
    let seconds = mycut_media::lengths(std::iter::once(out.as_path()))
        .map_err(Failure::Export)?
        .first()
        .copied()
        .flatten()
        .ok_or_else(|| Failure::Usage("The spoken line came out empty.".into()))?;
    let who = if Path::new(&voice).is_absolute() {
        "your voice".to_owned()
    } else {
        voice
    };
    Ok(Spoken {
        file: out,
        seconds,
        who,
    })
}

/// Puts a spoken line on a voice track at `start` (a time like `3.2s`).
pub(crate) fn place_line(
    path: &Path,
    line: &Spoken,
    start: &str,
    author: Author,
) -> Result<Value, Failure> {
    let length = format!("{:.3}s", line.seconds);
    let imported = run_tool(
        path,
        "media.import",
        &json!({ "path": line.file, "kind": "audio", "length": length }),
        author.clone(),
    )?;
    let track = voice_track(path, start, line.seconds, author.clone())?;
    let added = run_tool(
        path,
        "clip.add",
        &json!({ "media": imported["created"][0], "at": start, "length": length, "track": track }),
        author,
    )?;
    Ok(json!({
        "voice": line.who,
        "file": line.file,
        "seconds": line.seconds,
        "clip": added["created"][0],
        "at": start,
        "track": track,
    }))
}

/// Speaks `text` and puts it on a voice track at `at`, or right after the
/// last voice line when `at` is left out.
pub(crate) fn voice(
    path: &Path,
    text: &str,
    voice: Option<&str>,
    at: Option<&str>,
    author: Author,
) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let path = std::fs::canonicalize(path).map_err(|e| Failure::Export(e.into()))?;
    let line = speak_line(&path, text, voice)?;
    let start = match at {
        Some(t) => t.to_string(),
        None => format!("{:.3}s", after_last_line(&project)),
    };
    place_line(&path, &line, &start, author)
}

fn is_voice_clip(project: &Project, content: &ClipContent) -> bool {
    match content {
        ClipContent::Media { media, .. } => project
            .media(*media)
            .is_some_and(|m| mycut_media::is_voice_file(&m.path)),
        ClipContent::Text(_) => false,
    }
}

/// Seconds where the last voice line ends, or 0.
fn after_last_line(project: &Project) -> f64 {
    project
        .timeline
        .audio
        .iter()
        .flat_map(|t| &t.clips)
        .filter(|c| is_voice_clip(project, &c.content))
        .map(|c| c.end().as_secs_f64())
        .fold(0.0, f64::max)
}

/// A sound track holding only voice lines with room at `start`, made if needed.
fn voice_track(path: &Path, start: &str, seconds: f64, author: Author) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let from = mycut_time::MediaTime::parse(start, project.settings.frame_rate)
        .map_err(|_| Failure::Usage("Give --at as a time such as 3s or 1:05.".into()))?
        .as_secs_f64();
    let to = from + seconds;
    let free = project.timeline.audio.iter().find(|t| {
        t.kind == TrackKind::Audio
            && !t.locked
            && t.clips.iter().all(|c| is_voice_clip(&project, &c.content))
            && !t
                .clips
                .iter()
                .any(|c| from < c.end().as_secs_f64() && c.start.as_secs_f64() < to)
    });
    if let Some(t) = free {
        return Ok(json!(t.id));
    }
    let made = run_tool(path, "track.add", &json!({ "kind": "audio" }), author)?;
    Ok(made["created"][0].clone())
}
