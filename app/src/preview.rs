//! Light preview copies for the viewer. Big videos (Retina screen
//! recordings) are too heavy to play smoothly, so the viewer plays a
//! smaller copy. Export still reads the original.

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::{Failure, Session, busy};

/// The file the viewer plays for a video of the open project: a light
/// copy when the original is big, otherwise the original. Takes a media
/// id, never a path.
#[tauri::command]
pub async fn preview_file(app: AppHandle, media: u64) -> Result<String, Failure> {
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
    let copy = tauri::async_runtime::spawn_blocking(move || mycut_media::preview_copy(&path))
        .await
        .map_err(|_| busy())?
        .map_err(|_| Failure {
            code: "preview_failed",
            message: "Couldn't make a preview of this video.".into(),
        })?;
    let _ = app.asset_protocol_scope().allow_file(&copy);
    Ok(copy.display().to_string())
}
