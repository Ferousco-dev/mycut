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
            credit: None,
        },
        Author::User,
    ))[0];
    let audio = ok(editor.run(
        Command::ImportMedia {
            path: "music.mp3".into(),
            kind: MediaKind::Audio,
            duration: Some(secs(30)),
            credit: None,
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

fn reopen(project: &Project) -> Result<Project, FileError> {
    let json = match file::to_json(project) {
        Ok(json) => json,
        Err(error) => unreachable!("save failed: {error}"),
    };
    file::from_json(&json)
}

#[test]
fn saved_project_opens_the_same() {
    let (mut editor, video, _) = setup();
    add_video(&mut editor, video, 0, 0, 10);
    add_video(&mut editor, video, 10, 20, 5);
    let opened = reopen(editor.project());
    assert_eq!(opened.ok().as_ref(), Some(editor.project()));
}

#[test]
fn files_that_are_not_projects_are_refused() {
    for text in ["", "{}", "[1,2]", r#"{"format":"other","version":1}"#] {
        assert!(
            matches!(file::from_json(text), Err(FileError::NotAProject)),
            "{text}"
        );
    }
    let newer = r#"{"format":"mycut-project","version":99,"project":{}}"#;
    assert!(matches!(file::from_json(newer), Err(FileError::TooNew)));
}

#[test]
fn hand_edited_files_that_break_the_rules_are_refused() {
    let (mut editor, video, _) = setup();
    add_video(&mut editor, video, 0, 0, 10);
    add_video(&mut editor, video, 10, 20, 5);

    let mut gap = editor.project().clone();
    gap.timeline.main.clips[1].start = secs(12);
    assert!(matches!(reopen(&gap), Err(FileError::Invalid(_))));

    let mut past_end = editor.project().clone();
    past_end.timeline.main.clips[1].source_start = secs(58);
    assert!(matches!(reopen(&past_end), Err(FileError::Invalid(_))));

    let mut loud = editor.project().clone();
    loud.timeline.main.clips[0].volume = 40.0;
    assert!(matches!(reopen(&loud), Err(FileError::Invalid(_))));

    let mut twin = editor.project().clone();
    twin.timeline.main.clips[1].id = twin.timeline.main.clips[0].id;
    assert!(matches!(reopen(&twin), Err(FileError::Invalid(_))));
}

#[test]
fn colours_save_as_hex() {
    assert_eq!(Rgba::parse("#fff"), Some(Rgba::WHITE));
    assert_eq!(Rgba::parse("#0a84ff"), Some(Rgba([10, 132, 255, 255])));
    assert_eq!(Rgba::parse("0a84ff"), None);
    assert_eq!(Rgba::parse("#ü0000"), None);
    assert_eq!(String::from(Rgba([10, 132, 255, 128])), "#0a84ff80");
}

#[test]
fn files_from_before_looks_and_fades_still_open() {
    let mut e = Editor::new(Project::new(Settings::default()));
    ok(e.run(
        Command::ImportMedia {
            path: "a.mp4".into(),
            kind: MediaKind::Video,
            duration: Some(secs(9)),
            credit: None,
        },
        Author::User,
    ));
    let Ok(json) = file::to_json(e.project()) else {
        unreachable!("saving failed")
    };
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&json) else {
        unreachable!("saved file isn't JSON")
    };
    // A clip the way an older version wrote it: no look, no fades.
    value["project"]["timeline"]["main"]["clips"] = serde_json::json!([{
        "id": 3, "content": {"type": "media", "media": 2, "kind": "video"},
        "start": 0, "duration": 120_000, "source_start": 0, "volume": 1.0, "opacity": 1.0,
        "transform": {"x": 0.0, "y": 0.0, "scale": 1.0, "rotation_deg": 0.0}
    }]);
    value["project"]["next_id"] = serde_json::json!(4);
    let Ok(opened) = file::from_json(&value.to_string()) else {
        unreachable!("an older file was refused")
    };
    let clip = &opened.timeline.main.clips[0];
    assert_eq!(clip.look, Look::NEUTRAL);
    assert_eq!(clip.fade_in, MediaTime::ZERO);
}

fn caption(text: &str, at: i64, len: i64) -> CaptionLine {
    CaptionLine {
        text: text.into(),
        at: secs(at),
        duration: secs(len),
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
