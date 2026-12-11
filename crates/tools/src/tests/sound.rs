//! Removing time, detached sound, markers and ducking.

use super::*;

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

#[test]
fn sound_and_marker_tools() {
    let mut e = editor_with_video();
    let clip = e.project().timeline.main.clips[0].id.0;
    go(&mut e, "clip.split", json!({"clip": clip, "at": "1s"}));
    let second = e.project().timeline.main.clips[1].id.0;
    go(
        &mut e,
        "cut.split",
        json!({"clip": second, "kind": "j", "length": "0.5s"}),
    );
    assert_eq!(
        e.project()
            .timeline
            .audio
            .iter()
            .map(|t| t.clips.len())
            .sum::<usize>(),
        2
    );
    let made = go(
        &mut e,
        "marker.add",
        json!({"at": "0.5s", "note": "start the music"}),
    );
    let marker = made["created"][0].clone();
    go(
        &mut e,
        "marker.set",
        json!({"marker": marker, "note": "drop"}),
    );
    assert_eq!(e.project().timeline.markers[0].note, "drop");
    go(&mut e, "marker.remove", json!({"marker": marker}));
    assert!(e.project().timeline.markers.is_empty());
    assert!(
        run(
            &mut e,
            "cut.split",
            &json!({"clip": second, "kind": "x"}),
            Author::Cli
        )
        .is_err()
    );
}

#[test]
fn ducking_dips_music_while_someone_talks() {
    let mut e = editor_with_video();
    let music = first_id(&go(
        &mut e,
        "media.import",
        json!({"path": "m.mp3", "kind": "audio", "length": "1:00"}),
    ));
    go(&mut e, "track.add", json!({"kind": "audio"}));
    let made = go(
        &mut e,
        "clip.add",
        json!({"media": music, "at": 0, "length": "20s"}),
    );
    let clip = first_id(&made);
    go(
        &mut e,
        "audio.duck",
        json!({"clips": [clip], "ranges": "2s-4s, 4.5s-6s, 10s-12s"}),
    );
    let c = &e.project().timeline.audio[0].clips[0];
    assert_eq!(
        c.keys.volume.len(),
        8,
        "the first two talks join into one dip"
    );
    let at = |s: f64| {
        c.keys.value(
            Prop::Volume,
            c.source_at(MediaTime::from_secs_f64(s).unwrap_or_default()),
        )
    };
    let near = |v: Option<f32>, want: f32| v.is_some_and(|v| (v - want).abs() < 0.01);
    assert!(near(at(1.0), 1.0));
    assert!(
        near(at(4.2), 0.251),
        "-12 dB in the gap between joined talks"
    );
    assert!(near(at(8.0), 1.0));
    assert!(near(at(11.0), 0.251));
    // Running it again replaces the dips instead of adding to them.
    go(
        &mut e,
        "audio.duck",
        json!({"clips": [clip], "ranges": "2s-4s", "amount": -6}),
    );
    assert_eq!(e.project().timeline.audio[0].clips[0].keys.volume.len(), 4);
    assert!(
        run(
            &mut e,
            "audio.duck",
            &json!({"clips": [clip], "ranges": "1s-2s", "amount": -80}),
            Author::Cli
        )
        .is_err()
    );
}
