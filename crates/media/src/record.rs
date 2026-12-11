//! Recording the Mac in pieces: `start` leaves the helper recording in the
//! background, Claude does the work, `stop` finishes the piece.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{ExportError, cache_dir, free_path, helper, sounds};

/// Longest single piece. A forgotten recording stops itself.
pub const MAX_PIECE_SECS: u32 = 30 * 60;

/// A display or window that can be recorded.
#[derive(Debug, Serialize, Deserialize)]
pub struct Target {
    pub id: u32,
    pub kind: String,
    pub app: String,
    pub title: String,
    pub width: u32,
    pub height: u32,
}

/// The recording running now, kept on disk so `stop` can find it from
/// another process.
#[derive(Debug, Serialize, Deserialize)]
pub struct Running {
    pub pid: u32,
    pub movie: PathBuf,
    pub cursor: PathBuf,
    pub log: PathBuf,
    /// The project the piece goes into once it stops.
    pub project: PathBuf,
}

/// A finished piece.
#[derive(Debug, Serialize)]
pub struct Piece {
    pub movie: PathBuf,
    pub cursor: PathBuf,
    pub seconds: f64,
    pub project: PathBuf,
}

fn failed(code: &str, message: &str) -> ExportError {
    ExportError::Helper {
        code: code.into(),
        message: message.into(),
    }
}

fn state_file() -> Result<PathBuf, ExportError> {
    let dir = cache_dir()?.join("recording");
    fs::create_dir_all(&dir)?;
    Ok(dir.join("running.json"))
}

/// What can be recorded: displays first, then app windows.
pub fn targets() -> Result<Vec<Target>, ExportError> {
    let out = std::env::temp_dir().join(format!("mycut-windows-{}.json", std::process::id()));
    let status = Command::new(helper()?)
        .arg("windows")
        .arg(&out)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    let text = String::from_utf8_lossy(&status.stdout).into_owned();
    let read = fs::read(&out);
    let _ = fs::remove_file(&out);
    if let Some(rest) = text.lines().find_map(|l| l.strip_prefix("error ")) {
        let (code, message) = rest.split_once(' ').unwrap_or((rest, ""));
        return Err(failed(code, message));
    }
    serde_json::from_slice(&read?).map_err(|_| failed("bad_list", "Couldn't read the window list."))
}

/// The helper's own words for a target, checked so nothing else reaches it.
pub fn target_arg(window: Option<u32>, display: Option<u32>) -> String {
    match (window, display) {
        (Some(w), _) => format!("window:{w}"),
        (None, Some(d)) => format!("display:{d}"),
        (None, None) => "display".into(),
    }
}

/// Whether `pid` is still our recording helper.
fn alive(pid: u32) -> bool {
    Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "comm="])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("mycut-av"))
}

/// The recording running now, if any. A stale record of one that died is cleared.
pub fn running() -> Result<Option<Running>, ExportError> {
    let file = state_file()?;
    let Ok(bytes) = fs::read(&file) else {
        return Ok(None);
    };
    match serde_json::from_slice::<Running>(&bytes) {
        Ok(r) if alive(r.pid) => Ok(Some(r)),
        _ => {
            let _ = fs::remove_file(&file);
            Ok(None)
        }
    }
}

/// Waits until the helper's log shows `want` or an error.
fn wait_for(log: &Path, want: &str, limit: Duration) -> Result<(), ExportError> {
    let begun = Instant::now();
    loop {
        let text = fs::read_to_string(log).unwrap_or_default();
        if text.lines().any(|l| l == want) {
            return Ok(());
        }
        if let Some(rest) = text.lines().find_map(|l| l.strip_prefix("error ")) {
            let (code, message) = rest.split_once(' ').unwrap_or((rest, ""));
            return Err(failed(code, message));
        }
        if begun.elapsed() > limit {
            return Err(failed("timeout", "The recorder didn't answer in time."));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Starts recording `target` (see [`target_arg`]) into a new movie in
/// `dir`, in the background. Returns once frames are being written.
pub fn start(target: &str, dir: &Path, project: &Path) -> Result<Running, ExportError> {
    if running()?.is_some() {
        return Err(failed(
            "busy",
            "A recording is already running. Stop it first.",
        ));
    }
    fs::create_dir_all(dir)?;
    let movie = free_path(&dir.join("Recording.mov"));
    let cursor = movie.with_extension("cursor.json");
    let log = state_file()?.with_file_name("log.txt");
    let log_file = fs::File::create(&log)?;
    let child = {
        use std::os::unix::process::CommandExt;
        Command::new(helper()?)
            .arg("record")
            .arg(target)
            .arg(&movie)
            .arg(&cursor)
            .arg(MAX_PIECE_SECS.to_string())
            .stdin(Stdio::null())
            .stdout(log_file)
            .stderr(Stdio::null())
            // Its own process group, so it outlives this command.
            .process_group(0)
            .spawn()?
    };
    let r = Running {
        pid: child.id(),
        movie,
        cursor,
        log,
        project: project.to_path_buf(),
    };
    if let Err(e) = wait_for(&r.log, "recording", Duration::from_secs(15)) {
        let _ = Command::new("kill")
            .args(["-TERM", &r.pid.to_string()])
            .status();
        return Err(e);
    }
    let json = serde_json::to_vec(&r).map_err(std::io::Error::other)?;
    fs::write(state_file()?, json)?;
    Ok(r)
}

/// Stops the running recording and returns the finished piece.
pub fn stop() -> Result<Piece, ExportError> {
    let Some(r) = running()? else {
        return Err(failed("not_recording", "Nothing is recording."));
    };
    Command::new("kill")
        .args(["-INT", &r.pid.to_string()])
        .status()?;
    let done = wait_for(&r.log, "done", Duration::from_mins(1));
    let _ = fs::remove_file(state_file()?);
    done?;
    let seconds = sounds::lengths(std::iter::once(r.movie.as_path()))?
        .first()
        .copied()
        .flatten()
        .ok_or_else(|| failed("record_failed", "The recording came out empty."))?;
    Ok(Piece {
        movie: r.movie,
        cursor: r.cursor,
        seconds,
        project: r.project,
    })
}
