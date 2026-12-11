//! Keyframes and ready-made animations.

use super::*;

#[test]
fn keyframe_tools_and_ready_animations() {
    let mut e = editor_with_video();
    let clip = e.project().timeline.main.clips[0].id.0;
    go(
        &mut e,
        "key.set",
        json!({"clip": clip, "prop": "scale", "at": "1s", "value": 1.5, "ease": "in_out"}),
    );
    go(
        &mut e,
        "key.set",
        json!({"clip": clip, "prop": "scale", "at": "3s", "value": 1}),
    );
    assert_eq!(e.project().timeline.main.clips[0].keys.scale.len(), 2);
    go(
        &mut e,
        "key.remove",
        json!({"clip": clip, "prop": "scale", "at": "3s"}),
    );
    go(&mut e, "key.clear", json!({"clip": clip}));
    assert!(e.project().timeline.main.clips[0].keys.is_empty());

    let out = go(
        &mut e,
        "clip.animate",
        json!({"clip": clip, "in": "pop", "out": "fade", "over": "push_in"}),
    );
    assert_eq!(out["done"], "Several changes");
    let keys = &e.project().timeline.main.clips[0].keys;
    assert_eq!(keys.opacity.len(), 4);
    // Pop from 0.3, then the push runs from 1.0 to 1.15 after it.
    let scale: Vec<f32> = keys.scale.iter().map(|k| k.value).collect();
    assert_eq!(scale, vec![0.3, 1.0, 1.15]);
    assert_eq!(keys.scale[0].ease, Ease::Pop);
    assert!(run(&mut e, "clip.animate", &json!({"clip": clip}), Author::Cli).is_err());
    assert!(
        run(
            &mut e,
            "key.set",
            &json!({"clip": clip, "prop": "size", "at": 1, "value": 1}),
            Author::Cli
        )
        .is_err()
    );
}
