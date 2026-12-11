//! Speed, freeze frames and transitions.

use super::*;

#[test]
fn speed_and_freeze_tools() {
    let mut e = editor_with_video();
    let clip = e.project().timeline.main.clips[0].id.0;
    let before = e.project().timeline.main.clips[0].duration;
    go(&mut e, "clip.speed", json!({"clip": clip, "speed": 2}));
    assert_eq!(
        e.project().timeline.main.clips[0].duration.ticks(),
        before.ticks() / 2
    );
    go(
        &mut e,
        "clip.speed",
        json!({"clip": clip, "speed": 1, "to": 3}),
    );
    assert_eq!(e.project().timeline.main.clips.len(), 8);
    let first = e.project().timeline.main.clips[0].id.0;
    go(
        &mut e,
        "clip.freeze",
        json!({"clip": first, "at": "0.1s", "length": "1s"}),
    );
    assert!(
        e.project()
            .timeline
            .main
            .clips
            .iter()
            .any(|c| c.speed <= 0.0)
    );
    assert!(
        run(
            &mut e,
            "clip.speed",
            &json!({"clip": clip, "speed": 0}),
            Author::Cli
        )
        .is_err()
    );
}

#[test]
fn transition_tool_sets_and_clears() {
    let mut e = editor_with_video();
    let clip = e.project().timeline.main.clips[0].id.0;
    go(&mut e, "clip.split", json!({"clip": clip, "at": "1s"}));
    let second = e.project().timeline.main.clips[1].id.0;
    go(
        &mut e,
        "clip.transition",
        json!({"clip": second, "kind": "push_left", "length": "0.4s"}),
    );
    let t = e.project().timeline.main.clips[1].transition;
    assert_eq!(t.map(|t| t.kind.name()), Some("push_left"));
    go(
        &mut e,
        "clip.transition",
        json!({"clip": second, "kind": "none"}),
    );
    assert!(e.project().timeline.main.clips[1].transition.is_none());
    assert!(
        run(
            &mut e,
            "clip.transition",
            &json!({"clip": clip, "kind": "dissolve"}),
            Author::Cli
        )
        .is_err()
    );
    assert!(
        run(
            &mut e,
            "clip.transition",
            &json!({"clip": second, "kind": "spin"}),
            Author::Cli
        )
        .is_err()
    );
}
