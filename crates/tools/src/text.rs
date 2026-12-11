//! Text and captions.

use super::{Args, Tool, ToolError, ToolKind, edit, opt, p};
use mycut_project::{CaptionLine, Command, EditError, Rgba, TextChange, TextStyle, WordStyle};
use mycut_time::MediaTime;
use serde_json::Value;

/// Changing text clips.
pub(super) const TEXT: &[Tool] = &[Tool {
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
}];

/// Adding and styling captions.
pub(super) const CAPTIONS: &[Tool] = &[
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
                "[{text, at, length, words}] with times in seconds; words (optional) is when each word starts, from the line's start; `mycut captions` makes these from speech",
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
                let words = match item.get("words") {
                    None | Some(Value::Null) => Vec::new(),
                    Some(Value::Array(ws)) => ws
                        .iter()
                        .map(|w| {
                            w.as_f64()
                                .and_then(MediaTime::from_secs_f64)
                                .ok_or_else(bad_lines)
                        })
                        .collect::<Result<_, _>>()?,
                    Some(_) => return Err(bad_lines()),
                };
                lines.push(CaptionLine {
                    text: text.to_owned(),
                    at: time("at")?,
                    duration: time("length")?,
                    words,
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
            "karaoke",
            "word by word",
            "word pop",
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
            opt(
                "animate",
                "none|karaoke|pop",
                "karaoke lights words up as they're said; pop shows one word at a time",
            ),
            opt(
                "highlight",
                "text",
                "colour of the spoken word, like #ffd60a",
            ),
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
];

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
        animate: match a.opt_choice("animate", &["none", "karaoke", "pop"])? {
            Some("karaoke") => Some(WordStyle::Karaoke),
            Some("pop") => Some(WordStyle::Pop),
            Some(_) => Some(WordStyle::None),
            None => None,
        },
        highlight: colour(a, "highlight")?,
    })
}

fn bad_lines() -> ToolError {
    ToolError::BadArg {
        name: "lines",
        expected: "a list of {text, at, length} with times in seconds",
    }
}
