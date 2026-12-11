//! Looks, fades, text and settings.

use super::*;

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
