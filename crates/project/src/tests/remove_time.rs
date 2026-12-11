//! Taking time out of the timeline.

use super::*;

fn caption(text: &str, at: i64, len: i64) -> CaptionLine {
    CaptionLine {
        text: text.into(),
        at: secs(at),
        duration: secs(len),
        words: Vec::new(),
    }
}

fn spans(track: &Track) -> Vec<(i64, i64)> {
    let s = MediaTime::from_secs(1).ticks();
    track
        .clips
        .iter()
        .map(|c| (c.start.ticks() / s, c.end().ticks() / s))
        .collect()
}

#[test]
fn removing_time_keeps_picture_and_captions_in_sync() {
    let (mut editor, video, _) = setup();
    add_video(&mut editor, video, 0, 0, 10);
    // Same cases as capcut-cli's ripple table, cutting 2 s to 4 s.
    for lines in [
        vec![
            caption("crosses start", 1, 2),
            caption("crosses end", 3, 2),
            caption("after", 5, 1),
        ],
        vec![caption("spans the cut", 1, 4), caption("later", 6, 1)],
        vec![caption("inside", 2, 2)],
    ] {
        ok(editor.run(
            Command::AddCaptions {
                lines,
                style: TextStyle::plain(""),
                y: -0.8,
            },
            Author::User,
        ));
    }
    ok(editor.run(
        Command::RemoveTime {
            ranges: vec![(secs(2), secs(4))],
        },
        Author::Agent("test".into()),
    ));
    let p = editor.project();
    // The video is split around the hole and plays from 4 s after the cut.
    assert_eq!(spans(&p.timeline.main), vec![(0, 2), (2, 8)]);
    assert_eq!(p.timeline.main.clips[1].source_start, secs(4));
    let o = &p.timeline.overlays;
    assert_eq!(spans(&o[0]), vec![(1, 2), (2, 3), (3, 4)]);
    assert_eq!(spans(&o[1]), vec![(1, 3), (4, 5)]);
    assert!(o[2].clips.is_empty());
    // One undo puts it all back.
    ok(editor.undo());
    assert_eq!(spans(&editor.project().timeline.main), vec![(0, 10)]);
    assert_eq!(editor.project().timeline.overlays[2].clips.len(), 1);
}

#[test]
fn removing_several_ranges_works_from_the_end() {
    let (mut editor, video, _) = setup();
    add_video(&mut editor, video, 0, 0, 20);
    ok(editor.run(
        Command::RemoveTime {
            ranges: vec![(secs(2), secs(4)), (secs(10), secs(15))],
        },
        Author::User,
    ));
    let main = &editor.project().timeline.main;
    assert_eq!(spans(main), vec![(0, 2), (2, 8), (8, 13)]);
    assert_eq!(main.clips[2].source_start, secs(15));
}

#[test]
fn removing_time_refuses_bad_lists_and_locked_tracks() {
    let (mut editor, video, _) = setup();
    add_video(&mut editor, video, 0, 0, 10);
    for ranges in [
        vec![],
        vec![(secs(4), secs(2))],
        vec![(secs(1), secs(5)), (secs(3), secs(6))],
    ] {
        assert!(
            editor
                .run(Command::RemoveTime { ranges }, Author::User)
                .is_err()
        );
    }
    let main = editor.project().timeline.main.id;
    ok(editor.run(
        Command::SetTrack {
            track: main,
            muted: None,
            hidden: None,
            locked: Some(true),
        },
        Author::User,
    ));
    let before = editor.project().clone();
    let result = editor.run(
        Command::RemoveTime {
            ranges: vec![(secs(1), secs(2))],
        },
        Author::User,
    );
    assert!(matches!(result, Err(EditError::TrackLocked)));
    assert_eq!(editor.project(), &before);
}

#[test]
fn word_times_stay_with_their_words() {
    let mut e = Editor::new(Project::new(Settings::default()));
    let line = CaptionLine {
        words: vec![secs(0), secs(1)],
        ..caption("Hello there", 2, 3)
    };
    let bad = CaptionLine {
        words: vec![secs(0)],
        ..caption("Too many words", 6, 2)
    };
    let created = e
        .run(
            Command::AddCaptions {
                lines: vec![line, bad],
                style: TextStyle::plain(""),
                y: -0.8,
            },
            Author::Cli,
        )
        .unwrap_or_default();
    let words = |e: &Editor, n: usize| match &e.project().timeline.overlays[0].clips[n].content {
        ClipContent::Text(t) => t.word_times().len(),
        ClipContent::Media { .. } => 99,
    };
    assert_eq!(words(&e, 0), 2);
    assert_eq!(
        words(&e, 1),
        0,
        "times that don't match the words are dropped"
    );
    // Changing a word in place keeps the times; adding a word drops them.
    let first = created[1];
    let set = |e: &mut Editor, text: &str| {
        let _ = e.run(
            Command::SetText {
                clip: first,
                text: Some(text.into()),
                change: TextChange::default(),
            },
            Author::Cli,
        );
    };
    set(&mut e, "Hello world");
    assert_eq!(words(&e, 0), 2);
    set(&mut e, "Hello there world");
    assert_eq!(words(&e, 0), 0);
}
