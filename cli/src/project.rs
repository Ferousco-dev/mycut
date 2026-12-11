//! Making project files and running tools on them.

use std::path::Path;

use mycut_project::{Author, Editor, Project, Settings, file};
use mycut_time::FrameRate;
use serde_json::{Map, Value, json};

use crate::Failure;

pub(crate) fn new_project(path: &Path, size: &str, fps: &str) -> Result<Value, Failure> {
    if path.exists() {
        return Err(Failure::Usage(format!(
            "{} already exists. Pick another name.",
            path.display()
        )));
    }
    let (w, h) = size
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .ok_or_else(|| Failure::Usage("Size should look like 1920x1080.".into()))?;
    let frame_rate = match fps {
        "24" => FrameRate::FPS_24,
        "25" => FrameRate::FPS_25,
        "30" => FrameRate::FPS_30,
        "60" => FrameRate::FPS_60,
        "29.97" => FrameRate::NTSC_30,
        _ => {
            return Err(Failure::Usage(
                "Frame rate should be 24, 25, 30, 60 or 29.97.".into(),
            ));
        }
    };
    let project = Project::new(Settings {
        width: w,
        height: h,
        frame_rate,
        ..Settings::default()
    });
    file::validate(&project)
        .map_err(|why| Failure::Usage(format!("That project won't work: {why}.")))?;
    file::save(&project, path).map_err(Failure::File)?;
    Ok(json!({ "created": path.display().to_string() }))
}

pub(crate) fn run_tool(
    path: &Path,
    tool: &str,
    args: &Value,
    author: Author,
) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let mut editor = Editor::with_history(project, file::open_history(path));
    let before = editor.project().clone();
    let out = mycut_tools::run(&mut editor, tool, args, author).map_err(Failure::Tool)?;
    if *editor.project() != before || tool.starts_with("edit.") {
        let (project, history) = editor.into_parts();
        file::save(&project, path).map_err(Failure::File)?;
        file::save_history(&history, path).map_err(Failure::File)?;
    }
    Ok(out)
}

pub(crate) fn parse_pairs(pairs: &[String]) -> Result<Value, Failure> {
    let mut map = Map::new();
    for pair in pairs {
        let (name, raw) = pair
            .split_once('=')
            .ok_or_else(|| Failure::Usage(format!("`{pair}` should look like name=value.")))?;
        let value = serde_json::from_str::<Value>(raw)
            .ok()
            .filter(|v| !v.is_string())
            .unwrap_or_else(|| Value::String(raw.to_owned()));
        map.insert(name.to_owned(), value);
    }
    Ok(Value::Object(map))
}
