//! Detached sound, J and L cuts, and markers.

use super::*;

#[test]
fn detached_sound_plays_from_the_video_file() {
    let (mut editor, video, _) = setup();
    let a = add_video(&mut editor, video, 0, 10, 6);
    let made = ok(editor.run(Command::DetachAudio { clip: a }, Author::User));
    assert_eq!(made.len(), 2, "a new audio track and the sound clip");
    let main = &editor.project().timeline.main.clips[0];
    assert!(main.volume.abs() < f32::EPSILON);
    assert_eq!(sound_clips(&editor), vec![(0, 6, 10)]);
    assert!(reopen(editor.project()).is_ok());
    // Twice is refused: the picture has no sound left.
    assert!(
        editor
            .run(Command::DetachAudio { clip: a }, Author::User)
            .is_err()
    );
}

#[test]
fn j_and_l_cuts_let_sound_cross_the_cut() {
    let (mut editor, video, _) = setup();
    add_video(&mut editor, video, 0, 10, 6);
    let b = add_video(&mut editor, video, 6, 30, 6);
    ok(editor.run(
        Command::SplitCut {
            clip: b,
            early: true,
            length: secs(2),
        },
        Author::User,
    ));
    // The second clip's sound starts 2 s early, the first one's stops there.
    assert_eq!(sound_clips(&editor), vec![(0, 4, 10), (4, 12, 28)]);
    ok(editor.undo());
    ok(editor.run(
        Command::SplitCut {
            clip: b,
            early: false,
            length: secs(1),
        },
        Author::User,
    ));
    assert_eq!(sound_clips(&editor), vec![(0, 7, 10), (7, 12, 31)]);
    assert!(reopen(editor.project()).is_ok());
    let first = editor.project().timeline.main.clips[0].id;
    assert!(
        editor
            .run(
                Command::SplitCut {
                    clip: first,
                    early: true,
                    length: secs(1)
                },
                Author::User
            )
            .is_err()
    );
}

#[test]
fn markers_keep_order_and_move_with_removed_time() {
    let (mut editor, video, _) = setup();
    add_video(&mut editor, video, 0, 0, 20);
    let late = ok(editor.run(
        Command::AddMarker {
            at: secs(15),
            note: "drop".into(),
        },
        Author::User,
    ))[0];
    let early = ok(editor.run(
        Command::AddMarker {
            at: secs(3),
            note: String::new(),
        },
        Author::User,
    ))[0];
    let inside = ok(editor.run(
        Command::AddMarker {
            at: secs(6),
            note: "gone".into(),
        },
        Author::User,
    ))[0];
    let ids = |e: &Editor| {
        e.project()
            .timeline
            .markers
            .iter()
            .map(|m| m.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&editor), vec![early, inside, late]);
    ok(editor.run(
        Command::RemoveTime {
            ranges: vec![(secs(5), secs(8))],
        },
        Author::User,
    ));
    let at = |e: &Editor| {
        e.project()
            .timeline
            .markers
            .iter()
            .map(|m| m.at.ticks() / 120_000)
            .collect::<Vec<_>>()
    };
    assert_eq!(at(&editor), vec![3, 5, 12]);
    ok(editor.run(
        Command::SetMarker {
            marker: early,
            at: Some(secs(14)),
            note: Some("move".into()),
        },
        Author::User,
    ));
    assert_eq!(ids(&editor), vec![inside, late, early]);
    ok(editor.run(Command::RemoveMarker { marker: inside }, Author::User));
    assert!(reopen(editor.project()).is_ok());
    let long = "x".repeat(600);
    assert!(
        editor
            .run(
                Command::AddMarker {
                    at: secs(1),
                    note: long
                },
                Author::User
            )
            .is_err()
    );
    assert!(
        editor
            .run(Command::RemoveMarker { marker: inside }, Author::User)
            .is_err()
    );
}
