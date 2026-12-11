use mycut_project::{Id, Project, Settings};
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

#[test]
fn tool_ids_are_unique_and_described() {
    let mut seen = std::collections::HashSet::new();
    for tool in all() {
        assert!(seen.insert(tool.id), "duplicate {}", tool.id);
        assert!(!tool.words.is_empty(), "{} has no words", tool.id);
        assert!(tool.id.contains('.'), "{} needs a group", tool.id);
    }
}

#[test]
fn search_finds_tools_by_the_words_people_use() {
    assert_eq!(search("cut").first().map(|t| t.id), Some("clip.split"));
    assert_eq!(
        search("mute the music").first().map(|t| t.id),
        Some("track.set")
    );
    assert_eq!(
        search("undo claude").first().map(|t| t.id),
        Some("edit.undo_agent")
    );
    assert!(search("zzzz").is_empty());
}

#[test]
fn a_whole_edit_through_tools() {
    let mut e = editor();
    let video = first_id(&go(
        &mut e,
        "media.import",
        json!({"path": "a.mp4", "kind": "video", "length": "1:00"}),
    ));
    let clip = first_id(&go(
        &mut e,
        "clip.add",
        json!({"media": video, "at": 0, "length": "20s"}),
    ));
    go(&mut e, "clip.split", json!({"clip": clip, "at": "10s"}));
    go(&mut e, "text.add", json!({"text": "Hello", "at": 2}));
    let main = &e.project().timeline.main;
    assert_eq!(main.clips.len(), 2);
    assert_eq!(e.project().timeline.overlays.len(), 1);

    go(&mut e, "clip.set", json!({"clip": clip, "scale": 1.5}));
    let scaled = e
        .project()
        .timeline
        .find_clip(Id(clip.as_u64().unwrap_or(0)))
        .map(|c| c.1.transform.scale);
    assert_eq!(scaled, Some(1.5));
}

#[test]
fn bad_arguments_are_refused_with_a_reason() {
    let mut e = editor();
    let err =
        |e: &mut Editor, id: &str, a: Value| run(e, id, &a, Author::Cli).err().map(|x| x.code());
    assert_eq!(err(&mut e, "nope", json!({})), Some("unknown_tool"));
    assert_eq!(
        err(&mut e, "clip.split", json!({"at": 1})),
        Some("missing_arg")
    );
    assert_eq!(
        err(&mut e, "clip.split", json!({"clip": "x", "at": 1})),
        Some("bad_arg")
    );
    assert_eq!(
        err(&mut e, "clip.split", json!({"clip": 1, "at": "soon"})),
        Some("bad_arg")
    );
    assert_eq!(err(&mut e, "clip.split", json!([1])), Some("bad_arg"));
    assert_eq!(
        err(&mut e, "clip.split", json!({"clip": 99, "at": 1})),
        Some("not_found")
    );
    assert_eq!(
        err(&mut e, "media.import", json!({"path": "a", "kind": "gif"})),
        Some("bad_arg")
    );
}

#[test]
fn undo_everything_an_ai_did() {
    let mut e = editor();
    let video = first_id(&go(
        &mut e,
        "media.import",
        json!({"path": "a.mp4", "kind": "video", "length": 60}),
    ));
    let agent = Author::Agent("Claude Code".into());
    for at in [0, 10, 20] {
        let r = run(
            &mut e,
            "clip.add",
            &json!({"media": video, "at": at, "length": 10}),
            agent.clone(),
        );
        assert!(r.is_ok());
    }
    assert_eq!(e.project().timeline.main.clips.len(), 3);
    let undone = go(&mut e, "edit.undo_agent", json!({"name": "Claude Code"}));
    assert_eq!(undone["undone"], 3);
    assert!(e.project().timeline.main.clips.is_empty());
    assert_eq!(e.project().media.len(), 1);
}

#[test]
fn refused_text_leaves_no_empty_track_behind() {
    let mut e = editor();
    let r = run(
        &mut e,
        "text.add",
        &json!({"text": "", "at": 0}),
        Author::Cli,
    );
    assert_eq!(r.err().map(|x| x.code()), Some("bad_arg"));
    let r = run(
        &mut e,
        "text.add",
        &json!({"text": "Hi", "at": "soon"}),
        Author::Cli,
    );
    assert_eq!(r.err().map(|x| x.code()), Some("bad_arg"));
    assert!(e.project().timeline.overlays.is_empty());
}

#[test]
fn looks_fades_text_and_settings_change_and_undo() {
    let mut e = editor();
    let video = first_id(&go(
        &mut e,
        "media.import",
        json!({"path": "a.mp4", "kind": "video", "length": "1:00"}),
    ));
    let a = first_id(&go(
        &mut e,
        "clip.add",
        json!({"media": video, "at": 0, "length": "10s"}),
    ));
    let b = first_id(&go(
        &mut e,
        "clip.add",
        json!({"media": video, "at": 10, "from": 10, "length": "10s"}),
    ));

    go(
        &mut e,
        "clip.look",
        json!({"clip": a, "filter": "mono", "contrast": 1.4}),
    );
    go(&mut e, "clip.look", json!({"clip": a, "vignette": 0.5}));
    let look = e.project().timeline.main.clips[0].look;
    assert_eq!(look.filter, Filter::Mono);
    assert!(
        (look.contrast - 1.4).abs() < 1e-6,
        "earlier changes are kept"
    );
    assert!((look.vignette - 0.5).abs() < 1e-6);

    go(&mut e, "transition.dip", json!({"clip": b, "length": 2}));
    let main = &e.project().timeline.main.clips;
    assert_eq!(main[0].fade_out, MediaTime::from_secs(1));
    assert_eq!(main[1].fade_in, MediaTime::from_secs(1));

    let text = first_id(&go(&mut e, "text.add", json!({"text": "Hi", "at": 1})));
    go(
        &mut e,
        "text.set",
        json!({"clip": text, "text": "Hello there", "color": "#ff0000", "size": 90}),
    );
    let Some((_, clip)) = e
        .project()
        .timeline
        .find_clip(Id(text.as_u64().unwrap_or(0)))
    else {
        unreachable!("the text clip is gone")
    };
    let ClipContent::Text(style) = &clip.content else {
        unreachable!()
    };
    assert_eq!(style.text, "Hello there");
    assert_eq!(style.color, Rgba([255, 0, 0, 255]));

    go(
        &mut e,
        "project.set",
        json!({"width": 1080, "height": 1920, "fps": 29.97}),
    );
    assert_eq!(e.project().settings.width, 1080);

    go(&mut e, "edit.undo", json!({}));
    assert_eq!(
        e.project().settings.width,
        1920,
        "settings undo like any edit"
    );
}

#[test]
fn bad_looks_fades_and_text_are_refused() {
    let mut e = editor();
    let video = first_id(&go(
        &mut e,
        "media.import",
        json!({"path": "a.mp4", "kind": "video", "length": "1:00"}),
    ));
    let a = first_id(&go(
        &mut e,
        "clip.add",
        json!({"media": video, "at": 0, "length": "4s"}),
    ));
    let text = first_id(&go(&mut e, "text.add", json!({"text": "Hi", "at": 1})));
    let refused = |e: &mut Editor, id: &str, args: Value| {
        run(e, id, &args, Author::Cli)
            .map(|_| ())
            .map_err(|err| err.code())
    };
    assert_eq!(
        refused(&mut e, "clip.look", json!({"clip": a, "brightness": 3})),
        Err("bad_value")
    );
    assert_eq!(
        refused(&mut e, "clip.look", json!({"clip": a, "filter": "sparkle"})),
        Err("bad_arg")
    );
    assert_eq!(
        refused(&mut e, "clip.fade", json!({"clip": a, "in": 3, "out": 3})),
        Err("bad_value")
    );
    assert_eq!(
        refused(&mut e, "text.set", json!({"clip": text, "text": "   "})),
        Err("bad_value")
    );
    assert_eq!(
        refused(&mut e, "text.set", json!({"clip": a, "text": "x"})),
        Err("bad_value")
    );
    assert_eq!(
        refused(&mut e, "project.set", json!({"width": 1081})),
        Err("bad_value")
    );
    assert_eq!(
        refused(&mut e, "project.set", json!({"fps": 12})),
        Err("bad_arg")
    );
    assert_eq!(
        refused(&mut e, "transition.dip", json!({"clip": a})),
        Err("bad_arg")
    );
}

#[test]
fn fades_stay_inside_clips_after_split_and_trim() {
    let mut e = editor();
    let video = first_id(&go(
        &mut e,
        "media.import",
        json!({"path": "a.mp4", "kind": "video", "length": "1:00"}),
    ));
    let a = first_id(&go(
        &mut e,
        "clip.add",
        json!({"media": video, "at": 0, "length": "10s"}),
    ));
    go(&mut e, "clip.fade", json!({"clip": a, "in": 2, "out": 3}));
    go(&mut e, "clip.split", json!({"clip": a, "at": 5}));
    let main = &e.project().timeline.main.clips;
    assert_eq!(
        (main[0].fade_in, main[0].fade_out),
        (MediaTime::from_secs(2), MediaTime::ZERO)
    );
    assert_eq!(
        (main[1].fade_in, main[1].fade_out),
        (MediaTime::ZERO, MediaTime::from_secs(3))
    );
    let right = main[1].id.0;
    go(&mut e, "clip.trim", json!({"clip": right, "end": 7}));
    let main = &e.project().timeline.main.clips;
    assert_eq!(
        main[1].fade_out,
        MediaTime::from_secs(2),
        "trimmed to fit the shorter clip"
    );
}

#[test]
fn captions_arrive_on_their_own_track_and_undo_in_one_step() {
    let mut e = editor();
    let lines = json!([
        {"text": "Hello there.", "at": 0.5, "length": 1.5},
        {"text": "This is MyCut.", "at": 2.0, "length": 2.0},
    ]);
    go(&mut e, "captions.add", json!({"lines": lines}));
    let track = &e.project().timeline.overlays[0];
    assert_eq!(track.clips.len(), 2);
    assert!(
        (track.clips[0].transform.y + 0.8).abs() < 1e-6,
        "captions sit near the bottom"
    );
    go(&mut e, "edit.undo", json!({}));
    assert!(
        e.project().timeline.overlays.is_empty(),
        "one undo takes them all away"
    );

    let refused = |e: &mut Editor, args: Value| {
        run(e, "captions.add", &args, Author::Cli)
            .map(|_| ())
            .map_err(|err| err.code())
    };
    assert_eq!(refused(&mut e, json!({"lines": []})), Err("bad_value"));
    assert_eq!(
        refused(&mut e, json!({"lines": [{"text": "x"}]})),
        Err("bad_arg")
    );
    assert_eq!(
        refused(
            &mut e,
            json!({"lines": [{"text": "a", "at": 0, "length": 2}, {"text": "b", "at": 1, "length": 2}]})
        ),
        Err("overlap"),
        "overlapping lines are refused, and nothing is left behind"
    );
    assert!(e.project().timeline.overlays.is_empty());
}

#[test]
fn caption_style_changes_every_line_in_one_step() {
    use mycut_project::ClipContent;
    let mut e = editor();
    let lines = json!([
        {"text": "One", "at": 0.0, "length": 1.0},
        {"text": "Two", "at": 1.0, "length": 1.0},
    ]);
    go(&mut e, "captions.add", json!({"lines": lines}));
    let style = |e: &Editor| -> Vec<(f32, bool, String, f32)> {
        e.project().timeline.overlays[0]
            .clips
            .iter()
            .filter_map(|c| match &c.content {
                ClipContent::Text(s) => {
                    Some((s.outline, s.caps, String::from(s.background), c.transform.y))
                }
                ClipContent::Media { .. } => None,
            })
            .collect()
    };
    let before = style(&e);
    go(
        &mut e,
        "captions.style",
        json!({"outline": 0.2, "caps": true, "background": "#000000aa", "y": 0.5}),
    );
    for (outline, caps, background, y) in style(&e) {
        assert!(
            (outline - 0.2).abs() < 1e-6
                && caps
                && background == "#000000aa"
                && (y - 0.5).abs() < 1e-6
        );
    }
    go(&mut e, "edit.undo", json!({}));
    assert_eq!(style(&e), before, "one undo puts every line back");

    let refused = |e: &mut Editor, args: Value| {
        run(e, "captions.style", &args, Author::Cli)
            .map(|_| ())
            .map_err(|err| err.code())
    };
    assert_eq!(refused(&mut e, json!({"outline": 0.9})), Err("bad_value"));
    assert_eq!(
        refused(&mut e, json!({"background": "black"})),
        Err("bad_arg")
    );
    assert_eq!(refused(&mut e, json!({"y": 3})), Err("bad_value"));
}

#[test]
fn time_remove_reads_ranges_as_text_or_lists() {
    for ranges in [json!("4s-6s, 1s-2s"), json!([[1, 2], ["4s", "6s"]])] {
        let mut e = editor_with_video();
        let out = run(
            &mut e,
            "time.remove",
            &json!({ "ranges": ranges }),
            Author::User,
        );
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(e.project().timeline.main.clips.len(), 3);
    }
    let mut e = editor_with_video();
    for bad in [json!("soon"), json!([[1]]), json!([]), json!(5)] {
        assert!(
            run(
                &mut e,
                "time.remove",
                &json!({ "ranges": bad }),
                Author::User
            )
            .is_err()
        );
    }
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
