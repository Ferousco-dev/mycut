//! Speed, freeze frames, reversing and transitions.

use super::{Tool, ToolError, ToolKind, edit, opt, p};
use mycut_project::{Command, Transition, TransitionKind};
use mycut_time::MediaTime;

/// Speed, freeze frames, reversing and transitions.
pub(super) const TIMING: &[Tool] = &[
    Tool {
        id: "clip.speed",
        title: "Change speed",
        kind: ToolKind::Edit,
        words: &[
            "speed up",
            "slow down",
            "slow motion",
            "fast forward",
            "speed ramp",
            "timelapse",
        ],
        params: &[
            p("clip", "id", "a video or sound clip"),
            p(
                "speed",
                "number",
                "0.1 to 10; 2 is double speed, 0.5 is half",
            ),
            opt(
                "to",
                "number",
                "ramp smoothly to this speed by the clip's end",
            ),
        ],
        run: |e, a, who| {
            let command = Command::SetSpeed {
                clip: a.id("clip")?,
                speed: a.opt_num("speed")?.ok_or(ToolError::MissingArg("speed"))?,
                to: a.opt_num("to")?,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "clip.freeze",
        title: "Freeze frame",
        kind: ToolKind::Edit,
        words: &["freeze frame", "hold frame", "pause the picture", "still"],
        params: &[
            p("clip", "id", "a video clip"),
            p("at", "time", "timeline time of the frame to hold"),
            opt("length", "time", "how long to hold it; 2 s if left out"),
        ],
        run: |e, a, who| {
            let command = Command::Freeze {
                clip: a.id("clip")?,
                at: a.time("at")?,
                length: a.opt_time("length")?.unwrap_or(MediaTime::from_secs(2)),
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "clip.use_reversed",
        title: "Reverse clip",
        kind: ToolKind::Edit,
        words: &["reverse", "play backwards", "rewind"],
        params: &[
            p("clip", "id", "a video clip"),
            p(
                "path",
                "text",
                "the reversed copy; `mycut reverse <file> <clip>` makes it and runs this",
            ),
            p("length", "time", "the copy's length"),
        ],
        run: |e, a, who| {
            let command = Command::Reverse {
                clip: a.id("clip")?,
                path: a.text("path")?.to_owned(),
                duration: a.time("length")?,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "clip.transition",
        title: "Add transition",
        kind: ToolKind::Edit,
        words: &[
            "transition",
            "crossfade",
            "dissolve",
            "dip to black",
            "wipe",
            "slide",
            "push",
            "smooth cut",
        ],
        params: &[
            p("clip", "id", "the main-track clip after the cut"),
            p(
                "kind",
                "choice",
                "dissolve, dip_black, dip_white, slide_left, slide_right, push_left, push_right, zoom, wipe_left, wipe_right or none",
            ),
            opt(
                "length",
                "time",
                "how long, centred on the cut; 0.5 s if left out",
            ),
        ],
        run: |e, a, who| {
            let mut kinds: Vec<&'static str> =
                TransitionKind::ALL.iter().map(|k| k.name()).collect();
            kinds.push("none");
            let name = a.choice("kind", &kinds)?;
            let transition =
                TransitionKind::from_name(name).map(|kind| -> Result<Transition, ToolError> {
                    Ok(Transition {
                        kind,
                        length: a.opt_time("length")?.unwrap_or(MediaTime::from_millis(500)),
                    })
                });
            let command = Command::SetTransition {
                clip: a.id("clip")?,
                transition: transition.transpose()?,
            };
            edit(e, command, who)
        },
    },
];
