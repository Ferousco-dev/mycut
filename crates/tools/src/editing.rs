//! Importing media, adding tracks and the basic clip edits.

use super::{Args, Tool, ToolError, ToolKind, edit, opt, p};
use mycut_project::{ClipContent, Command, Credit, EditError, MediaKind, TextStyle, TrackKind};

/// Media, tracks and basic clip edits.
pub(super) const CLIPS: &[Tool] = &[
    Tool {
        id: "media.import",
        title: "Import media",
        kind: ToolKind::Edit,
        words: &[
            "import", "add file", "bring in", "load", "video", "photo", "music",
        ],
        params: &[
            p("path", "text", "the file to import"),
            p("kind", "video|audio|image", "what kind of file it is"),
            opt("length", "time", "how long it is; leave out for images"),
            opt(
                "credit_line",
                "text",
                "the credit the licence asks for, for media found online",
            ),
            opt(
                "credit_license",
                "text",
                "licence name like CC BY 4.0; needed with credit_line",
            ),
            opt("credit_title", "text", "the work's title"),
            opt("credit_creator", "text", "who made it"),
            opt("credit_url", "text", "where it lives online"),
        ],
        run: |e, a, who| {
            let kind = match a.choice("kind", &["video", "audio", "image"])? {
                "video" => MediaKind::Video,
                "audio" => MediaKind::Audio,
                _ => MediaKind::Image,
            };
            let command = Command::ImportMedia {
                path: a.text("path")?.to_owned(),
                kind,
                duration: a.opt_time("length")?,
                credit: credit(a)?,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "track.add",
        title: "Add track",
        kind: ToolKind::Edit,
        words: &["new track", "layer", "overlay", "audio track"],
        params: &[p(
            "kind",
            "overlay|audio",
            "overlay for text and picture in picture, audio for sound",
        )],
        run: |e, a, who| {
            let kind = match a.choice("kind", &["overlay", "audio"])? {
                "overlay" => TrackKind::Overlay,
                _ => TrackKind::Audio,
            };
            edit(e, Command::AddTrack { kind }, who)
        },
    },
    Tool {
        id: "clip.add",
        title: "Add clip",
        kind: ToolKind::Edit,
        words: &["insert", "place", "put", "add to timeline", "drop"],
        params: &[
            p("media", "id", "the imported media to use"),
            p("at", "time", "where on the timeline"),
            opt("track", "id", "which track; the main track if left out"),
            opt(
                "length",
                "time",
                "how long; the rest of the media if left out",
            ),
            opt("from", "time", "where in the media to start; 0 if left out"),
        ],
        run: |e, a, who| {
            let media_id = a.id("media")?;
            let project = e.project();
            let asset = project
                .media(media_id)
                .ok_or(EditError::NotFound("media file"))?;
            let from = a.opt_time("from")?.unwrap_or_default();
            let length = match (a.opt_time("length")?, asset.duration) {
                (Some(l), _) => l,
                (None, Some(d)) => d - from,
                (None, None) => mycut_time::MediaTime::from_secs(5),
            };
            let track = match a.opt_id("track")? {
                Some(t) => t,
                None if asset.kind == MediaKind::Audio => project
                    .timeline
                    .audio
                    .first()
                    .map(|t| t.id)
                    .ok_or(EditError::NotFound("audio track"))?,
                None => project.timeline.main.id,
            };
            let command = Command::InsertClip {
                track,
                content: ClipContent::Media {
                    media: media_id,
                    kind: asset.kind,
                },
                at: a.time("at")?,
                duration: length,
                source_start: from,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "text.add",
        title: "Add text",
        kind: ToolKind::Edit,
        words: &["title", "caption", "words", "label", "type"],
        params: &[
            p("text", "text", "what it says"),
            p("at", "time", "when it appears"),
            opt("length", "time", "how long it shows; 3 seconds if left out"),
            opt(
                "track",
                "id",
                "which overlay track; the first one if left out",
            ),
        ],
        run: |e, a, who| {
            // Check everything before making a track, so a refused request
            // leaves nothing behind.
            let text = a.text("text")?;
            if text.is_empty() || text.chars().count() > 10_000 {
                return Err(ToolError::BadArg {
                    name: "text",
                    expected: "between 1 and 10,000 characters",
                });
            }
            let at = a.time("at")?;
            let length = a.opt_time("length")?;
            let track = if let Some(t) = a.opt_id("track")? {
                t
            } else if let Some(t) = e.project().timeline.overlays.first() {
                t.id
            } else {
                let created = e.run(
                    Command::AddTrack {
                        kind: TrackKind::Overlay,
                    },
                    who.clone(),
                )?;
                *created
                    .first()
                    .ok_or(EditError::NotFound("overlay track"))?
            };
            let command = Command::InsertClip {
                track,
                content: ClipContent::Text(TextStyle::plain(text)),
                at,
                duration: length.unwrap_or(mycut_time::MediaTime::from_secs(3)),
                source_start: mycut_time::MediaTime::ZERO,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "clip.move",
        title: "Move clip",
        kind: ToolKind::Edit,
        words: &["drag", "shift", "reorder", "slide"],
        params: &[
            p("clip", "id", "the clip to move"),
            p("start", "time", "its new start time"),
            opt("track", "id", "a new track; the same one if left out"),
        ],
        run: |e, a, who| {
            let clip = a.id("clip")?;
            let track = match a.opt_id("track")? {
                Some(t) => t,
                None => {
                    e.project()
                        .timeline
                        .find_clip(clip)
                        .ok_or(EditError::NotFound("clip"))?
                        .0
                        .id
                }
            };
            let command = Command::MoveClip {
                clip,
                track,
                start: a.time("start")?,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "clip.split",
        title: "Split clip",
        kind: ToolKind::Edit,
        words: &["cut", "slice", "razor", "blade", "divide"],
        params: &[
            p("clip", "id", "the clip to split"),
            p("at", "time", "where on the timeline to cut"),
        ],
        run: |e, a, who| {
            let command = Command::SplitClip {
                clip: a.id("clip")?,
                at: a.time("at")?,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "clip.trim",
        title: "Trim clip",
        kind: ToolKind::Edit,
        words: &["shorten", "trim", "cut start", "cut end", "tighten"],
        params: &[
            p("clip", "id", "the clip to trim"),
            opt("start", "time", "new start edge on the timeline"),
            opt("end", "time", "new end edge on the timeline"),
        ],
        run: |e, a, who| {
            let (start, end) = (a.opt_time("start")?, a.opt_time("end")?);
            if start.is_none() && end.is_none() {
                return Err(ToolError::MissingArg("start or end"));
            }
            let command = Command::TrimClip {
                clip: a.id("clip")?,
                start,
                end,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "clip.delete",
        title: "Delete clips",
        kind: ToolKind::Edit,
        words: &["remove", "delete", "erase", "drop clip"],
        params: &[
            p("clips", "ids", "the clips to delete"),
            opt("ripple", "bool", "move later clips left to close the gap"),
        ],
        run: |e, a, who| {
            let command = Command::DeleteClips {
                clips: a.ids("clips")?,
                ripple: a.opt_bool("ripple")?.unwrap_or(false),
            };
            edit(e, command, who)
        },
    },
];

fn credit(a: &Args) -> Result<Option<Credit>, ToolError> {
    let Some(line) = a.opt_text("credit_line")? else {
        return Ok(None);
    };
    let text = |name| a.opt_text(name).map(|v| v.unwrap_or_default().to_owned());
    Ok(Some(Credit {
        title: text("credit_title")?,
        creator: text("credit_creator")?,
        license: a.text("credit_license")?.to_owned(),
        url: text("credit_url")?,
        line: line.to_owned(),
    }))
}
