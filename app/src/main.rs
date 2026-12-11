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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use mycut_library::{Found, Shelf};
use mycut_project::{Author, Editor, FilmLook, MediaAsset, Project, Settings, file};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, State, WindowEvent};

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
/// Starts an export to ~/Movies/MyCut. Progress, the result or the failure
/// arrive as `export-progress`, `export-done` and `export-failed` events.
#[tauri::command]
fn export(
    app: AppHandle,
    codec: String,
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
        let result = mycut_media::export(&project, &out, codec, &cancel, |p| {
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

/// Captions the timeline's speech on this Mac, then adds them as one
/// edit. Progress and the result arrive as `captions-progress`,
/// `captions-done` (how many lines) and `captions-failed` events.
#[tauri::command]
fn captions(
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

/// Searches music, sound effects or stickers online.
#[tauri::command]
async fn library_search(
    app: AppHandle,
    shelf: Shelf,
    query: String,
    page: usize,
) -> Result<Vec<Found>, Failure> {
    if query.chars().count() > 200 {
        return Err(Failure {
            code: "bad_query",
            message: "That search is too long.".into(),
        });
    }
    let found =
        tauri::async_runtime::spawn_blocking(move || mycut_library::search(shelf, &query, page))
            .await
            .map_err(|_| busy())??;
    let state = app.state::<Mutex<Offered>>();
    let mut offered = state.lock().map_err(|_| busy())?;
    if offered.0.len() > MAX_OFFERED {
        offered.0.clear();
    }
    for f in &found {
        offered
            .0
            .insert(format!("{:?}:{}", f.shelf, f.id), f.clone());
    }
    Ok(found)
}

/// Downloads a search result shown earlier and imports it with its credit.
/// Returns the new state and the media id.
#[tauri::command]
async fn library_add(app: AppHandle, shelf: Shelf, id: String) -> Result<Value, Failure> {
    let found = app
        .state::<Mutex<Offered>>()
        .lock()
        .map_err(|_| busy())?
        .0
        .get(&format!("{shelf:?}:{id}"))
        .cloned()
        .ok_or(Failure {
            code: "not_offered",
            message: "Search again, then add it.".into(),
        })?;
    let home = std::env::var_os("HOME").map(PathBuf::from).ok_or(Failure {
        code: "no_home",
        message: "MyCut can't find your home folder.".into(),
    })?;
    let item = found.clone();
    let saved = tauri::async_runtime::spawn_blocking(move || {
        let cancel = AtomicBool::new(false);
        mycut_library::download(&item, &home.join("Movies/MyCut/Library"), &cancel)
    })
    .await
    .map_err(|_| busy())??;
    let credit = found.credit();
    let mut args = json!({
        "path": saved.display().to_string(),
        "kind": if found.ext == "png" { "image" } else { "audio" },
        "credit_line": credit.line, "credit_license": credit.license,
        "credit_title": credit.title, "credit_creator": credit.creator, "credit_url": credit.url,
    });
    if let Some(secs) = found.seconds {
        args["length"] = json!(format!("{secs}s"));
    }
    let state = app.state::<Mutex<Session>>();
    let mut s = state.lock().map_err(|_| busy())?;
    let result = mycut_tools::run(&mut s.editor, "media.import", &args, Author::User)?;
    allow_media(&app, &s.editor.project().media);
    save(&mut s)?;
    Ok(json!({ "result": result, "state": snapshot(&s) }))
}

/// Finds pauses in the main track's sound and cuts them from every track,
/// as one step that one undo restores.
#[tauri::command]
async fn cut_pauses(app: AppHandle) -> Result<Value, Failure> {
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

/// Makes a film look ready (downloads about 1 MB the first time) and
/// returns its colour curves for the live preview.
#[tauri::command]
async fn film_look(name: String) -> Result<[Vec<f32>; 3], Failure> {
    let look = FilmLook::from_name(&name).ok_or(Failure {
        code: "bad_look",
        message: "There's no film look by that name.".into(),
    })?;
    Ok(
        tauri::async_runtime::spawn_blocking(move || mycut_library::film_curves(look))
            .await
            .map_err(|_| busy())??,
    )
}

#[tauri::command]
fn cancel_export(exports: State<'_, Mutex<Exports>>) -> Result<(), Failure> {
    if let Some(flag) = &exports.lock().map_err(|_| busy())?.running {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// Shows an exported file in Finder. Only files this app exported.
#[tauri::command]
fn reveal(path: String, exports: State<'_, Mutex<Exports>>) -> Result<(), Failure> {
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
