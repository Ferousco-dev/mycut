//! Adding and styling captions.

use super::*;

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
