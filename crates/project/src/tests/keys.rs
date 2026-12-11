//! Keyframes and easing.

use super::*;

#[test]
fn easing_curves_start_and_end_where_they_should() {
    for e in Ease::ALL {
        assert!(e.apply(0.0).abs() < 1e-9, "{e:?}");
        assert!((e.apply(1.0) - 1.0).abs() < 1e-9, "{e:?}");
    }
    assert!(Ease::In.apply(0.5) < 0.5 && Ease::Out.apply(0.5) > 0.5);
    assert!((0..=100).any(|i| Ease::Pop.apply(f64::from(i) / 100.0) > 1.0));
    assert!(Ease::Hold.apply(0.99).abs() < 1e-9);
}

fn key(at: i64, value: f32, ease: Ease) -> Key {
    Key {
        at: secs(at),
        value,
        ease,
    }
}

#[test]
fn values_hold_outside_keys_and_ease_between() {
    let keys = [
        key(2, 1.0, Ease::Linear),
        key(4, 2.0, Ease::Hold),
        key(6, 0.0, Ease::Linear),
    ];
    assert_eq!(value_at(&[], secs(1)), None);
    assert_eq!(value_at(&keys, secs(0)), Some(1.0));
    assert_eq!(value_at(&keys, secs(3)), Some(1.5));
    assert_eq!(value_at(&keys, MediaTime::from_millis(5500)), Some(2.0));
    assert_eq!(value_at(&keys, secs(9)), Some(0.0));
}

#[test]
fn keyframes_follow_the_footage_through_splits_and_cuts() {
    let (mut editor, video, _) = setup();
    let clip = add_video(&mut editor, video, 0, 10, 20);
    for (at, value) in [(2, 1.0), (12, 2.0)] {
        ok(editor.run(
            Command::SetKey {
                clip,
                prop: Prop::Scale,
                at: secs(at),
                value,
                ease: Ease::InOut,
            },
            Author::User,
        ));
    }
    // Keys are kept in source time: 12 s and 22 s into the footage.
    let c = &editor.project().timeline.main.clips[0];
    assert_eq!(
        c.keys.scale.iter().map(|k| k.at).collect::<Vec<_>>(),
        vec![secs(12), secs(22)]
    );
    ok(editor.run(
        Command::RemoveTime {
            ranges: vec![(secs(0), secs(1))],
        },
        Author::User,
    ));
    let c = &editor.project().timeline.main.clips[0];
    // The frame that was at 12 s on the timeline is now at 11 s, still scale 2.
    assert_eq!(
        c.keys
            .value(Prop::Scale, c.source_start + (secs(11) - c.start)),
        Some(2.0)
    );

    let clip = editor.project().timeline.main.clips[0].id;
    ok(editor.run(
        Command::RemoveKey {
            clip,
            prop: Prop::Scale,
            at: MediaTime::from_millis(1010),
        },
        Author::User,
    ));
    assert_eq!(editor.project().timeline.main.clips[0].keys.scale.len(), 1);
    assert!(
        editor
            .run(
                Command::RemoveKey {
                    clip,
                    prop: Prop::Scale,
                    at: secs(5)
                },
                Author::User
            )
            .is_err()
    );
    ok(editor.run(Command::ClearKeys { clip, prop: None }, Author::User));
    assert!(editor.project().timeline.main.clips[0].keys.is_empty());
    ok(editor.undo());
    assert_eq!(editor.project().timeline.main.clips[0].keys.scale.len(), 1);
}

#[test]
fn keyframes_refuse_bad_values_and_times() {
    let (mut editor, video, _) = setup();
    let clip = add_video(&mut editor, video, 0, 0, 10);
    for (prop, at, value) in [
        (Prop::Opacity, 1, 2.0),
        (Prop::Scale, 1, 0.0),
        (Prop::Volume, 1, f32::NAN),
        (Prop::X, 30, 0.0),
    ] {
        let set = Command::SetKey {
            clip,
            prop,
            at: secs(at),
            value,
            ease: Ease::Linear,
        };
        assert!(editor.run(set, Author::User).is_err(), "{prop:?}");
    }
}

#[test]
fn easing_matches_the_shared_table() {
    // The screens check the same table (scripts/ease-check.mts), so the
    // preview and the export move the same way.
    let table: serde_json::Value =
        match serde_json::from_str(include_str!("../../../../testdata/ease.json")) {
            Ok(v) => v,
            Err(e) => unreachable!("bad table: {e}"),
        };
    let rows = table["rows"].as_array().map_or(&[][..], Vec::as_slice);
    assert!(rows.len() >= 36);
    for row in rows {
        let (Some(name), Some(t), Some(want)) = (row[0].as_str(), row[1].as_f64(), row[2].as_f64())
        else {
            unreachable!("bad row {row}");
        };
        let Some(e) = Ease::from_name(name) else {
            unreachable!("unknown ease {name}")
        };
        assert!((e.apply(t) - want).abs() < 1e-6, "{name} at {t}");
    }
}
