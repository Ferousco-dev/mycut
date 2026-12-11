//! Saving and opening project files.

use super::*;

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
