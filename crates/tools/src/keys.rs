//! Keyframes and ready-made animations.

use super::{Args, Tool, ToolError, ToolKind, edit, opt, p};
use mycut_project::{Author, Command, Ease, EditError, Editor, Prop};
use mycut_time::MediaTime;
use serde_json::Value;

/// Keyframes and ready-made animations.
pub(super) const KEYS: &[Tool] = &[
    Tool {
        id: "key.set",
        title: "Add keyframe",
        kind: ToolKind::Edit,
        words: &[
            "keyframe",
            "animate",
            "animation",
            "zoom over time",
            "move over time",
        ],
        params: &[
            p("clip", "id", "the clip to animate"),
            p("prop", "choice", "x, y, scale, rotation, opacity or volume"),
            p(
                "at",
                "time",
                "timeline time of the keyframe, inside the clip",
            ),
            p("value", "number", "the setting's value at that time"),
            opt(
                "ease",
                "choice",
                "curve to the next key: linear, in, out, in_out, pop or hold",
            ),
        ],
        run: |e, a, who| {
            let command = Command::SetKey {
                clip: a.id("clip")?,
                prop: prop(a)?,
                at: a.time("at")?,
                value: a.opt_num("value")?.ok_or(ToolError::MissingArg("value"))?,
                ease: ease(a)?.unwrap_or_default(),
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "key.remove",
        title: "Remove keyframe",
        kind: ToolKind::Edit,
        words: &["delete keyframe", "remove keyframe"],
        params: &[
            p("clip", "id", "the clip"),
            p("prop", "choice", "x, y, scale, rotation, opacity or volume"),
            p("at", "time", "timeline time of the keyframe"),
        ],
        run: |e, a, who| {
            let command = Command::RemoveKey {
                clip: a.id("clip")?,
                prop: prop(a)?,
                at: a.time("at")?,
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "key.clear",
        title: "Clear keyframes",
        kind: ToolKind::Edit,
        words: &["clear keyframes", "stop animation", "remove animation"],
        params: &[
            p("clip", "id", "the clip"),
            opt("prop", "choice", "one setting; all of them if left out"),
        ],
        run: |e, a, who| {
            let prop = match a.raw("prop") {
                Some(_) => Some(prop(a)?),
                None => None,
            };
            edit(
                e,
                Command::ClearKeys {
                    clip: a.id("clip")?,
                    prop,
                },
                who,
            )
        },
    },
    Tool {
        id: "clip.animate",
        title: "Animate clip",
        kind: ToolKind::Edit,
        words: &[
            "pop in",
            "slide in",
            "zoom in",
            "fade in",
            "push in",
            "ken burns",
            "entrance",
            "exit",
            "intro animation",
        ],
        params: &[
            p("clip", "id", "the clip"),
            opt(
                "in",
                "choice",
                "how it arrives: fade, pop, zoom, slide_left, slide_right, slide_up or slide_down",
            ),
            opt("out", "choice", "how it leaves: the same choices"),
            opt(
                "over",
                "choice",
                "across the whole clip: push_in or pull_out",
            ),
            opt(
                "length",
                "time",
                "how long each arrival and exit takes; 0.4 s if left out",
            ),
        ],
        run: animate,
    },
];

const PROPS: [&str; 6] = ["x", "y", "scale", "rotation", "opacity", "volume"];
const EASES: [&str; 6] = ["linear", "in", "out", "in_out", "pop", "hold"];
const MOVES: [&str; 7] = [
    "fade",
    "pop",
    "zoom",
    "slide_left",
    "slide_right",
    "slide_up",
    "slide_down",
];

fn prop(a: &Args) -> Result<Prop, ToolError> {
    let name = a.choice("prop", &PROPS)?;
    Prop::from_name(name).ok_or(ToolError::MissingArg("prop"))
}

fn ease(a: &Args) -> Result<Option<Ease>, ToolError> {
    Ok(a.opt_choice("ease", &EASES)?.and_then(Ease::from_name))
}

/// Ready-made keyframes: arrivals, exits and slow pushes, built from the
/// clip's own position, size and opacity so they end where the clip sits.
fn animate(editor: &mut Editor, args: &Args, who: Author) -> Result<Value, ToolError> {
    let id = args.id("clip")?;
    let arrive = args.opt_choice("in", &MOVES)?;
    let leave = args.opt_choice("out", &MOVES)?;
    let over = args.opt_choice("over", &["push_in", "pull_out"])?;
    if arrive.is_none() && leave.is_none() && over.is_none() {
        return Err(ToolError::BadArg {
            name: "in",
            expected: "at least one of in, out or over",
        });
    }
    let (_, clip) = editor
        .project()
        .timeline
        .find_clip(id)
        .ok_or(ToolError::Edit(EditError::NotFound("clip")))?;
    let (start, end) = (clip.start, clip.end());
    let len = args
        .opt_time("length")?
        .unwrap_or(MediaTime::from_millis(400))
        .min(MediaTime::from_ticks(clip.duration.ticks() / 2));
    let base = |p: Prop| match p {
        Prop::X => clip.transform.x,
        Prop::Y => clip.transform.y,
        Prop::Scale => clip.transform.scale,
        Prop::Rotation => clip.transform.rotation_deg,
        Prop::Opacity => clip.opacity,
        Prop::Volume => clip.volume,
    };
    let mut keys: Vec<(Prop, MediaTime, f32, Ease)> = Vec::new();
    // (setting, value away from the clip's place) for each move.
    let away = |m: &str| -> Vec<(Prop, f32)> {
        match m {
            "fade" => vec![(Prop::Opacity, 0.0)],
            "pop" => vec![(Prop::Scale, base(Prop::Scale) * 0.3), (Prop::Opacity, 0.0)],
            "zoom" => vec![(Prop::Scale, base(Prop::Scale) * 1.4), (Prop::Opacity, 0.0)],
            "slide_left" => vec![(Prop::X, base(Prop::X) + 2.2)],
            "slide_right" => vec![(Prop::X, base(Prop::X) - 2.2)],
            "slide_up" => vec![(Prop::Y, base(Prop::Y) - 2.2)],
            _ => vec![(Prop::Y, base(Prop::Y) + 2.2)],
        }
    };
    if let Some(m) = arrive {
        let curve = if m == "pop" { Ease::Pop } else { Ease::Out };
        for (p, v) in away(m) {
            let curve = if p == Prop::Opacity { Ease::Out } else { curve };
            keys.push((p, start, v, curve));
            keys.push((p, start + len, base(p), Ease::Linear));
        }
    }
    if let Some(m) = leave {
        for (p, v) in away(m) {
            keys.push((p, end - len, base(p), Ease::In));
            keys.push((p, end, v, Ease::Linear));
        }
    }
    if let Some(m) = over {
        let (from, to) = if m == "push_in" {
            (1.0, 1.15)
        } else {
            (1.15, 1.0)
        };
        let s = base(Prop::Scale);
        // Start after an arrival and stop before an exit that also scales,
        // so the push doesn't wipe out the pop.
        let scales = |m: Option<&str>| m.is_some_and(|m| m == "pop" || m == "zoom");
        let push_from = if scales(arrive) { start + len } else { start };
        let push_to = if scales(leave) { end - len } else { end };
        keys.retain(|k| !(k.0 == Prop::Scale && (k.1 == push_from || k.1 == push_to)));
        keys.push((Prop::Scale, push_from, s * from, Ease::InOut));
        keys.push((Prop::Scale, push_to, s * to, Ease::Linear));
    }
    let batch = keys
        .into_iter()
        .map(|(prop, at, value, ease)| Command::SetKey {
            clip: id,
            prop,
            at,
            value,
            ease,
        })
        .collect();
    edit(editor, Command::Batch(batch), who)
}
