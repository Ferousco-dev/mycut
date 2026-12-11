//! Speed, ramps, freeze frames, reversing and transitions.

use super::*;

#[test]
fn speed_changes_length_but_keeps_the_footage() {
    let (mut editor, video, _) = setup();
    let a = add_video(&mut editor, video, 0, 10, 8);
    add_video(&mut editor, video, 8, 0, 4);
    let run = |e: &mut Editor, c| e.run(c, Author::User);
    ok(run(
        &mut editor,
        Command::SetSpeed {
            clip: a,
            speed: 2.0,
            to: None,
        },
    ));
    let main = &editor.project().timeline.main;
    assert_eq!(main.clips[0].duration, secs(4), "8 s of footage at 2x");
    assert_eq!(main.clips[0].source_len(), secs(8));
    assert_eq!(starts(main), vec![0, 4], "the next clip moves up");
    // Splitting at 2x keeps both halves on the right footage.
    let right = ok(run(
        &mut editor,
        Command::SplitClip {
            clip: a,
            at: secs(1),
        },
    ))[0];
    let (_, r) = ok(editor
        .project()
        .timeline
        .find_clip(right)
        .ok_or(EditError::NotFound("clip")));
    assert_eq!(r.source_start, secs(12));
    assert_eq!(r.source_len(), secs(6));
    // Slowing back to 1x brings the length back.
    ok(run(
        &mut editor,
        Command::SetSpeed {
            clip: right,
            speed: 0.5,
            to: None,
        },
    ));
    let (_, r) = ok(editor
        .project()
        .timeline
        .find_clip(right)
        .ok_or(EditError::NotFound("clip")));
    assert_eq!(r.duration, secs(12));
    assert!(reopen(editor.project()).is_ok());
}

#[test]
fn ramps_cover_the_same_footage_in_eight_pieces() {
    let (mut editor, video, _) = setup();
    let a = add_video(&mut editor, video, 0, 0, 16);
    let made = ok(editor.run(
        Command::SetSpeed {
            clip: a,
            speed: 1.0,
            to: Some(4.0),
        },
        Author::User,
    ));
    assert_eq!(made.len(), 7);
    let main = &editor.project().timeline.main;
    assert_eq!(main.clips.len(), 8);
    let footage = main
        .clips
        .iter()
        .map(|c| c.source_len().ticks())
        .sum::<i64>();
    assert!(
        (footage - secs(16).ticks()).abs() < 10,
        "no footage lost: {footage}"
    );
    let speeds: Vec<f32> = main.clips.iter().map(|c| c.speed).collect();
    assert!(
        speeds.windows(2).all(|w| w[0] < w[1]),
        "speeds rise: {speeds:?}"
    );
    for pair in main.clips.windows(2) {
        assert_eq!(pair[0].end(), pair[1].start);
        assert_eq!(
            pair[0].source_start + pair[0].source_len(),
            pair[1].source_start
        );
    }
    // One undo puts the clip back.
    ok(editor.undo());
    assert_eq!(editor.project().timeline.main.clips.len(), 1);
}

#[test]
fn freeze_holds_a_frame_and_pushes_the_rest() {
    let (mut editor, video, _) = setup();
    let a = add_video(&mut editor, video, 0, 20, 10);
    let made = ok(editor.run(
        Command::Freeze {
            clip: a,
            at: secs(4),
            length: secs(2),
        },
        Author::User,
    ));
    let main = &editor.project().timeline.main;
    assert_eq!(made.len(), 2);
    assert_eq!(starts(main), vec![0, 4, 6]);
    assert!(main.clips[1].speed.abs() < f32::EPSILON);
    assert_eq!(main.clips[1].source_start, secs(24));
    assert_eq!(main.clips[1].source_len(), MediaTime::ZERO);
    assert_eq!(main.clips[2].source_start, secs(24));
    assert_eq!(editor.project().timeline.duration(), secs(12));
    assert!(reopen(editor.project()).is_ok());
    // A freeze frame can't change speed; bad values are refused.
    let still = main.clips[1].id;
    for bad in [
        Command::SetSpeed {
            clip: still,
            speed: 2.0,
            to: None,
        },
        Command::SetSpeed {
            clip: a,
            speed: 0.0,
            to: None,
        },
        Command::SetSpeed {
            clip: a,
            speed: f32::NAN,
            to: None,
        },
        Command::SetSpeed {
            clip: a,
            speed: 1.0,
            to: Some(50.0),
        },
        Command::Freeze {
            clip: a,
            at: secs(4),
            length: MediaTime::ZERO,
        },
        Command::Freeze {
            clip: a,
            at: secs(40),
            length: secs(1),
        },
    ] {
        assert!(editor.run(bad, Author::User).is_err());
    }
}

#[test]
fn reversing_swaps_in_the_copy_and_keeps_animation_in_place() {
    let (mut editor, video, _) = setup();
    let a = add_video(&mut editor, video, 0, 20, 10);
    ok(editor.run(
        Command::SetKey {
            clip: a,
            prop: Prop::Scale,
            at: secs(2),
            value: 1.5,
            ease: Ease::Linear,
        },
        Author::User,
    ));
    let bad = Command::Reverse {
        clip: a,
        path: "r.mov".into(),
        duration: secs(3),
    };
    assert!(
        editor.run(bad, Author::User).is_err(),
        "copy length must match"
    );
    let made = ok(editor.run(
        Command::Reverse {
            clip: a,
            path: "r.mov".into(),
            duration: secs(10),
        },
        Author::User,
    ));
    let c = &editor.project().timeline.main.clips[0];
    assert_eq!(c.source_start, MediaTime::ZERO);
    assert_eq!(
        c.content,
        ClipContent::Media {
            media: made[0],
            kind: MediaKind::Video
        }
    );
    assert_eq!(c.keys.value(Prop::Scale, c.source_at(secs(2))), Some(1.5));
    assert!(reopen(editor.project()).is_ok());
    ok(editor.undo());
    assert_eq!(
        editor.project().timeline.main.clips[0].source_start,
        secs(20)
    );
}

#[test]
fn transitions_sit_between_main_clips() {
    let (mut editor, video, _) = setup();
    let a = add_video(&mut editor, video, 0, 0, 4);
    let b = add_video(&mut editor, video, 4, 10, 6);
    let t = |s| {
        Some(Transition {
            kind: TransitionKind::Dissolve,
            length: MediaTime::from_millis(s),
        })
    };
    let run = |e: &mut Editor, c| e.run(c, Author::User);
    assert!(
        run(
            &mut editor,
            Command::SetTransition {
                clip: a,
                transition: t(500)
            }
        )
        .is_err(),
        "first clip"
    );
    assert!(
        run(
            &mut editor,
            Command::SetTransition {
                clip: b,
                transition: t(4500)
            }
        )
        .is_err(),
        "longer than a"
    );
    assert!(
        run(
            &mut editor,
            Command::SetTransition {
                clip: b,
                transition: t(0)
            }
        )
        .is_err()
    );
    ok(run(
        &mut editor,
        Command::SetTransition {
            clip: b,
            transition: t(800),
        },
    ));
    assert_eq!(editor.project().timeline.main.clips[1].transition, t(800));
    assert!(reopen(editor.project()).is_ok());
    // A split's right half starts with a plain cut.
    let right = ok(run(
        &mut editor,
        Command::SplitClip {
            clip: b,
            at: secs(6),
        },
    ))[0];
    let (_, r) = ok(editor
        .project()
        .timeline
        .find_clip(right)
        .ok_or(EditError::NotFound("clip")));
    assert_eq!(r.transition, None);
    ok(run(
        &mut editor,
        Command::SetTransition {
            clip: b,
            transition: None,
        },
    ));
    assert_eq!(editor.project().timeline.main.clips[1].transition, None);
}
