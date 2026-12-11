//! Detached sound, J and L cuts, markers, ducking and removing time.

use super::{Args, Tool, ToolError, ToolKind, edit, opt, p};
use mycut_project::{Author, Command, Ease, EditError, Editor, Prop};
use mycut_time::MediaTime;
use serde_json::Value;

/// Detached sound, J and L cuts, markers, ducking and removing time.
pub(super) const SOUND: &[Tool] = &[
    Tool {
        id: "clip.detach_audio",
        title: "Detach sound",
        kind: ToolKind::Edit,
        words: &[
            "detach audio",
            "split audio",
            "separate sound",
            "extract audio",
        ],
        params: &[p("clip", "id", "a video clip")],
        run: |e, a, who| {
            edit(
                e,
                Command::DetachAudio {
                    clip: a.id("clip")?,
                },
                who,
            )
        },
    },
    Tool {
        id: "cut.split",
        title: "J or L cut",
        kind: ToolKind::Edit,
        words: &[
            "j cut",
            "l cut",
            "split edit",
            "sound leads",
            "sound carries over",
            "hear it before",
        ],
        params: &[
            p("clip", "id", "the main-track clip after the cut"),
            p(
                "kind",
                "choice",
                "j (its sound starts early) or l (the clip before keeps sounding)",
            ),
            opt(
                "length",
                "time",
                "how far the sound crosses the cut; 1 s if left out",
            ),
        ],
        run: |e, a, who| {
            let command = Command::SplitCut {
                clip: a.id("clip")?,
                early: a.choice("kind", &["j", "l"])? == "j",
                length: a.opt_time("length")?.unwrap_or(MediaTime::from_secs(1)),
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "marker.add",
        title: "Add marker",
        kind: ToolKind::Edit,
        words: &[
            "marker",
            "mark this",
            "note",
            "bookmark",
            "remember this moment",
        ],
        params: &[
            p("at", "time", "timeline time"),
            opt("note", "text", "what to remember here"),
        ],
        run: |e, a, who| {
            let command = Command::AddMarker {
                at: a.time("at")?,
                note: a.opt_text("note")?.unwrap_or_default().to_owned(),
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "marker.set",
        title: "Change marker",
        kind: ToolKind::Edit,
        words: &["move marker", "edit marker note"],
        params: &[
            p("marker", "id", "the marker"),
            opt("at", "time", "new time"),
            opt("note", "text", "new note"),
        ],
        run: |e, a, who| {
            let command = Command::SetMarker {
                marker: a.id("marker")?,
                at: a.opt_time("at")?,
                note: a.opt_text("note")?.map(str::to_owned),
            };
            edit(e, command, who)
        },
    },
    Tool {
        id: "marker.remove",
        title: "Remove marker",
        kind: ToolKind::Edit,
        words: &["delete marker", "remove marker"],
        params: &[p("marker", "id", "the marker")],
        run: |e, a, who| {
            edit(
                e,
                Command::RemoveMarker {
                    marker: a.id("marker")?,
                },
                who,
            )
        },
    },
    Tool {
        id: "audio.duck",
        title: "Duck under speech",
        kind: ToolKind::Edit,
        words: &[
            "duck",
            "ducking",
            "dip under speech",
            "quieter while talking",
            "sidechain",
        ],
        params: &[
            p("clips", "ids", "the music or sound clips to lower"),
            p(
                "ranges",
                "ranges",
                "when someone talks; `mycut duck` finds them and runs this",
            ),
            opt(
                "amount",
                "number",
                "how much lower, in dB, -40 to -3; -12 if left out",
            ),
            opt("fade", "time", "how long the dip takes; 0.3 s if left out"),
        ],
        run: duck,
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
];

/// Volume keyframes that dip each clip while someone talks, replacing any
/// volume keys it had.
fn duck(editor: &mut Editor, args: &Args, who: Author) -> Result<Value, ToolError> {
    let clips = args.ids("clips")?;
    let talk = args.ranges("ranges")?;
    let amount = args.opt_num("amount")?.unwrap_or(-12.0);
    if !(-40.0..=-3.0).contains(&amount) {
        return Err(ToolError::BadArg {
            name: "amount",
            expected: "a number from -40 to -3",
        });
    }
    let fade = args
        .opt_time("fade")?
        .unwrap_or(MediaTime::from_millis(300));
    if fade <= MediaTime::ZERO || fade > MediaTime::from_secs(3) {
        return Err(ToolError::BadArg {
            name: "fade",
            expected: "a time up to 3 s",
        });
    }
    // Join talk with short gaps between, so the music doesn't bob up and down.
    let mut spans: Vec<(MediaTime, MediaTime)> = Vec::new();
    for (start, end) in talk {
        match spans.last_mut() {
            Some(last) if start - last.1 < fade + fade + MediaTime::from_millis(400) => {
                last.1 = last.1.max(end);
            }
            _ => spans.push((start, end)),
        }
    }
    let dip = 10f32.powf(amount / 20.0);
    let mut batch = Vec::new();
    for id in clips {
        let (_, clip) = editor
            .project()
            .timeline
            .find_clip(id)
            .ok_or(ToolError::Edit(EditError::NotFound("clip")))?;
        let (from, to, base) = (clip.start, clip.end(), clip.volume);
        batch.push(Command::ClearKeys {
            clip: id,
            prop: Some(Prop::Volume),
        });
        let mut keys: Vec<(MediaTime, f32, Ease)> = Vec::new();
        for &(start, end) in &spans {
            if end <= from || start >= to {
                continue;
            }
            let inside = |t: MediaTime| t.clamp_to(from, to);
            keys.push((inside(start - fade), base, Ease::InOut));
            keys.push((inside(start), base * dip, Ease::Linear));
            keys.push((inside(end), base * dip, Ease::InOut));
            keys.push((inside(end + fade), base, Ease::Linear));
        }
        // Keys that land on the same time (at a clip edge) keep the last one.
        keys.dedup_by(|later, earlier| {
            later.0 == earlier.0 && {
                *earlier = *later;
                true
            }
        });
        batch.extend(keys.into_iter().map(|(at, value, ease)| Command::SetKey {
            clip: id,
            prop: Prop::Volume,
            at,
            value,
            ease,
        }));
    }
    edit(editor, Command::Batch(batch), who)
}
