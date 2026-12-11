use mycut_time::MediaTime;

use super::*;

fn secs(s: i64) -> MediaTime {
    MediaTime::from_secs(s)
}

fn ok<T>(result: Result<T, EditError>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => unreachable!("edit failed: {error}"),
    }
}

/// An editor with one 60 s video imported and one 30 s audio file.
fn setup() -> (Editor, Id, Id) {
    let mut editor = Editor::new(Project::new(Settings::default()));
    let video = ok(editor.run(
        Command::ImportMedia {
            path: "talk.mp4".into(),
            kind: MediaKind::Video,
            duration: Some(secs(60)),
        },
        Author::User,
    ))[0];
    let audio = ok(editor.run(
        Command::ImportMedia {
            path: "music.mp3".into(),
            kind: MediaKind::Audio,
            duration: Some(secs(30)),
        },
        Author::User,
    ))[0];
    (editor, video, audio)
}

fn add_video(editor: &mut Editor, media: Id, at: i64, source: i64, len: i64) -> Id {
    let main = editor.project().timeline.main.id;
    ok(editor.run(
        Command::InsertClip {
            track: main,
            content: ClipContent::Media {
                media,
                kind: MediaKind::Video,
            },
            at: secs(at),
            duration: secs(len),
            source_start: secs(source),
        },
        Author::User,
    ))[0]
}

fn starts(track: &Track) -> Vec<i64> {
    track
        .clips
        .iter()
        .map(|c| c.start.ticks() / MediaTime::from_secs(1).ticks())
        .collect()
}

#[test]
fn main_track_stays_end_to_end() {
    let (mut editor, video, _) = setup();
    add_video(&mut editor, video, 50, 0, 10);
    add_video(&mut editor, video, 99, 10, 5);
    assert_eq!(starts(&editor.project().timeline.main), [0, 10]);
}

#[test]
fn split_makes_two_clips_that_play_the_same_source() {
    let (mut editor, video, _) = setup();
    let clip = add_video(&mut editor, video, 0, 20, 10);
    let right = ok(editor.run(Command::SplitClip { clip, at: secs(4) }, Author::User))[0];
    let main = &editor.project().timeline.main;
    assert_eq!(main.clips.len(), 2);
    assert_eq!(main.clips[0].duration, secs(4));
    assert_eq!(main.clips[1].id, right);
    assert_eq!(main.clips[1].start, secs(4));
    assert_eq!(main.clips[1].source_start, secs(24));
    assert_eq!(main.clips[1].duration, secs(6));
}

#[test]
fn split_outside_the_clip_is_refused() {
    let (mut editor, video, _) = setup();
    let clip = add_video(&mut editor, video, 0, 0, 10);
    for at in [0, 10, 30] {
        assert_eq!(
            editor.run(Command::SplitClip { clip, at: secs(at) }, Author::User),
            Err(EditError::OutOfRange)
        );
    }
}

#[test]
fn deleting_on_main_closes_the_gap() {
    let (mut editor, video, _) = setup();
    let a = add_video(&mut editor, video, 0, 0, 5);
    add_video(&mut editor, video, 5, 5, 5);
    add_video(&mut editor, video, 10, 10, 5);
    ok(editor.run(
        Command::DeleteClips {
            clips: vec![a],
            ripple: false,
        },
        Author::User,
    ));
    assert_eq!(starts(&editor.project().timeline.main), [0, 5]);
}

#[test]
fn overlays_refuse_overlaps_and_ripple_only_when_asked() {
    let (mut editor, _, _) = setup();
    let track = ok(editor.run(
        Command::AddTrack {
            kind: TrackKind::Overlay,
        },
        Author::User,
    ))[0];
    let text = |at| Command::InsertClip {
        track,
        content: ClipContent::Text(TextStyle::plain("Hi")),
        at: secs(at),
        duration: secs(2),
        source_start: MediaTime::ZERO,
    };
    let first = ok(editor.run(text(0), Author::User))[0];
    ok(editor.run(text(5), Author::User));
    assert_eq!(editor.run(text(1), Author::User), Err(EditError::Overlap));

    ok(editor.run(
        Command::DeleteClips {
            clips: vec![first],
            ripple: true,
        },
        Author::User,
    ));
    let overlay = &editor.project().timeline.overlays[0];
    assert_eq!(starts(overlay), [3]);
}

#[test]
fn clips_go_only_on_tracks_that_fit() {
    let (mut editor, _, audio) = setup();
    let main = editor.project().timeline.main.id;
    let on_main = editor.run(
        Command::InsertClip {
            track: main,
            content: ClipContent::Media {
                media: audio,
                kind: MediaKind::Audio,
            },
            at: secs(0),
            duration: secs(5),
            source_start: secs(0),
        },
        Author::User,
    );
    assert_eq!(on_main, Err(EditError::WrongTrack));
}

#[test]
fn clips_cant_play_past_the_end_of_their_source() {
    let (mut editor, video, _) = setup();
    let main = editor.project().timeline.main.id;
    let too_long = editor.run(
        Command::InsertClip {
            track: main,
            content: ClipContent::Media {
                media: video,
                kind: MediaKind::Video,
            },
            at: secs(0),
            duration: secs(20),
            source_start: secs(50),
        },
        Author::User,
    );
    assert_eq!(too_long, Err(EditError::OutOfRange));
}

#[test]
fn trimming_main_keeps_order_and_moves_the_source() {
    let (mut editor, video, _) = setup();
    let a = add_video(&mut editor, video, 0, 10, 10);
    add_video(&mut editor, video, 10, 30, 5);
    ok(editor.run(
        Command::TrimClip {
            clip: a,
            start: Some(secs(3)),
            end: None,
        },
        Author::User,
    ));
    let main = &editor.project().timeline.main;
    assert_eq!(main.clips[0].id, a);
    assert_eq!(main.clips[0].source_start, secs(13));
    assert_eq!(main.clips[0].duration, secs(7));
    assert_eq!(starts(main), [0, 7]);
}

#[test]
fn a_failed_batch_changes_nothing() {
    let (mut editor, video, _) = setup();
    let clip = add_video(&mut editor, video, 0, 0, 10);
    let before = editor.project().clone();
    let history_len = editor.history().count();
    let result = editor.run(
        Command::Batch(vec![
            Command::SplitClip { clip, at: secs(5) },
            Command::SplitClip { clip, at: secs(99) },
        ]),
        Author::User,
    );
    assert_eq!(result, Err(EditError::OutOfRange));
    assert_eq!(editor.project(), &before);
    assert_eq!(editor.history().count(), history_len);
}

#[test]
fn undo_and_redo_restore_exactly() {
    let (mut editor, video, _) = setup();
    let clip = add_video(&mut editor, video, 0, 0, 10);
    let before = editor.project().clone();
    ok(editor.run(Command::SplitClip { clip, at: secs(4) }, Author::User));
    let after = editor.project().clone();

    assert_eq!(ok(editor.undo()).label, "Split clip");
    assert_eq!(editor.project(), &before);
    ok(editor.redo());
    assert_eq!(editor.project(), &after);
    ok(editor.undo());
    ok(editor.undo());
    ok(editor.undo());
    ok(editor.undo());
    assert_eq!(editor.undo(), Err(EditError::NothingToUndo));
}

#[test]
fn undo_everything_one_ai_did() {
    let (mut editor, video, _) = setup();
    let clip = add_video(&mut editor, video, 0, 0, 30);
    let before_ai = editor.project().clone();
    let claude = Author::Agent("Claude Code".into());
    let mut piece = clip;
    for at in [5, 10, 15] {
        piece = ok(editor.run(
            Command::SplitClip {
                clip: piece,
                at: secs(at),
            },
            claude.clone(),
        ))[0];
    }
    assert_eq!(editor.undo_author(&claude), 3);
    assert_eq!(editor.project(), &before_ai);
    assert_eq!(editor.undo_author(&claude), 0);
}

#[test]
fn locked_tracks_refuse_edits() {
    let (mut editor, video, _) = setup();
    let clip = add_video(&mut editor, video, 0, 0, 10);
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
    assert_eq!(
        editor.run(Command::SplitClip { clip, at: secs(2) }, Author::User),
        Err(EditError::TrackLocked)
    );
}

#[test]
fn bad_values_are_refused() {
    let (mut editor, video, _) = setup();
    let clip = add_video(&mut editor, video, 0, 0, 10);
    let set = |volume, opacity| Command::SetClip {
        clip,
        volume,
        opacity,
        transform: None,
    };
    assert!(editor.run(set(Some(-1.0), None), Author::User).is_err());
    assert!(editor.run(set(Some(f32::NAN), None), Author::User).is_err());
    assert!(editor.run(set(None, Some(1.5)), Author::User).is_err());
    assert!(editor.run(set(Some(2.0), Some(0.5)), Author::User).is_ok());
}

#[test]
fn errors_read_like_plain_sentences() {
    for error in [
        EditError::Overlap,
        EditError::TrackLocked,
        EditError::NotFound("clip"),
    ] {
        let text = error.to_string();
        assert!(text.ends_with('.'));
        assert!(!text.to_lowercase().contains("invalid"));
        assert!(!error.code().contains(' '));
    }
}
