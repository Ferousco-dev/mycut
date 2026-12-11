//! Work on the sound: captions, pauses, ducking and reversing.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use mycut_project::Author;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{Exports, Failure, Session, busy, save, snapshot};

/// Captions the timeline's speech on this Mac, then adds them as one
/// edit. Progress and the result arrive as `captions-progress`,
/// `captions-done` (how many lines) and `captions-failed` events.
#[tauri::command]
pub fn captions(
    app: AppHandle,
    session: State<'_, Mutex<Session>>,
    exports: State<'_, Mutex<Exports>>,
) -> Result<(), Failure> {
    let project = session.lock().map_err(|_| busy())?.editor.project().clone();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut ex = exports.lock().map_err(|_| busy())?;
        if ex.running.is_some() {
            return Err(Failure {
                code: "busy",
                message: "MyCut is already exporting or captioning.".into(),
            });
        }
        ex.running = Some(Arc::clone(&cancel));
    }
    std::thread::spawn(move || {
        let progress_app = app.clone();
        let words = mycut_media::transcribe(&project, &cancel, |p| {
            let _ = progress_app.emit("captions-progress", p);
        });
        if let Ok(mut ex) = app.state::<Mutex<Exports>>().lock() {
            ex.running = None;
        }
        let failed = |code: &str, message: String| {
            let _ = app.emit(
                "captions-failed",
                json!({ "code": code, "message": message }),
            );
        };
        let words = match words {
            Ok(w) => w,
            Err(e) => return failed(e.code(), e.to_string()),
        };
        let s = &project.settings;
        let lines = mycut_media::lines(&words, if s.width < s.height { 28 } else { 42 });
        if lines.is_empty() {
            return failed("no_speech", "No speech was heard on the timeline.".into());
        }
        let count = lines.len();
        let state = app.state::<Mutex<Session>>();
        let Ok(mut s) = state.lock() else {
            return failed("busy", "MyCut is busy. Try again.".into());
        };
        let args = json!({ "lines": lines });
        match mycut_tools::run(&mut s.editor, "captions.add", &args, Author::User) {
            Ok(_) => {
                if let Err(e) = save(&mut s) {
                    return failed(e.code, e.message);
                }
                let state = snapshot(&s);
                // If the Captions page was closed, the next refresh still
                // picks up the new captions.
                s.seen = None;
                drop(s);
                let _ = app.emit("captions-done", json!({ "lines": count, "state": state }));
            }
            Err(e) => failed(e.code(), e.to_string()),
        }
    });
    Ok(())
}

/// Lowers music under speech, guessing voice and music as `mycut duck` does.
#[tauri::command]
pub async fn duck_music(app: AppHandle) -> Result<Value, Failure> {
    let project = app
        .state::<Mutex<Session>>()
        .lock()
        .map_err(|_| busy())?
        .editor
        .project()
        .clone();
    let (voice, music) = mycut_media::voice_and_music(&project, None);
    if music.is_empty() {
        return Err(Failure {
            code: "no_music",
            message: "There's no music on a sound track to lower.".into(),
        });
    }
    let talk = tauri::async_runtime::spawn_blocking(move || {
        let cancel = AtomicBool::new(false);
        let quiet = mycut_media::Quiet {
            floor_db: -35.0,
            min_secs: 0.4,
            pad_secs: 0.1,
        };
        mycut_media::speech_parts(&project, &voice, quiet, &cancel, |_| {})
    })
    .await
    .map_err(|_| busy())?
    .map_err(|e| Failure {
        code: "duck_failed",
        message: e.to_string(),
    })?;
    let state = app.state::<Mutex<Session>>();
    let mut s = state.lock().map_err(|_| busy())?;
    if !talk.is_empty() {
        let ranges: Vec<[f64; 2]> = talk
            .iter()
            .map(|(a, b)| [a.as_secs_f64(), b.as_secs_f64()])
            .collect();
        let ids: Vec<u64> = music.iter().map(|id| id.0).collect();
        mycut_tools::run(
            &mut s.editor,
            "audio.duck",
            &json!({ "clips": ids, "ranges": ranges }),
            Author::User,
        )?;
        save(&mut s)?;
    }
    Ok(json!({ "talk": talk.len(), "state": snapshot(&s) }))
}

/// Renders a reversed copy of a video clip and points the clip at it.
#[tauri::command]
pub async fn reverse_clip(app: AppHandle, clip: u64) -> Result<Value, Failure> {
    let (project, dir) = {
        let state = app.state::<Mutex<Session>>();
        let s = state.lock().map_err(|_| busy())?;
        let dir = s
            .path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("MyCut renders");
        (s.editor.project().clone(), dir)
    };
    let made = tauri::async_runtime::spawn_blocking(move || {
        let cancel = AtomicBool::new(false);
        mycut_media::reverse_copy(&project, mycut_project::Id(clip), &dir, &cancel, |_| {})
    })
    .await
    .map_err(|_| busy())?
    .map_err(|e| Failure {
        code: "reverse_failed",
        message: e.to_string(),
    })?;
    let state = app.state::<Mutex<Session>>();
    let mut s = state.lock().map_err(|_| busy())?;
    let args = json!({ "clip": clip, "path": made.0.display().to_string(), "length": made.1.as_secs_f64() });
    mycut_tools::run(&mut s.editor, "clip.use_reversed", &args, Author::User)?;
    save(&mut s)?;
    Ok(json!({ "state": snapshot(&s) }))
}

/// Finds pauses in the main track's sound and cuts them from every track,
/// as one step that one undo restores.
#[tauri::command]
pub async fn cut_pauses(app: AppHandle) -> Result<Value, Failure> {
    let project = app
        .state::<Mutex<Session>>()
        .lock()
        .map_err(|_| busy())?
        .editor
        .project()
        .clone();
    let spans = tauri::async_runtime::spawn_blocking(move || {
        let cancel = AtomicBool::new(false);
        mycut_media::quiet_parts(&project, mycut_media::Quiet::default(), &cancel, |_| {})
    })
    .await
    .map_err(|_| busy())?
    .map_err(|e| Failure {
        code: "pauses_failed",
        message: e.to_string(),
    })?;
    let state = app.state::<Mutex<Session>>();
    let mut s = state.lock().map_err(|_| busy())?;
    let seconds: f64 = spans
        .iter()
        .map(|(a, b)| (*b - *a).as_secs_f64())
        .sum::<f64>()
        + 0.0;
    if !spans.is_empty() {
        let ranges: Vec<[f64; 2]> = spans
            .iter()
            .map(|(a, b)| [a.as_secs_f64(), b.as_secs_f64()])
            .collect();
        mycut_tools::run(
            &mut s.editor,
            "time.remove",
            &json!({ "ranges": ranges }),
            Author::User,
        )?;
        save(&mut s)?;
    }
    Ok(json!({ "pauses": spans.len(), "seconds": seconds, "state": snapshot(&s) }))
}

/// How loud a media file of the open project is every 10 ms, as raw bytes,
/// for drawing its sound wave. Takes a media id, never a path.
#[tauri::command]
pub async fn peaks(app: AppHandle, media: u64) -> Result<tauri::ipc::Response, Failure> {
    let path = {
        let state = app.state::<Mutex<Session>>();
        let s = state.lock().map_err(|_| busy())?;
        let asset = s
            .editor
            .project()
            .media(mycut_project::Id(media))
            .ok_or_else(|| Failure {
                code: "not_found",
                message: "That file isn't in this project.".into(),
            })?;
        PathBuf::from(&asset.path)
    };
    let bytes = tauri::async_runtime::spawn_blocking(move || mycut_media::peaks(&path))
        .await
        .map_err(|_| busy())?
        .map_err(|_| Failure {
            code: "peaks_failed",
            message: "Couldn't read this file's sound.".into(),
        })?;
    Ok(tauri::ipc::Response::new(bytes))
}
