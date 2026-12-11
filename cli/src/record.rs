//! `mycut record`: Claude records the Mac in pieces while it works. Each
//! piece lands at the end of the project's main track when it stops.

use std::path::Path;

use clap::Subcommand;
use mycut_project::{Author, file};
use serde_json::{Value, json};

use crate::Failure;
use crate::project::run_tool;

#[derive(Subcommand, Debug)]
pub(crate) enum Rec {
    /// List the displays and windows that can be recorded.
    Windows,
    /// Start recording in the background. Records the main display unless
    /// a window or display id from `mycut record windows` is given.
    Start {
        file: std::path::PathBuf,
        #[arg(long, conflicts_with = "display")]
        window: Option<u32>,
        #[arg(long)]
        display: Option<u32>,
    },
    /// Stop recording and put the piece at the end of the main track.
    Stop {
        /// Run as an AI tool, so its changes can be undone together.
        #[arg(long = "as", value_name = "NAME")]
        agent: Option<String>,
    },
    /// Whether a recording is running.
    Status,
}

pub(crate) fn record(cmd: Rec) -> Result<Value, Failure> {
    match cmd {
        Rec::Windows => {
            let list = mycut_media::record_targets().map_err(Failure::Export)?;
            Ok(json!({ "targets": list }))
        }
        Rec::Start {
            file: path,
            window,
            display,
        } => {
            // The project must open, so the piece has somewhere to go.
            file::open(&path).map_err(Failure::File)?;
            // Absolute paths, so the app finds the piece from anywhere.
            let path = std::fs::canonicalize(&path).map_err(|e| Failure::Export(e.into()))?;
            let dir = recordings_dir(&path);
            let target = mycut_media::target_arg(window, display);
            let r = mycut_media::start_recording(&target, &dir, &path).map_err(Failure::Export)?;
            Ok(json!({
                "recording": r.movie,
                "note": format!("Recording. Do the work, then run `mycut record stop`. It stops by itself after {} minutes.", mycut_media::MAX_PIECE_SECS / 60),
            }))
        }
        Rec::Stop { agent } => {
            let piece = mycut_media::stop_recording().map_err(Failure::Export)?;
            let author = agent.map_or(Author::Cli, Author::Agent);
            add_piece(&piece, author)
        }
        Rec::Status => {
            let now = mycut_media::recording_now().map_err(Failure::Export)?;
            Ok(json!({ "recording": now.map(|r| r.movie) }))
        }
    }
}

/// The `MyCut recordings` folder next to the project.
fn recordings_dir(project: &Path) -> std::path::PathBuf {
    project
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("MyCut recordings")
}

fn add_piece(piece: &mycut_media::Piece, author: Author) -> Result<Value, Failure> {
    let project = file::open(&piece.project).map_err(Failure::File)?;
    let end = project
        .timeline
        .main
        .clips
        .last()
        .map_or(0.0, |c| c.end().as_secs_f64());
    let first = project.timeline.main.clips.is_empty();
    let length = format!("{:.3}s", piece.seconds);
    let imported = run_tool(
        &piece.project,
        "media.import",
        &json!({ "path": piece.movie, "kind": "video", "length": length }),
        author.clone(),
    )?;
    let media = imported["created"][0].clone();
    let added = run_tool(
        &piece.project,
        "clip.add",
        &json!({ "media": media, "at": format!("{end:.3}s"), "length": length }),
        author.clone(),
    )?;
    // The first piece sets the canvas shape, 1920 wide, so a Mac screen
    // fills it without side bars.
    let mut canvas = Value::Null;
    if first && let Some((w, h)) = movie_size(&piece.cursor) {
        // Even, and small enough that the cast below can't wrap.
        #[allow(clippy::cast_possible_truncation)]
        let height = ((1920.0 * h / w / 2.0).round() * 2.0).clamp(240.0, 4320.0) as i64;
        run_tool(
            &piece.project,
            "project.set",
            &json!({ "width": 1920, "height": height }),
            author,
        )?;
        canvas = json!([1920, height]);
    }
    Ok(json!({
        "canvas": canvas,
        "movie": piece.movie,
        "cursor": piece.cursor,
        "seconds": piece.seconds,
        "clip": added["created"][0],
        "at": end,
    }))
}

/// The recorded picture's size, from the cursor file the recorder wrote.
fn movie_size(cursor: &Path) -> Option<(f64, f64)> {
    let v: Value = serde_json::from_slice(&std::fs::read(cursor).ok()?).ok()?;
    let (w, h) = (v["width"].as_f64()?, v["height"].as_f64()?);
    (w > 0.0 && h > 0.0).then_some((w, h))
}
