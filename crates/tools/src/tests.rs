mod basics;
mod captions;
mod follow;
mod keys;
mod look;
mod sound;
mod timing;

use mycut_project::{ClipContent, Ease, Filter, Id, Project, Prop, Rgba, Settings};
use mycut_time::MediaTime;
use serde_json::json;

use super::*;

fn editor() -> Editor {
    Editor::new(Project::new(Settings::default()))
}

#[allow(clippy::needless_pass_by_value)] // keeps the test calls short
fn go(e: &mut Editor, id: &str, args: Value) -> Value {
    match run(e, id, &args, Author::Cli) {
        Ok(v) => v,
        Err(err) => unreachable!("{id} failed: {err}"),
    }
}

fn first_id(v: &Value) -> Value {
    v["created"][0].clone()
}

fn editor_with_video() -> Editor {
    let mut e = editor();
    let video = first_id(&go(
        &mut e,
        "media.import",
        json!({"path": "a.mp4", "kind": "video", "length": "1:00"}),
    ));
    go(
        &mut e,
        "clip.add",
        json!({"media": video, "at": 0, "length": "10s"}),
    );
    e
}
