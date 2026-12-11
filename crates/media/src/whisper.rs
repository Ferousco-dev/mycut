//! Captions with whisper-cli, the owner's own install (decision 0006, AI-8),
//! next to Apple's speech recogniser. One word per segment, so every word
//! keeps its own time.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;

use mycut_project::Project;
use serde::Deserialize;

use crate::captions::Word;
use crate::{Codec, ExportError, fnv, helper, plan, run_helper};

/// Biggest transcript read back.
const MAX_JSON: u64 = 50 * 1024 * 1024;

fn failed(code: &str, message: &str) -> ExportError {
    ExportError::Helper {
        code: code.into(),
        message: message.into(),
    }
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// `MYCUT_WHISPER`, or whisper-cli from Homebrew.
fn program() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("MYCUT_WHISPER") {
        return Some(PathBuf::from(p));
    }
    [
        "/opt/homebrew/bin/whisper-cli",
        "/usr/local/bin/whisper-cli",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|p| p.is_file())
}

/// `MYCUT_WHISPER_MODEL`, or `~/Desktop/AI Models/ggml-base.bin`.
fn model() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("MYCUT_WHISPER_MODEL") {
        return Some(PathBuf::from(p));
    }
    Some(home()?.join("Desktop/AI Models/ggml-base.bin"))
}

#[derive(Deserialize)]
struct Out {
    transcription: Vec<Segment>,
}

#[derive(Deserialize)]
struct Segment {
    offsets: Offsets,
    text: String,
}

#[derive(Deserialize)]
struct Offsets {
    from: f64,
    to: f64,
}

/// Words from whisper-cli's JSON. Bits without letters or digits (a lone
/// comma, a full stop) join the word before them.
pub(crate) fn parse(json: &[u8]) -> Option<Vec<Word>> {
    let out: Out = serde_json::from_slice(json).ok()?;
    let mut words: Vec<Word> = Vec::new();
    for s in out.transcription {
        let text = s.text.trim();
        if text.is_empty() || text.starts_with('[') || text.starts_with('(') {
            continue; // [BLANK_AUDIO], (music) and the like
        }
        let (start, end) = (s.offsets.from / 1000.0, s.offsets.to / 1000.0);
        if !start.is_finite() || !end.is_finite() || end < start {
            continue;
        }
        if !text.chars().any(char::is_alphanumeric) {
            if let Some(last) = words.last_mut() {
                last.text.push_str(text);
            }
            continue;
        }
        words.push(Word {
            text: text.to_owned(),
            start,
            end,
        });
    }
    Some(words)
}

/// Every spoken word on the timeline, heard by Whisper.
pub fn transcribe_whisper(
    project: &Project,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64),
) -> Result<Vec<Word>, ExportError> {
    let program = program().ok_or_else(|| {
        failed("no_whisper", "whisper-cli isn't installed. Install it with Homebrew (brew install whisper-cpp) or set MYCUT_WHISPER.")
    })?;
    let model = model().filter(|m| m.is_file()).ok_or_else(|| {
        failed("no_whisper_model", "No Whisper model at ~/Desktop/AI Models/ggml-base.bin. Put one there or set MYCUT_WHISPER_MODEL.")
    })?;
    let plan = plan(project, Codec::H264)?;
    let tag = format!(
        "{}-{}",
        std::process::id(),
        fnv(project.media.len().to_string().as_bytes())
    );
    let tmp = std::env::temp_dir();
    let plan_path = tmp.join(format!("mycut-whisper-{tag}.json"));
    let wav = tmp.join(format!("mycut-whisper-{tag}.wav"));
    let base = tmp.join(format!("mycut-whisper-{tag}-out"));
    let json = base.with_extension("json");
    fs::write(
        &plan_path,
        serde_json::to_vec(&plan).map_err(std::io::Error::other)?,
    )?;
    let result = (|| {
        let args = [
            OsStr::new("speechwav"),
            plan_path.as_os_str(),
            wav.as_os_str(),
        ];
        run_helper(&helper()?, &args, &wav, cancel, &mut |p| progress(p * 0.3))?;
        let status = Command::new(&program)
            .arg("-m")
            .arg(&model)
            .arg("-f")
            .arg(&wav)
            .args(["-ml", "1", "-sow", "-oj", "-np", "-l", "auto", "-of"])
            .arg(&base)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        progress(0.95);
        if !status.success() || fs::metadata(&json).map_or(true, |m| m.len() > MAX_JSON) {
            return Err(failed(
                "whisper_failed",
                "Whisper couldn't listen to the timeline.",
            ));
        }
        let words = parse(&fs::read(&json)?)
            .ok_or_else(|| failed("whisper_failed", "Whisper's answer was unreadable."))?;
        // Whisper's own word times drift; line them up with the sound.
        Ok(match crate::align::read_wav(&fs::read(&wav)?) {
            Some((samples, rate)) => {
                crate::align::align(&words, &crate::align::speech_runs(&samples, rate))
            }
            None => words,
        })
    })();
    for p in [&plan_path, &wav, &json] {
        let _ = fs::remove_file(p);
    }
    result
}

/// Whether Whisper is set up on this Mac.
pub fn whisper_ready() -> bool {
    program().is_some() && model().is_some_and(|m| Path::new(&m).is_file())
}
