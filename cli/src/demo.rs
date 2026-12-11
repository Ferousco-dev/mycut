//! `mycut demo`: the demo recipe's finishing pass. After Claude has
//! recorded the pieces and voiced them, this zooms each piece onto the
//! cursor, joins the pieces, adds a title, word-by-word captions and ducks
//! the music. Every step runs as one AI author, so one undo takes it all
//! back (AI-5). With `dry`, it only lists the steps.

use std::path::Path;

use mycut_project::{Author, ClipContent, MediaKind, Project, file};
use serde_json::{Value, json};

use crate::Failure;
use crate::project::run_tool;

/// Choices for the finishing pass.
pub(crate) struct DemoJob<'a> {
    pub title: Option<&'a str>,
    pub whisper: bool,
    /// `karaoke`, `pop` or `none`.
    pub words: &'a str,
    pub dry: bool,
    /// Pieces to zoom onto the cursor: clip ids. None by default, since
    /// a zoom only helps where something small needs a closer look.
    pub zoom: &'a [u64],
    /// How pieces meet: a transition kind like dissolve, or none for cuts.
    pub join: &'a str,
}

/// How long the dissolve between pieces is.
const JOIN: &str = "0.4s";
/// How long the title stays up.
const TITLE: &str = "2.5s";

/// One step of the plan, and whether it needs to listen to the sound.
enum Step {
    Follow(u64),
    Join(u64),
    Title(String),
    Captions,
    Duck,
}

impl Step {
    fn says(&self) -> String {
        match self {
            Self::Follow(c) => format!("Zoom clip {c} onto the cursor"),
            Self::Join(c) => format!("Transition into clip {c}"),
            Self::Title(t) => format!("Title \"{t}\" for the first {TITLE}"),
            Self::Captions => "Captions, word by word".into(),
            Self::Duck => "Lower the music under the voice".into(),
        }
    }
}

fn has_cursor_path(project: &Project, content: &ClipContent) -> bool {
    match content {
        ClipContent::Media {
            media,
            kind: MediaKind::Video,
        } => project
            .media(*media)
            .is_some_and(|m| Path::new(&m.path).with_extension("cursor.json").is_file()),
        _ => false,
    }
}

fn plan(project: &Project, job: &DemoJob) -> Vec<Step> {
    let tl = &project.timeline;
    let mut steps = Vec::new();
    for (i, c) in tl.main.clips.iter().enumerate() {
        if job.zoom.contains(&c.id.0)
            && has_cursor_path(project, &c.content)
            && c.keys.scale.is_empty()
        {
            steps.push(Step::Follow(c.id.0));
        }
        if i > 0 && c.transition.is_none() && job.join != "none" {
            steps.push(Step::Join(c.id.0));
        }
    }
    if let Some(t) = job.title.map(str::trim).filter(|t| !t.is_empty()) {
        steps.push(Step::Title(t.to_owned()));
    }
    let voiced = tl
        .audio
        .iter()
        .flat_map(|t| &t.clips)
        .any(|c| match c.content {
            ClipContent::Media { media, .. } => project
                .media(media)
                .is_some_and(|m| mycut_media::is_voice_file(&m.path)),
            ClipContent::Text(_) => false,
        });
    if voiced && !tl.overlays.iter().any(|t| t.captions) {
        steps.push(Step::Captions);
    }
    let (_, music) = mycut_media::voice_and_music(project, None);
    if voiced && !music.is_empty() {
        steps.push(Step::Duck);
    }
    steps
}

pub(crate) fn demo(path: &Path, job: &DemoJob, author: &Author) -> Result<Value, Failure> {
    if !matches!(job.words, "karaoke" | "pop" | "none") {
        return Err(Failure::Usage(
            "Give --words as karaoke, pop or none.".into(),
        ));
    }
    let project = file::open(path).map_err(Failure::File)?;
    if project.timeline.main.clips.is_empty() {
        return Err(Failure::Usage(
            "The main track is empty. Record the pieces first with `mycut record`.".into(),
        ));
    }
    let steps = plan(&project, job);
    let list: Vec<String> = steps.iter().map(Step::says).collect();
    if job.dry || steps.is_empty() {
        return Ok(
            json!({ "plan": list, "note": "Nothing was changed. Run without --dry to do it; one undo takes it all back." }),
        );
    }
    for step in &steps {
        match step {
            Step::Follow(c) => {
                run_tool(path, "clip.follow", &json!({ "clip": c }), author.clone())?;
            }
            Step::Join(c) => {
                let kind = job.join;
                run_tool(
                    path,
                    "clip.transition",
                    &json!({ "clip": c, "kind": kind, "length": JOIN }),
                    author.clone(),
                )?;
            }
            Step::Title(t) => {
                run_tool(
                    path,
                    "text.add",
                    &json!({ "text": t, "at": 0, "length": TITLE }),
                    author.clone(),
                )?;
            }
            Step::Captions => {
                crate::media::captions(path, job.whisper, author.clone())?;
                if job.words != "none" {
                    run_tool(
                        path,
                        "captions.style",
                        &json!({ "animate": job.words }),
                        author.clone(),
                    )?;
                }
            }
            Step::Duck => {
                crate::media::duck(path, -12.0, None, author.clone())?;
            }
        }
    }
    let name = match author {
        Author::Agent(n) => n.as_str(),
        _ => "polish",
    };
    Ok(
        json!({ "done": list, "undo": format!("To take it all back: mycut run <file> edit.undo_agent name={name}") }),
    )
}
