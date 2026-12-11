//! Every action `MyCut` can take, in one list (RULE.md DEV-7).
//!
//! The app, the `mycut` command and AI tools all find and run actions
//! through this registry. Each tool has an id, a title, the words people
//! use for it, and its parameters. Arguments come in as JSON and are
//! checked here before anything reaches the project.

mod args;

use mycut_project::{
    Author, CaptionLine, ClipContent, Command, Credit, EditError, Editor, FilmLook, Filter, Look,
    MediaKind, Rgba, TextChange, TextStyle, TrackKind, Transform,
};
use mycut_time::{FrameRate, MediaTime};
use serde::Serialize;
use serde_json::{Value, json};

pub use args::Args;

/// What a tool does to the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    /// Changes the project. Undoable.
    Edit,
    /// Reads only.
    View,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Param {
    pub name: &'static str,
    /// `id`, `ids`, `time`, `number`, `text`, `bool` or a list of choices.
    pub kind: &'static str,
    pub required: bool,
    pub help: &'static str,
}

const fn p(name: &'static str, kind: &'static str, help: &'static str) -> Param {
    Param {
        name,
        kind,
        required: true,
        help,
    }
}

const fn opt(name: &'static str, kind: &'static str, help: &'static str) -> Param {
    Param {
        name,
        kind,
        required: false,
        help,
    }
}

type Handler = fn(&mut Editor, &Args, Author) -> Result<Value, ToolError>;

#[derive(Clone, Copy, Serialize)]
pub struct Tool {
    pub id: &'static str,
    pub title: &'static str,
    pub kind: ToolKind,
    /// Words people use for this, for search and the small local model.
    pub words: &'static [&'static str],
    pub params: &'static [Param],
    #[serde(skip)]
    run: Handler,
}

impl std::fmt::Debug for Tool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tool")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Why a tool didn't run. `code()` is for programs, `Display` for people.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum ToolError {
    #[error("There's no tool called \"{0}\". Run `mycut tools` to see them all.")]
    UnknownTool(String),
    #[error("Add `{0}`: this tool needs it.")]
    MissingArg(&'static str),
    #[error("`{name}` should be {expected}.")]
    BadArg {
        name: &'static str,
        expected: &'static str,
    },
    #[error("{0}")]
    Edit(#[from] EditError),
}

impl ToolError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownTool(_) => "unknown_tool",
            Self::MissingArg(_) => "missing_arg",
            Self::BadArg { .. } => "bad_arg",
            Self::Edit(e) => e.code(),
        }
    }
}

/// All tools, in the order they're listed.
pub fn all() -> &'static [Tool] {
    TOOLS
}

pub fn find(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id == id)
}

/// Tools that match what someone typed, best first. Matches whole words in
/// the title and word list, then prefixes.
pub fn search(query: &str) -> Vec<&'static Tool> {
    let terms: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_lowercase)
        .collect();
    if terms.is_empty() {
        return TOOLS.iter().collect();
    }
    let mut scored: Vec<(usize, &Tool)> = TOOLS
        .iter()
        .filter_map(|tool| {
            let hay: Vec<String> = tool
                .title
                .split(' ')
                .chain(tool.words.iter().flat_map(|w| w.split(' ')))
                .map(str::to_lowercase)
                .collect();
            // People lead with the action ("mute the music"), so earlier
            // words count for more.
            let score: usize = terms
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let weight = terms.len() - i;
                    if hay.iter().any(|h| h == t) {
                        3 * weight
                    } else if hay.iter().any(|h| h.starts_with(t.as_str())) {
                        weight
                    } else {
                        0
                    }
                })
                .sum();
            (score > 0).then_some((score, tool))
        })
        .collect();
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.into_iter().map(|(_, t)| t).collect()
}

/// Runs a tool by id with JSON arguments.
pub fn run(
    editor: &mut Editor,
    id: &str,
    args: &Value,
    author: Author,
) -> Result<Value, ToolError> {
    let tool = find(id).ok_or_else(|| ToolError::UnknownTool(id.to_owned()))?;
    let args = Args::new(args, editor.project().settings.frame_rate)?;
    (tool.run)(editor, &args, author)
}

fn edit(editor: &mut Editor, command: Command, author: Author) -> Result<Value, ToolError> {
    let label = command.label();
    let created = editor.run(command, author)?;
    Ok(json!({ "done": label, "created": created }))
}

static TOOLS: &[Tool] = &[
    Tool {
        id: "project.info",
        title: "Show project",
        kind: ToolKind::View,
        words: &["info", "settings", "size", "length", "status"],
        params: &[],
        run: |e, _, _| {
            let p = e.project();
            Ok(json!({
                "settings": p.settings,
                "duration": p.timeline.duration(),
                "media": p.media.len(),
                "tracks": p.timeline.tracks().count(),
                "clips": p.timeline.tracks().map(|t| t.clips.len()).sum::<usize>(),
            }))
        },
    },
    Tool {
        id: "timeline.show",
        title: "Show timeline",
        kind: ToolKind::View,
        words: &["list", "clips", "tracks", "what's there", "timeline"],
        params: &[],
        run: |e, _, _| Ok(json!({ "media": e.project().media, "timeline": e.project().timeline })),
    },
    Tool {
        id: "history.show",
        title: "Show recent changes",
        kind: ToolKind::View,
        words: &["history", "changes", "log", "what changed"],
        params: &[],
        run: |e, _, _| Ok(json!(e.history().take(50).collect::<Vec<_>>())),
    },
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
    Tool {
        id: "time.remove",
        title: "Remove stretches of time",
        kind: ToolKind::Edit,
        words: &[
            "cut silence",
            "remove pauses",
            "jump cut",
            "tighten",
            "remove time",
        ],
        params: &[p(
            "ranges",
            "ranges",
            "timeline stretches to take out of every track, like \"2s-4s, 10s-15s\"",
        )],
        run: |e, a, who| {
            let command = Command::RemoveTime {
                ranges: a.ranges("ranges")?,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "clip.set",
        title: "Change clip",
        kind: ToolKind::Edit,
        words: &[
            "volume", "opacity", "position", "scale", "rotate", "resize", "move", "louder",
            "quieter",
        ],
        params: &[
            p("clip", "id", "the clip to change"),
            opt("volume", "number", "0 to 4; 1 is normal"),
            opt("opacity", "number", "0 to 1"),
            opt("x", "number", "left and right, -1 to 1 from the centre"),
            opt("y", "number", "up and down, -1 to 1 from the centre"),
            opt("scale", "number", "1 is normal size"),
            opt("rotation", "number", "degrees"),
        ],
        run: |e, a, who| {
            let clip = a.id("clip")?;
            let current = e
                .project()
                .timeline
                .find_clip(clip)
                .ok_or(EditError::NotFound("clip"))?
                .1
                .transform;
            let parts = [
                a.opt_num("x")?,
                a.opt_num("y")?,
                a.opt_num("scale")?,
                a.opt_num("rotation")?,
            ];
            let transform = parts.iter().any(Option::is_some).then(|| Transform {
                x: parts[0].unwrap_or(current.x),
                y: parts[1].unwrap_or(current.y),
                scale: parts[2].unwrap_or(current.scale),
                rotation_deg: parts[3].unwrap_or(current.rotation_deg),
            });
            let command = Command::SetClip {
                clip,
                volume: a.opt_num("volume")?,
                opacity: a.opt_num("opacity")?,
                transform,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "track.set",
        title: "Change track",
        kind: ToolKind::Edit,
        words: &["mute", "unmute", "hide", "show", "lock", "unlock"],
        params: &[
            p("track", "id", "the track to change"),
            opt("muted", "bool", "silence it"),
            opt("hidden", "bool", "hide it from the picture"),
            opt("locked", "bool", "stop edits to it"),
        ],
        run: |e, a, who| {
            let command = Command::SetTrack {
                track: a.id("track")?,
                muted: a.opt_bool("muted")?,
                hidden: a.opt_bool("hidden")?,
                locked: a.opt_bool("locked")?,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "clip.look",
        title: "Change colour and effects",
        kind: ToolKind::Edit,
        words: &[
            "filter",
            "colour",
            "color",
            "brightness",
            "contrast",
            "saturation",
            "warm",
            "cool",
            "black and white",
            "blur",
            "vignette",
            "adjust",
            "grade",
            "effect",
        ],
        params: &[
            p("clip", "id", "the clip to change"),
            opt(
                "filter",
                "text",
                "none, mono, noir, warm, cool, vivid, fade or chrome",
            ),
            opt("brightness", "number", "-1 to 1; 0 is unchanged"),
            opt("contrast", "number", "0 to 2; 1 is unchanged"),
            opt(
                "saturation",
                "number",
                "0 to 2; 1 is unchanged, 0 is black and white",
            ),
            opt("warmth", "number", "-1 (cooler) to 1 (warmer)"),
            opt("blur", "number", "0 to 1"),
            opt("vignette", "number", "0 to 1, darkens the corners"),
            opt(
                "film",
                "text",
                "a film look like portra_400 or kodachrome_64 (`mycut library looks` lists them), or none",
            ),
            opt(
                "film_amount",
                "number",
                "0 to 1, how much of the film look shows",
            ),
            opt("reset", "bool", "start from no look at all"),
        ],
        run: |e, a, who| {
            let clip = a.id("clip")?;
            let mut look = if a.opt_bool("reset")?.unwrap_or(false) {
                Look::NEUTRAL
            } else {
                e.project()
                    .timeline
                    .find_clip(clip)
                    .ok_or(EditError::NotFound("clip"))?
                    .1
                    .look
            };
            let names: Vec<&'static str> = Filter::ALL.iter().map(|f| f.name()).collect();
            if let Some(name) = a.opt_choice("filter", &names)? {
                look.filter = Filter::ALL
                    .into_iter()
                    .find(|f| f.name() == name)
                    .unwrap_or_default();
            }
            if let Some(name) = a.opt_text("film")? {
                look.film = if name == "none" {
                    None
                } else {
                    Some(FilmLook::from_name(name).ok_or(ToolError::BadArg {
                        name: "film",
                        expected: "a film look name like portra_400, or none",
                    })?)
                };
            }
            let fields: [(&'static str, &mut f32); 7] = [
                ("brightness", &mut look.brightness),
                ("contrast", &mut look.contrast),
                ("saturation", &mut look.saturation),
                ("warmth", &mut look.warmth),
                ("blur", &mut look.blur),
                ("vignette", &mut look.vignette),
                ("film_amount", &mut look.film_amount),
            ];
            for (name, slot) in fields {
                if let Some(v) = a.opt_num(name)? {
                    *slot = v;
                }
            }
            edit(e, Command::SetLook { clip, look }, who)
        },
    },
    Tool {
        id: "clip.fade",
        title: "Fade in or out",
        kind: ToolKind::Edit,
        words: &[
            "fade",
            "fade in",
            "fade out",
            "transition",
            "dissolve",
            "ease in",
        ],
        params: &[
            p("clip", "id", "the clip to fade"),
            opt("in", "time", "fade in length; 0 removes it"),
            opt("out", "time", "fade out length; 0 removes it"),
        ],
        run: |e, a, who| {
            let command = Command::SetFades {
                clip: a.id("clip")?,
                fade_in: a.opt_time("in")?,
                fade_out: a.opt_time("out")?,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "transition.dip",
        title: "Dip to black between two clips",
        kind: ToolKind::Edit,
        words: &["dip to black", "transition", "cut", "fade through black"],
        params: &[
            p("clip", "id", "the clip after the cut, on the main track"),
            opt("length", "time", "the whole dip; defaults to 1 second"),
        ],
        run: |e, a, who| {
            let clip = a.id("clip")?;
            let length = a.opt_time("length")?.unwrap_or(MediaTime::from_secs(1));
            let half = MediaTime::from_ticks(length.ticks() / 2);
            let main = &e.project().timeline.main.clips;
            let index = main
                .iter()
                .position(|c| c.id == clip)
                .ok_or(ToolError::BadArg {
                    name: "clip",
                    expected: "a clip on the main track",
                })?;
            let before = index
                .checked_sub(1)
                .and_then(|i| main.get(i))
                .ok_or(ToolError::BadArg {
                    name: "clip",
                    expected: "a clip with another clip before it",
                })?
                .id;
            let command = Command::Batch(vec![
                Command::SetFades {
                    clip: before,
                    fade_in: None,
                    fade_out: Some(half),
                },
                Command::SetFades {
                    clip,
                    fade_in: Some(half),
                    fade_out: None,
                },
            ]);
            edit(e, command, who)
        },
    },
    Tool {
        id: "text.set",
        title: "Edit text",
        kind: ToolKind::Edit,
        words: &[
            "edit text",
            "rename title",
            "words",
            "font",
            "text size",
            "text colour",
        ],
        params: &[
            p("clip", "id", "the text clip"),
            opt("text", "text", "the new words"),
            opt("font", "text", "a font installed on this Mac"),
            opt("size", "number", "in canvas pixels"),
            opt("color", "text", "like #ffffff"),
            opt("bold", "bool", "true or false"),
            opt("caps", "bool", "show in capitals"),
            opt(
                "outline",
                "number",
                "thickness, 0 (none) to 0.25 of the text size",
            ),
            opt("outline_color", "text", "like #000000"),
            opt("shadow", "number", "0 (none) to 1"),
            opt(
                "background",
                "text",
                "box colour like #000000aa; #00000000 for none",
            ),
        ],
        run: |e, a, who| {
            let command = Command::SetText {
                clip: a.id("clip")?,
                text: a.opt_text("text")?.map(str::to_owned),
                change: text_change(a)?,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "project.set",
        title: "Change project settings",
        kind: ToolKind::Edit,
        words: &[
            "canvas",
            "resolution",
            "frame rate",
            "fps",
            "aspect",
            "vertical",
            "square",
        ],
        params: &[
            opt("width", "number", "pixels, even, 16 to 8192"),
            opt("height", "number", "pixels, even, 16 to 8192"),
            opt("fps", "number", "24, 25, 29.97, 30 or 60"),
        ],
        run: |e, a, who| {
            let side = |name: &'static str| -> Result<Option<u32>, ToolError> {
                a.opt_num(name)?
                    .map(|v| {
                        if v.fract() == 0.0 && (16.0..=8192.0).contains(&v) {
                            // Checked whole and in range just above.
                            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                            Ok(v as u32)
                        } else {
                            Err(ToolError::BadArg {
                                name,
                                expected: "a whole number of pixels from 16 to 8192",
                            })
                        }
                    })
                    .transpose()
            };
            let frame_rate = a
                .opt_num("fps")?
                .map(|f| match f {
                    v if (v - 24.0).abs() < 0.01 => Ok(FrameRate::FPS_24),
                    v if (v - 25.0).abs() < 0.01 => Ok(FrameRate::FPS_25),
                    v if (v - 29.97).abs() < 0.01 => FrameRate::new(30_000, 1001).ok_or(BAD_FPS),
                    v if (v - 30.0).abs() < 0.01 => Ok(FrameRate::FPS_30),
                    v if (v - 60.0).abs() < 0.01 => Ok(FrameRate::FPS_60),
                    _ => Err(BAD_FPS),
                })
                .transpose()?;
            let command = Command::SetSettings {
                width: side("width")?,
                height: side("height")?,
                frame_rate,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "captions.add",
        title: "Add captions",
        kind: ToolKind::Edit,
        words: &[
            "captions",
            "subtitles",
            "transcript",
            "auto captions",
            "srt",
        ],
        params: &[
            p(
                "lines",
                "list",
                "[{text, at, length}] with times in seconds; `mycut captions` makes these from speech",
            ),
            opt(
                "size",
                "number",
                "text size in canvas pixels; about 5% of the height if left out",
            ),
            opt("y", "number", "-1 (bottom) to 1 (top); -0.8 if left out"),
        ],
        run: |e, a, who| {
            let Some(Value::Array(items)) = a.raw("lines") else {
                return Err(bad_lines());
            };
            let mut lines = Vec::with_capacity(items.len());
            for item in items {
                let text = item
                    .get("text")
                    .and_then(Value::as_str)
                    .ok_or_else(bad_lines)?;
                let time = |key: &str| {
                    item.get(key)
                        .and_then(Value::as_f64)
                        .and_then(MediaTime::from_secs_f64)
                        .ok_or_else(bad_lines)
                };
                lines.push(CaptionLine {
                    text: text.to_owned(),
                    at: time("at")?,
                    duration: time("length")?,
                });
            }
            let height = f64::from(e.project().settings.height);
            // Canvas heights are at most 8192, so this fits easily.
            #[allow(clippy::cast_possible_truncation)]
            let size = a.opt_num("size")?.unwrap_or((height * 0.052) as f32);
            // Readable on any picture: bold white with a thin dark outline.
            let style = TextStyle {
                font: "System".into(),
                size,
                outline: 0.08,
                shadow: 0.5,
                ..TextStyle::plain("")
            };
            let y = a.opt_num("y")?.unwrap_or(-0.8);
            edit(e, Command::AddCaptions { lines, style, y }, who)
        },
    },
    Tool {
        id: "captions.style",
        title: "Style captions",
        kind: ToolKind::Edit,
        words: &[
            "caption style",
            "subtitle style",
            "caption outline",
            "caption box",
            "caption font",
            "caption position",
        ],
        params: &[
            opt(
                "track",
                "id",
                "the caption track; the newest one if left out",
            ),
            opt("font", "text", "a font installed on this Mac"),
            opt("size", "number", "in canvas pixels"),
            opt("color", "text", "like #ffffff"),
            opt("bold", "bool", "true or false"),
            opt("caps", "bool", "show in capitals"),
            opt(
                "outline",
                "number",
                "thickness, 0 (none) to 0.25 of the text size",
            ),
            opt("outline_color", "text", "like #000000"),
            opt("shadow", "number", "0 (none) to 1"),
            opt(
                "background",
                "text",
                "box colour like #000000aa; #00000000 for none",
            ),
            opt("y", "number", "-1 (bottom) to 1 (top)"),
        ],
        run: |e, a, who| {
            let track = match a.opt_id("track")? {
                Some(t) => t,
                None => e
                    .project()
                    .timeline
                    .overlays
                    .iter()
                    .rev()
                    .find(|t| t.captions)
                    .map(|t| t.id)
                    .ok_or(EditError::NotFound("caption track"))?,
            };
            let command = Command::StyleCaptions {
                track,
                change: text_change(a)?,
                y: a.opt_num("y")?,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "edit.undo",
        title: "Undo",
        kind: ToolKind::Edit,
        words: &["undo", "go back", "revert", "oops"],
        params: &[],
        run: |e, _, _| Ok(json!({ "undone": e.undo()?.label })),
    },
    Tool {
        id: "edit.redo",
        title: "Redo",
        kind: ToolKind::Edit,
        words: &["redo", "again", "put back"],
        params: &[],
        run: |e, _, _| Ok(json!({ "redone": e.redo()?.label })),
    },
    Tool {
        id: "edit.undo_agent",
        title: "Undo everything an AI just did",
        kind: ToolKind::Edit,
        words: &["undo ai", "revert agent", "undo claude", "undo all"],
        params: &[p("name", "text", "the AI tool's name, like Claude Code")],
        run: |e, a, _| {
            let count = e.undo_author(&Author::Agent(a.text("name")?.to_owned()));
            Ok(json!({ "undone": count }))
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

fn colour(a: &Args, name: &'static str) -> Result<Option<Rgba>, ToolError> {
    a.opt_text(name)?
        .map(|c| {
            Rgba::parse(c).ok_or(ToolError::BadArg {
                name,
                expected: "a colour like #ffffff or #000000aa",
            })
        })
        .transpose()
}

/// The text style options shared by text.set and captions.style.
fn text_change(a: &Args) -> Result<TextChange, ToolError> {
    Ok(TextChange {
        font: a.opt_text("font")?.map(str::to_owned),
        size: a.opt_num("size")?,
        color: colour(a, "color")?,
        bold: a.opt_bool("bold")?,
        caps: a.opt_bool("caps")?,
        outline: a.opt_num("outline")?,
        outline_color: colour(a, "outline_color")?,
        shadow: a.opt_num("shadow")?,
        background: colour(a, "background")?,
    })
}

fn bad_lines() -> ToolError {
    ToolError::BadArg {
        name: "lines",
        expected: "a list of {text, at, length} with times in seconds",
    }
}

const BAD_FPS: ToolError = ToolError::BadArg {
    name: "fps",
    expected: "24, 25, 29.97, 30 or 60",
};

#[cfg(test)]
mod tests;
