//! Exporting videos and showing them in Finder.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{Exports, Failure, Session, busy};

/// Starts an export to ~/Movies/MyCut. Progress, the result or the failure
/// arrive as `export-progress`, `export-done` and `export-failed` events.
#[tauri::command]
pub fn export(
    app: AppHandle,
    codec: String,
    even_loudness: bool,
    session: State<'_, Mutex<Session>>,
    exports: State<'_, Mutex<Exports>>,
) -> Result<Value, Failure> {
    let codec = match codec.as_str() {
        "h264" => mycut_media::Codec::H264,
        "hevc" => mycut_media::Codec::Hevc,
        _ => {
            return Err(Failure {
                code: "bad_arg",
                message: "Pick H.264 or HEVC.".into(),
            });
        }
    };
    let (project, name) = {
        let s = session.lock().map_err(|_| busy())?;
        let name = s
            .path
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or("Export")
            .to_owned();
        (s.editor.project().clone(), name)
    };
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut ex = exports.lock().map_err(|_| busy())?;
        if ex.running.is_some() {
            return Err(Failure {
                code: "busy",
                message: "An export is already running.".into(),
            });
        }
        ex.running = Some(Arc::clone(&cancel));
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let dir = home.join("Movies/MyCut");
    let _ = std::fs::create_dir_all(&dir);
    let out = mycut_media::free_path(&dir.join(format!("{name}.mp4")));
    let shown = out.display().to_string();
    std::thread::spawn(move || {
        let progress_app = app.clone();
        let loudness = even_loudness.then_some(mycut_media::SOCIAL_LOUDNESS);
        let result = mycut_media::export(&project, &out, codec, loudness, &cancel, |p| {
            let _ = progress_app.emit("export-progress", p);
        });
        let exports = app.state::<Mutex<Exports>>();
        if let Ok(mut ex) = exports.lock() {
            ex.running = None;
            if result.is_ok() {
                ex.made.insert(out.clone());
            }
        }
        let _ = match result {
            Ok(()) => app.emit("export-done", out.display().to_string()),
            Err(e) => app.emit(
                "export-failed",
                json!({ "code": e.code(), "message": e.to_string() }),
            ),
        };
    });
    Ok(json!({ "path": shown }))
}

#[tauri::command]
pub fn cancel_export(exports: State<'_, Mutex<Exports>>) -> Result<(), Failure> {
    if let Some(flag) = &exports.lock().map_err(|_| busy())?.running {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// Shows an exported file in Finder. Only files this app exported.
#[tauri::command]
pub fn reveal(path: String, exports: State<'_, Mutex<Exports>>) -> Result<(), Failure> {
    let path = PathBuf::from(path);
    if !exports.lock().map_err(|_| busy())?.made.contains(&path) {
        return Err(Failure {
            code: "not_allowed",
            message: "MyCut can only show files it exported.".into(),
        });
    }
    std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(&path)
        .spawn()
        .map(|_| ())
        .map_err(|_| Failure {
            code: "io",
            message: "Couldn't open Finder.".into(),
        })
}
