//! Spoken lines with the owner's own Pocket TTS install (decision 0006,
//! AI-8): run as an outside program by fixed path, never through a shell.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::ExportError;

/// Longest line spoken in one go.
pub const MAX_LINE_CHARS: usize = 1000;
/// Where voice lines are saved, next to the project. Sound in a folder with
/// this name counts as speech when music is ducked.
pub const VOICE_FOLDER: &str = "MyCut voice";

fn failed(code: &str, message: &str) -> ExportError {
    ExportError::Helper {
        code: code.into(),
        message: message.into(),
    }
}

/// The Pocket TTS folder: `MYCUT_POCKET_TTS`, or `~/Desktop/AI Models/pocket-tts`.
pub fn tts_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("MYCUT_POCKET_TTS") {
        return Some(PathBuf::from(dir));
    }
    let home = std::env::var_os("HOME")?;
    Some(Path::new(&home).join("Desktop/AI Models/pocket-tts"))
}

/// The owner's own voice to clone when no voice is named: `MYCUT_VOICE`,
/// or `my_voice` (any sound file type) in the Pocket TTS folder.
pub fn default_voice() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("MYCUT_VOICE") {
        return Some(PathBuf::from(v)).filter(|p| p.is_file());
    }
    let dir = tts_dir()?;
    ["wav", "m4a", "mp3", "caf", "aiff"]
        .iter()
        .map(|ext| dir.join(format!("my_voice.{ext}")))
        .find(|p| p.is_file())
}

/// Built-in voice used when the owner has no recording of their own.
pub const FALLBACK_VOICE: &str = "alba";

/// A built-in voice name such as `alba`, or a recording to clone.
fn voice_ok(voice: &str) -> bool {
    let named = !voice.is_empty()
        && voice.len() <= 40
        && voice
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    let recording = Path::new(voice).is_absolute()
        && Path::new(voice)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| {
                matches!(
                    e.to_ascii_lowercase().as_str(),
                    "wav" | "mp3" | "m4a" | "caf" | "aiff"
                )
            })
        && Path::new(voice).is_file();
    named || recording
}

/// Speaks `text` in `voice` into a new WAV file at `out`.
pub fn speak(text: &str, voice: &str, out: &Path) -> Result<(), ExportError> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_LINE_CHARS {
        return Err(failed("bad_text", "Give a line of 1 to 1000 characters."));
    }
    if text.chars().any(|c| c.is_control() && c != '\n') {
        return Err(failed(
            "bad_text",
            "The line has characters that can't be spoken.",
        ));
    }
    if !voice_ok(voice) {
        return Err(failed(
            "bad_voice",
            "Use a built-in voice name such as alba or marius, or the full path of a recording to clone.",
        ));
    }
    let dir = tts_dir().ok_or_else(|| {
        failed(
            "no_voice_tool",
            "Set MYCUT_POCKET_TTS to your Pocket TTS folder.",
        )
    })?;
    let program = dir.join(".venv/bin/pocket-tts");
    if !program.is_file() {
        return Err(failed(
            "no_voice_tool",
            &format!(
                "Pocket TTS isn't at {}. Install it there or set MYCUT_POCKET_TTS.",
                dir.display()
            ),
        ));
    }
    // Pocket TTS only reads 16-bit WAV, so other recordings get a WAV copy.
    let voice_arg = if Path::new(voice).is_absolute() {
        wav_copy(Path::new(voice))?
    } else {
        PathBuf::from(voice)
    };
    let output = Command::new(&program)
        .args(["generate", "-q", "--text", text, "--voice"])
        .arg(&voice_arg)
        .arg("--output-path")
        .arg(out)
        // Its own model cache. MyCut only points to it, never reads it.
        .env("HF_HOME", dir.join("hf-cache"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !output.success() || !out.is_file() {
        return Err(failed(
            "voice_failed",
            "Pocket TTS couldn't speak that line. Try it with say.sh in your Pocket TTS folder to see why.",
        ));
    }
    // Pocket TTS leaves quiet at both ends; take it off so lines flow.
    if let Some(trimmed) = std::fs::read(out)
        .ok()
        .and_then(|b| crate::align::trim_silence(&b))
    {
        std::fs::write(out, trimmed)?;
    }
    Ok(())
}

/// A mono 16-bit WAV copy of a voice recording, made once and kept in
/// the cache. WAV files are copied too, since they may be 24-bit or stereo.
fn wav_copy(recording: &Path) -> Result<PathBuf, ExportError> {
    let meta = std::fs::metadata(recording)?;
    let stamp = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let key = format!("{}|{}|{}", recording.display(), meta.len(), stamp);
    let dir = crate::cache_dir()?.join("voices");
    std::fs::create_dir_all(&dir)?;
    let out = dir.join(format!("{:016x}.wav", crate::fnv(key.as_bytes())));
    if out.is_file() {
        return Ok(out);
    }
    let args = [
        std::ffi::OsStr::new("towav"),
        recording.as_os_str(),
        out.as_os_str(),
    ];
    let cancel = std::sync::atomic::AtomicBool::new(false);
    crate::run_helper(&crate::helper()?, &args, &out, &cancel, &mut |_| {})?;
    Ok(out)
}

/// Whether a sound file is a voice line `mycut voice` made.
pub fn is_voice_file(path: &str) -> bool {
    Path::new(path)
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|n| n == VOICE_FOLDER)
}
