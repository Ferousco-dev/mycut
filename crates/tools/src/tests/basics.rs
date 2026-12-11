//! The registry, search, a whole edit, refusals and undoing an AI.

use super::*;

#[test]
fn tool_ids_are_unique_and_described() {
    let mut seen = std::collections::HashSet::new();
    for tool in all() {
        assert!(seen.insert(tool.id), "duplicate {}", tool.id);
        assert!(!tool.words.is_empty(), "{} has no words", tool.id);
        assert!(tool.id.contains('.'), "{} needs a group", tool.id);
    }
}

#[test]
fn search_finds_tools_by_the_words_people_use() {
    assert_eq!(search("cut").first().map(|t| t.id), Some("clip.split"));
    assert_eq!(
        search("mute the music").first().map(|t| t.id),
        Some("track.set")
    );
    assert_eq!(
        search("undo claude").first().map(|t| t.id),
        Some("edit.undo_agent")
    );
    assert!(search("zzzz").is_empty());
}

#[test]
fn a_whole_edit_through_tools() {
    let mut e = editor();
    let video = first_id(&go(
        &mut e,
        "media.import",
        json!({"path": "a.mp4", "kind": "video", "length": "1:00"}),
    ));
    let clip = first_id(&go(
        &mut e,
        "clip.add",
        json!({"media": video, "at": 0, "length": "20s"}),
    ));
    go(&mut e, "clip.split", json!({"clip": clip, "at": "10s"}));
    go(&mut e, "text.add", json!({"text": "Hello", "at": 2}));
    let main = &e.project().timeline.main;
    assert_eq!(main.clips.len(), 2);
    assert_eq!(e.project().timeline.overlays.len(), 1);

    go(&mut e, "clip.set", json!({"clip": clip, "scale": 1.5}));
    let scaled = e
        .project()
        .timeline
        .find_clip(Id(clip.as_u64().unwrap_or(0)))
        .map(|c| c.1.transform.scale);
    assert_eq!(scaled, Some(1.5));
}

#[test]
fn bad_arguments_are_refused_with_a_reason() {
    let mut e = editor();
    let err =
        |e: &mut Editor, id: &str, a: Value| run(e, id, &a, Author::Cli).err().map(|x| x.code());
    assert_eq!(err(&mut e, "nope", json!({})), Some("unknown_tool"));
    assert_eq!(
        err(&mut e, "clip.split", json!({"at": 1})),
        Some("missing_arg")
    );
    assert_eq!(
        err(&mut e, "clip.split", json!({"clip": "x", "at": 1})),
        Some("bad_arg")
    );
    assert_eq!(
        err(&mut e, "clip.split", json!({"clip": 1, "at": "soon"})),
        Some("bad_arg")
    );
    assert_eq!(err(&mut e, "clip.split", json!([1])), Some("bad_arg"));
    assert_eq!(
        err(&mut e, "clip.split", json!({"clip": 99, "at": 1})),
        Some("not_found")
    );
    assert_eq!(
        err(&mut e, "media.import", json!({"path": "a", "kind": "gif"})),
        Some("bad_arg")
    );
}

#[test]
fn undo_everything_an_ai_did() {
    let mut e = editor();
    let video = first_id(&go(
        &mut e,
        "media.import",
        json!({"path": "a.mp4", "kind": "video", "length": 60}),
    ));
    let agent = Author::Agent("Claude Code".into());
    for at in [0, 10, 20] {
        let r = run(
            &mut e,
            "clip.add",
            &json!({"media": video, "at": at, "length": 10}),
            agent.clone(),
        );
        assert!(r.is_ok());
    }
    assert_eq!(e.project().timeline.main.clips.len(), 3);
    let undone = go(&mut e, "edit.undo_agent", json!({"name": "Claude Code"}));
    assert_eq!(undone["undone"], 3);
    assert!(e.project().timeline.main.clips.is_empty());
    assert_eq!(e.project().media.len(), 1);
}

#[test]
fn refused_text_leaves_no_empty_track_behind() {
    let mut e = editor();
    let r = run(
        &mut e,
        "text.add",
        &json!({"text": "", "at": 0}),
        Author::Cli,
    );
    assert_eq!(r.err().map(|x| x.code()), Some("bad_arg"));
    let r = run(
        &mut e,
        "text.add",
        &json!({"text": "Hi", "at": "soon"}),
        Author::Cli,
    );
    assert_eq!(r.err().map(|x| x.code()), Some("bad_arg"));
    assert!(e.project().timeline.overlays.is_empty());
}
