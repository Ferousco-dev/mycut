//! The `MyCut` Mac app: a Tauri window around the React screens.
//!
//! The screens never change the project themselves. They ask for a tool by
//! id, and this side runs it through the registry (ARC-1, DEV-7), saves,
//! and sends back the new state. Edits from the `mycut` command land in the
//! same file, and the window picks them up.

// Tauri commands must take their inputs (State, AppHandle, String) by value.
#![allow(clippy::needless_pass_by_value)]

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use mycut_library::Found;
use mycut_project::{Author, Editor, MediaAsset, Project, Settings, file};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, State, WindowEvent};

mod export;
mod library;
mod preview;
mod sound;

use export::{cancel_export, export, reveal};
use library::{film_look, library_add, library_search};
use preview::preview_file;
use sound::{captions, cut_pauses, duck_music, peaks, reverse_clip};

struct Session {
    editor: Editor,
    path: PathBuf,
    /// When we last wrote or read the file, to spot outside edits.
    seen: Option<SystemTime>,
    /// Files the person dropped on the window. The screens may import only
    /// these, so a script in the web view can't reach other files.
    dropped: HashSet<PathBuf>,
}

/// The export running now, if any, and the files exports have made.
#[derive(Default)]
struct Exports {
    running: Option<Arc<AtomicBool>>,
    made: HashSet<PathBuf>,
}

/// Search results the screens were shown. Only these can be downloaded,
/// so a script in the web view can't make `MyCut` fetch other addresses.
#[derive(Default)]
struct Offered(HashMap<String, Found>);

/// Most search results remembered at once.
const MAX_OFFERED: usize = 2000;

impl From<mycut_library::LibraryError> for Failure {
    fn from(e: mycut_library::LibraryError) -> Self {
        Self {
            code: "library",
            message: e.to_string(),
        }
    }
}

const VIDEO: &[&str] = &["mp4", "mov", "m4v", "webm"];
const AUDIO: &[&str] = &["mp3", "wav", "m4a", "aac", "flac", "aiff"];
const IMAGE: &[&str] = &["png", "jpg", "jpeg", "heic", "gif", "webp"];

fn media_kind(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let is = |list: &[&str]| list.contains(&ext.as_str());
    if is(VIDEO) {
        Some("video")
    } else if is(AUDIO) {
        Some("audio")
    } else if is(IMAGE) {
        Some("image")
    } else {
        None
    }
}

/// Errors the screens see: a code and a plain sentence, never internals.
#[derive(Debug, Serialize)]
struct Failure {
    code: &'static str,
    message: String,
}

impl From<mycut_tools::ToolError> for Failure {
    fn from(e: mycut_tools::ToolError) -> Self {
        Self {
            code: e.code(),
            message: e.to_string(),
        }
    }
}

impl From<mycut_project::FileError> for Failure {
    fn from(e: mycut_project::FileError) -> Self {
        Self {
            code: e.code(),
            message: e.to_string(),
        }
    }
}

fn busy() -> Failure {
    Failure {
        code: "busy",
        message: "MyCut is busy. Try again.".into(),
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn snapshot(s: &Session) -> Value {
    let history: Vec<_> = s.editor.history().take(30).collect();
    json!({
        "path": s.path.display().to_string(),
        "project": s.editor.project(),
        "history": history,
    })
}

fn save(s: &mut Session) -> Result<(), Failure> {
    let (project, history) = std::mem::replace(
        &mut s.editor,
        Editor::new(Project::new(Settings::default())),
    )
    .into_parts();
    let result = file::save(&project, &s.path).and_then(|()| file::save_history(&history, &s.path));
    s.editor = Editor::with_history(project, history);
    result?;
    s.seen = modified(&s.path);
    Ok(())
}

/// Lets the viewer read imported media files, and nothing else.
fn allow_media(app: &AppHandle, media: &[MediaAsset]) {
    let scope = app.asset_protocol_scope();
    for m in media {
        let _ = scope.allow_file(&m.path);
    }
}

#[tauri::command]
fn state(session: State<'_, Mutex<Session>>) -> Result<Value, Failure> {
    let s = session.lock().map_err(|_| busy())?;
    Ok(snapshot(&s))
}

/// Returns the new state if the file was changed outside the app (for
/// example by `mycut run` from Claude Code), otherwise null.
#[tauri::command]
fn refresh(app: AppHandle, session: State<'_, Mutex<Session>>) -> Result<Value, Failure> {
    let mut s = session.lock().map_err(|_| busy())?;
    let now = modified(&s.path);
    if now.is_none() || now == s.seen {
        return Ok(Value::Null);
    }
    let project = file::open(&s.path)?;
    allow_media(&app, &project.media);
    s.editor = Editor::with_history(project, file::open_history(&s.path));
    s.seen = now;
    Ok(snapshot(&s))
}

#[tauri::command]
fn run_tool(
    app: AppHandle,
    session: State<'_, Mutex<Session>>,
    tool: String,
    args: Value,
) -> Result<Value, Failure> {
    let mut s = session.lock().map_err(|_| busy())?;
    if tool == "media.import" {
        let path = args.get("path").and_then(Value::as_str).map(PathBuf::from);
        if !path.is_some_and(|p| s.dropped.contains(&p)) {
            return Err(Failure {
                code: "not_dropped",
                message: "Drop the file on the window to import it.".into(),
            });
        }
    }
    let result = mycut_tools::run(&mut s.editor, &tool, &args, Author::User)?;
    allow_media(&app, &s.editor.project().media);
    save(&mut s)?;
    Ok(json!({ "result": result, "state": snapshot(&s) }))
}

#[tauri::command]
fn tools(query: String) -> Value {
    json!(mycut_tools::search(&query))
}

/// The project the app opens: ~/Movies/MyCut/Untitled.mycut, made if missing.
fn default_project() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let home = std::env::var_os("HOME").ok_or("no home folder")?;
    let dir = Path::new(&home).join("Movies").join("MyCut");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("Untitled.mycut");
    if !path.exists() {
        file::save(&Project::new(Settings::default()), &path)?;
    }
    Ok(path)
}

fn main() {
    let result = tauri::Builder::default()
        .setup(|app| {
            let path = match std::env::args_os().nth(1) {
                Some(p) => PathBuf::from(p),
                None => default_project()?,
            };
            let project = file::open(&path)?;
            allow_media(app.handle(), &project.media);
            let editor = Editor::with_history(project, file::open_history(&path));
            app.manage(Mutex::new(Exports::default()));
            app.manage(Mutex::new(Offered::default()));
            app.manage(Mutex::new(Session {
                editor,
                seen: modified(&path),
                path,
                dropped: HashSet::new(),
            }));
            Ok(())
        })
        .on_window_event(|window, event| {
            let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event else {
                return;
            };
            let app = window.app_handle();
            let session = app.state::<Mutex<Session>>();
            let Ok(mut s) = session.lock() else { return };
            let scope = app.asset_protocol_scope();
            let files: Vec<Value> = paths
                .iter()
                .filter_map(|p| {
                    let kind = media_kind(p)?;
                    let _ = scope.allow_file(p);
                    s.dropped.insert(p.clone());
                    Some(json!({ "path": p.display().to_string(), "kind": kind }))
                })
                .collect();
            drop(s);
            let _ = app.emit("media-dropped", files);
        })
        .invoke_handler(tauri::generate_handler![
            state,
            refresh,
            run_tool,
            tools,
            export,
            captions,
            library_search,
            cut_pauses,
            reverse_clip,
            duck_music,
            peaks,
            preview_file,
            library_add,
            film_look,
            cancel_export,
            reveal
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("MyCut couldn't start: {error}");
        std::process::exit(1);
    }
}
