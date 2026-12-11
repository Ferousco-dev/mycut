//! Open-licence media from the web and film looks.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use mycut_library::{Found, Shelf};
use mycut_project::{Author, FilmLook};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::{Failure, MAX_OFFERED, Offered, Session, allow_media, busy, save, snapshot};

/// Searches music, sound effects or stickers online.
#[tauri::command]
pub async fn library_search(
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
pub async fn library_add(app: AppHandle, shelf: Shelf, id: String) -> Result<Value, Failure> {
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

/// Makes a film look ready (downloads about 1 MB the first time) and
/// returns its colour curves for the live preview.
#[tauri::command]
pub async fn film_look(name: String) -> Result<[Vec<f32>; 3], Failure> {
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
