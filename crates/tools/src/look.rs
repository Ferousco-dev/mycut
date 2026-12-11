//! How clips and tracks look and sound: volume, place, looks, fades and dips.

use super::{Tool, ToolError, ToolKind, edit, opt, p};
use mycut_project::{Command, EditError, FilmLook, Filter, Look, Transform};
use mycut_time::MediaTime;

/// Clip and track appearance, looks, fades and dips.
pub(super) const LOOK: &[Tool] = &[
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
];
