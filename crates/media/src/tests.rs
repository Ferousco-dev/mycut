use mycut_project::{Author, Editor, Settings};
use serde_json::json;

use super::*;

fn project_with_a_clip() -> Project {
    let mut e = Editor::new(Project::new(Settings::default()));
    let run = |e: &mut Editor, cmd| match e.run(cmd, Author::User) {
        Ok(created) => created,
        Err(err) => unreachable!("{err}"),
    };
    let media = run(
        &mut e,
        mycut_project::Command::ImportMedia {
            path: "/a.mp4".into(),
            kind: MediaKind::Video,
            duration: Some(MediaTime::from_secs(20)),
            credit: None,
        },
    )[0];
    let main = e.project().timeline.main.id;
    run(
        &mut e,
        mycut_project::Command::InsertClip {
            track: main,
            content: ClipContent::Media {
                media,
                kind: MediaKind::Video,
            },
            at: MediaTime::ZERO,
            duration: MediaTime::from_secs(5),
            source_start: MediaTime::from_secs(2),
        },
    );
    e.project().clone()
}

#[test]
fn an_empty_timeline_is_refused() {
    let p = Project::new(Settings::default());
    assert!(matches!(plan(&p, Codec::H264), Err(ExportError::Empty)));
}

#[test]
fn the_plan_has_the_picture_and_its_sound() {
    let p = project_with_a_clip();
    let Ok(made) = plan(&p, Codec::Hevc) else {
        unreachable!("no plan")
    };
    let Ok(value) = serde_json::to_value(made) else {
        unreachable!("the plan isn't JSON")
    };
    assert_eq!(value["codec"], json!("hevc"));
    assert_eq!(value["duration"], json!(5.0));
    assert_eq!(value["layers"][0]["clips"][0]["from"], json!(2.0));
    assert_eq!(
        value["layers"][0]["clips"][0]["look"]["filter"],
        json!("none")
    );
    assert_eq!(value["audio"][0]["path"], json!("/a.mp4"));
}

#[test]
fn free_path_never_overwrites() {
    let dir = std::env::temp_dir().join(format!("mycut-free-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let first = dir.join("Clip.mp4");
    assert_eq!(free_path(&first), first);
    let _ = fs::write(&first, b"x");
    assert_eq!(free_path(&first), dir.join("Clip 2.mp4"));
    let _ = fs::remove_dir_all(&dir);
}

fn levels(db: &[f32]) -> Levels {
    Levels {
        step: 0.1,
        db: db.to_vec(),
    }
}

fn secs_of(spans: &[(MediaTime, MediaTime)]) -> Vec<(f64, f64)> {
    spans
        .iter()
        .map(|(a, b)| {
            let r = |t: MediaTime| (t.as_secs_f64() * 100.0).round() / 100.0;
            (r(*a), r(*b))
        })
        .collect()
}

#[test]
fn quiet_finds_long_pauses_and_pads_them() {
    let q = Quiet {
        floor_db: -35.0,
        min_secs: 0.5,
        pad_secs: 0.1,
    };
    // 1 s talk, 1 s pause, 0.3 s talk, 0.3 s pause (too short), 1 s talk.
    let mut db = vec![-20.0; 10];
    db.extend([-60.0; 10]);
    db.extend([-20.0; 3]);
    db.extend([-60.0; 3]);
    db.extend([-20.0; 10]);
    assert_eq!(secs_of(&quiet_spans(&levels(&db), q)), vec![(1.1, 1.9)]);
}

#[test]
fn quiet_at_the_ends_is_cut_without_padding() {
    let q = Quiet {
        floor_db: -35.0,
        min_secs: 0.5,
        pad_secs: 0.1,
    };
    let mut db = vec![-70.0; 8];
    db.extend([-20.0; 10]);
    db.extend([-70.0; 6]);
    assert_eq!(
        secs_of(&quiet_spans(&levels(&db), q)),
        vec![(0.0, 0.7), (1.9, 2.4)]
    );
}

#[test]
fn quiet_finds_nothing_in_steady_talk_or_bad_levels() {
    let q = Quiet::default();
    assert!(quiet_spans(&levels(&[-20.0; 50]), q).is_empty());
    assert!(
        quiet_spans(
            &Levels {
                step: 0.0,
                db: vec![-90.0; 50]
            },
            q
        )
        .is_empty()
    );
    assert!(q.is_valid());
    assert!(!Quiet { floor_db: 5.0, ..q }.is_valid());
}
