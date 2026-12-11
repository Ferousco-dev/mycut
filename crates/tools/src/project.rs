//! Project info, settings and undo.

use super::{Tool, ToolError, ToolKind, edit, opt, p};
use mycut_project::{Author, Command};
use mycut_time::FrameRate;
use serde_json::json;

/// Looking at the project and its history.
pub(super) const INFO: &[Tool] = &[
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
];

/// Project settings.
pub(super) const SETTINGS: &[Tool] = &[Tool {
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
}];

/// Undo and redo.
pub(super) const HISTORY: &[Tool] = &[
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

const BAD_FPS: ToolError = ToolError::BadArg {
    name: "fps",
    expected: "24, 25, 29.97, 30 or 60",
};
