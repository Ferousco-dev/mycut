//! Export a `MyCut` project to a video file with Apple's video engine.
//!
//! The project is turned into a plain [`Plan`] here, in Rust, where it has
//! been checked. The bundled `mycut-av` helper (Swift, the files in `helper/`)
//! reads the plan and does the decoding, drawing and encoding.

use std::ffi::OsStr;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use mycut_project::{ClipContent, Credit, FilmLook, MediaKind, Project, Track, TrackKind};
use mycut_time::MediaTime;
use serde::Serialize;

mod align;
mod captions;
mod peaks;
mod plan;
mod proxy;
mod publish;
mod quiet;
mod record;
mod reverse;
mod screen;
pub(crate) mod sounds;
mod speech;
mod transcript;
mod voice;
mod whisper;
mod words;

pub use captions::{Line, Word, lines};
pub use peaks::{PEAKS_PER_SECOND, peaks};
pub use plan::{Item, Layer, Look, Plan, Sound, TextSpec};
pub use proxy::{PREVIEW_SIDE, preview_copy};
pub use publish::{Encoding, LOWEST_KBPS, Platform, encode_for};
pub use quiet::{Levels, Quiet, loud_spans, quiet_spans};
pub use record::{
    MAX_PIECE_SECS, Piece, Running, Target, running as recording_now, start as start_recording,
    stop as stop_recording, target_arg, targets as record_targets,
};
pub use reverse::reverse_copy;
pub use screen::{
    Action as ScreenAction, Element as ScreenElement, MAX_TYPE_CHARS, ScreenMap, Spot, act,
    last_screen, markdown as screen_markdown, read_screen,
};
pub use sounds::lengths;
pub use sounds::{MAX_RESULTS, OwnSound, find as find_sounds, folder as sounds_folder};
pub use speech::{quiet_parts, speech_parts, voice_and_music};
pub use transcript::{Phrase, phrases, retakes, word_cuts};
pub use voice::{
    FALLBACK_VOICE, MAX_LINE_CHARS, VOICE_FOLDER, default_voice, is_voice_file, speak, tts_dir,
};
pub use whisper::{transcribe_whisper, whisper_ready};

/// The helper, compiled by `build.rs`.
const HELPER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mycut-av"));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Codec {
    /// Plays everywhere.
    H264,
    /// About half the size, for newer devices.
    Hevc,
}

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("There's nothing on the timeline to export.")]
    Empty,
    #[error("{message}")]
    Helper { code: String, message: String },
    #[error("The export was stopped.")]
    Cancelled,
    #[error("Couldn't write the video file. Check there's space on the disk.")]
    Io(#[from] std::io::Error),
}

impl ExportError {
    pub fn code(&self) -> &str {
        match self {
            Self::Empty => "empty",
            Self::Helper { code, .. } => code,
            Self::Cancelled => "cancelled",
            Self::Io(_) => "io",
        }
    }
}

/// Seconds as the helper wants them.
fn s(t: MediaTime) -> f64 {
    t.as_secs_f64()
}

/// Everything the helper needs, and nothing it doesn't.
pub fn plan(project: &Project, codec: Codec) -> Result<Plan, ExportError> {
    let duration = project.timeline.duration();
    if duration <= MediaTime::ZERO {
        return Err(ExportError::Empty);
    }
    let tl = &project.timeline;
    let mut layers = Vec::new();
    let mut audio = Vec::new();
    for track in std::iter::once(&tl.main).chain(&tl.overlays) {
        if !track.hidden {
            let mut items: Vec<_> = track.clips.iter().map(|c| plan::item(project, c)).collect();
            if track.kind == TrackKind::Main {
                plan::link_transitions(&track.clips, &mut items);
            }
            // Captions whose words appear as they're spoken become one piece per word.
            let clips = track
                .clips
                .iter()
                .zip(items)
                .filter_map(|(c, item)| item.map(|i| words::word_items(c, i)))
                .flatten()
                .collect();
            layers.push(Layer { clips });
        }
        sounds(project, track, MediaKind::Video, &mut audio);
    }
    for track in &tl.audio {
        sounds(project, track, MediaKind::Audio, &mut audio);
    }
    let rate = project.settings.frame_rate;
    Ok(Plan {
        width: project.settings.width,
        height: project.settings.height,
        fps_num: rate.num(),
        fps_den: rate.den(),
        duration: s(duration),
        codec,
        layers,
        audio,
        loudness: None,
    })
}

/// Loudness for social video, in LUFS.
pub const SOCIAL_LOUDNESS: f64 = -14.0;

fn sounds(project: &Project, track: &Track, kind: MediaKind, out: &mut Vec<Sound>) {
    if track.muted {
        return;
    }
    for c in &track.clips {
        if let ClipContent::Media { media, kind: k } = &c.content
            && *k == kind
            && c.speed > 0.0
            && let Some(asset) = project.media(*media)
        {
            out.push(Sound {
                path: asset.path.clone(),
                at: s(c.start),
                from: s(c.source_start),
                length: s(c.duration),
                speed: f64::from(c.speed),
                volume: f64::from(c.volume),
                fade_in: s(c.fade_in),
                fade_out: s(c.fade_out),
                envelope: plan::envelope(c),
            });
        }
    }
}

/// Exports to `out`, calling `progress` with 0 to 1 as it goes. Setting
/// `cancel` stops it at the next progress step.
/// `loudness` evens the whole mix out to that many LUFS (see
/// [`SOCIAL_LOUDNESS`]); `None` leaves it as mixed.
pub fn export(
    project: &Project,
    out: &Path,
    codec: Codec,
    loudness: Option<f64>,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64),
) -> Result<(), ExportError> {
    if loudness.is_some_and(|l| !(-30.0..=-5.0).contains(&l)) {
        return Err(ExportError::Helper {
            code: "bad_arg".into(),
            message: "Loudness must be between -30 and -5 LUFS.".into(),
        });
    }
    let mut plan = plan(project, codec)?;
    plan.loudness = loudness;
    let helper = helper()?;
    let plan_path = std::env::temp_dir().join(format!("mycut-plan-{}.json", std::process::id()));
    fs::write(
        &plan_path,
        serde_json::to_vec(&plan).map_err(std::io::Error::other)?,
    )?;
    for item in plan.layers.iter().flat_map(|l| &l.clips) {
        if item
            .look
            .film
            .as_ref()
            .is_some_and(|f| !Path::new(f).exists())
        {
            let _ = fs::remove_file(&plan_path);
            return Err(ExportError::Helper {
                code: "film_missing".into(),
                message: "A film look isn't downloaded yet. Open Filters and click it once.".into(),
            });
        }
    }
    let args = [OsStr::new("export"), plan_path.as_os_str(), out.as_os_str()];
    let result = run_helper(&helper, &args, out, cancel, &mut progress);
    let _ = fs::remove_file(&plan_path);
    if result.is_ok() {
        write_credits(project, out)?;
    }
    result
}

/// Largest file `fetch` will save.
pub const MAX_FETCH_BYTES: u64 = 50 * 1024 * 1024;

/// Downloads one https file to `out` with Apple's networking, refusing
/// anything over `max_bytes` (at most `MAX_FETCH_BYTES`).
pub fn fetch(
    url: &str,
    out: &Path,
    max_bytes: u64,
    cancel: &AtomicBool,
) -> Result<(), ExportError> {
    if !url.starts_with("https://") {
        return Err(ExportError::Helper {
            code: "bad_url".into(),
            message: "MyCut only downloads over https.".into(),
        });
    }
    let helper = helper()?;
    let max = max_bytes.min(MAX_FETCH_BYTES).to_string();
    let args = [
        OsStr::new("fetch"),
        OsStr::new(url),
        out.as_os_str(),
        OsStr::new(&max),
    ];
    run_helper(&helper, &args, out, cancel, &mut |_| {})
}

/// Where `MyCut` keeps its own downloads and the helper.
pub fn cache_dir() -> Result<PathBuf, ExportError> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| ExportError::Io(std::io::Error::other("HOME is not set")))?;
    Ok(home.join("Library/Caches/dev.feranmi.mycut"))
}

/// Where a film look's colour table lives once downloaded.
pub fn film_path(look: FilmLook) -> Result<PathBuf, ExportError> {
    Ok(cache_dir()?
        .join("looks")
        .join(format!("{}.cube", look.name())))
}

/// Credits for every online file the timeline uses, in timeline order, once each.
pub fn credits(project: &Project) -> Vec<Credit> {
    let tl = &project.timeline;
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for track in std::iter::once(&tl.main)
        .chain(&tl.overlays)
        .chain(&tl.audio)
    {
        for clip in &track.clips {
            if let ClipContent::Media { media, .. } = clip.content {
                if seen.contains(&media) {
                    continue;
                }
                seen.push(media);
                if let Some(credit) = project.media(media).and_then(|m| m.credit.clone()) {
                    out.push(credit);
                }
            }
        }
    }
    out
}

/// Saves "<video name> credits.txt" next to an export that uses online files.
fn write_credits(project: &Project, out: &Path) -> Result<(), ExportError> {
    let list = credits(project);
    if list.is_empty() {
        return Ok(());
    }
    let stem = out.file_stem().and_then(|s| s.to_str()).unwrap_or("Export");
    let text: String = list.iter().fold(String::new(), |mut all, c| {
        all.push_str(&c.line);
        all.push('\n');
        all
    });
    fs::write(out.with_file_name(format!("{stem} credits.txt")), text)?;
    Ok(())
}

/// Listens to the timeline's sound with the Mac's own speech recognition
/// and returns the words with their timeline times. Nothing leaves the Mac.
pub fn transcribe(
    project: &Project,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64),
) -> Result<Vec<Word>, ExportError> {
    let plan = plan(project, Codec::H264)?;
    let helper = helper()?;
    let tag = format!(
        "{}-{}",
        std::process::id(),
        fnv(project.media.len().to_string().as_bytes())
    );
    let plan_path = std::env::temp_dir().join(format!("mycut-captions-{tag}.json"));
    let words_path = std::env::temp_dir().join(format!("mycut-words-{tag}.json"));
    fs::write(
        &plan_path,
        serde_json::to_vec(&plan).map_err(std::io::Error::other)?,
    )?;
    let args = [
        OsStr::new("transcribe"),
        plan_path.as_os_str(),
        words_path.as_os_str(),
    ];
    let result = run_helper(&helper, &args, &words_path, cancel, &mut progress)
        .and_then(|()| captions::read_words(&words_path));
    let _ = fs::remove_file(&plan_path);
    let _ = fs::remove_file(&words_path);
    result
}

fn run_helper(
    helper: &Path,
    args: &[&OsStr],
    out: &Path,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(f64),
) -> Result<(), ExportError> {
    let mut child = Command::new(helper)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut failure = None;
    let mut finished = false;
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines() {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_file(out);
                return Err(ExportError::Cancelled);
            }
            let line = line?;
            if let Some(p) = line.strip_prefix("progress ") {
                if let Ok(v) = p.parse::<f64>() {
                    progress(v.clamp(0.0, 1.0));
                }
            } else if line == "done" {
                finished = true;
            } else if let Some(rest) = line.strip_prefix("error ") {
                let (code, message) = rest.split_once(' ').unwrap_or((rest, "The export failed."));
                failure = Some(ExportError::Helper {
                    code: code.to_owned(),
                    message: message.to_owned(),
                });
            }
        }
    }
    let status = child.wait()?;
    remove_scratch(out);
    match failure {
        Some(err) => Err(err),
        None if finished && status.success() => Ok(()),
        None => Err(ExportError::Helper {
            code: "export_failed".into(),
            message: "The export stopped without finishing.".into(),
        }),
    }
}

/// Deletes the scratch files Apple's video writer leaves beside a file it wrote
/// (`clip.mp4.sb-1a2b3c-Xy9z`), which it never cleans up itself.
fn remove_scratch(out: &Path) {
    let (Some(dir), Some(name)) = (out.parent(), out.file_name()) else {
        return;
    };
    let prefix = format!("{}.sb-", name.to_string_lossy());
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Puts the helper in the user's cache folder, once per helper version.
fn helper() -> Result<PathBuf, ExportError> {
    let dir = cache_dir()?;
    let path = dir.join(format!("mycut-av-{:016x}", fnv(HELPER)));
    if fs::metadata(&path).is_ok_and(|m| m.len() == HELPER.len() as u64) {
        return Ok(path);
    }
    fs::create_dir_all(&dir)?;
    let partial = path.with_extension("partial");
    {
        let mut file = fs::File::create(&partial)?;
        file.write_all(HELPER)?;
        file.sync_all()?;
    }
    fs::set_permissions(&partial, fs::Permissions::from_mode(0o755))?;
    fs::rename(&partial, &path)?;
    Ok(path)
}

/// A stable fingerprint, so a new helper gets a new file name.
pub(crate) fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A file name next to `wanted` that doesn't exist yet: "Name.mp4",
/// "Name 2.mp4", "Name 3.mp4" and so on.
pub fn free_path(wanted: &Path) -> PathBuf {
    if !wanted.exists() {
        return wanted.to_path_buf();
    }
    let stem = wanted
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Export");
    let ext = wanted.extension().and_then(|s| s.to_str()).unwrap_or("mp4");
    let dir = wanted.parent().unwrap_or_else(|| Path::new("."));
    (2..10_000)
        .map(|n| dir.join(format!("{stem} {n}.{ext}")))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(format!("{stem} copy.{ext}")))
}

#[cfg(test)]
mod tests;
