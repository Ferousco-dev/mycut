mod editing;
mod files;
mod keys;
mod remove_time;
mod sound;
mod timing;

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

fn reopen(project: &Project) -> Result<Project, FileError> {
    let json = match file::to_json(project) {
        Ok(json) => json,
        Err(error) => unreachable!("save failed: {error}"),
    };
    file::from_json(&json)
}

fn sound_clips(editor: &Editor) -> Vec<(i64, i64, i64)> {
    editor
        .project()
        .timeline
        .audio
        .iter()
        .flat_map(|t| &t.clips)
        .map(|c| {
            (
                c.start.ticks() / 120_000,
                c.end().ticks() / 120_000,
                c.source_start.ticks() / 120_000,
            )
        })
        .collect()
}
