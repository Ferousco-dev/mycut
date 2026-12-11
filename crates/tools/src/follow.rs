//! Zooms that follow the cursor in a screen recording: where the cursor
//! stays put or clicks, the picture zooms in on it; between those it
//! pans or zooms back out.

use std::path::Path;

use mycut_project::{ClipContent, Command, Ease, EditError, Editor, MediaKind, Prop};
use mycut_time::MediaTime;
use serde::Deserialize;
use serde_json::Value;

use super::{Args, Author, Tool, ToolError, ToolKind, edit, opt, p};

pub(super) const FOLLOW: &[Tool] = &[Tool {
    id: "clip.follow",
    title: "Zoom to follow the cursor",
    kind: ToolKind::Edit,
    words: &[
        "follow the cursor",
        "auto zoom",
        "zoom on clicks",
        "screen recording zoom",
        "focus",
    ],
    params: &[
        p("clip", "id", "a clip from `mycut record`"),
        opt("zoom", "number", "how close, 1.2 to 3; 1.8 if left out"),
    ],
    run: follow,
}];

/// Biggest cursor file read.
const MAX_FILE: u64 = 20 * 1024 * 1024;
/// A spot counts when the cursor stays inside this share of the picture...
const SPOT: f64 = 0.22;
/// ...for this long, or clicks there for at least `CLICK_HOLD`.
const HOLD: f64 = 1.5;
const CLICK_HOLD: f64 = 0.6;
/// How long a zoom or pan takes, in seconds.
const MOVE: f64 = 0.6;

#[derive(Deserialize)]
struct CursorFile {
    /// [seconds, x, y, down], x and y 0 to 1 from the top left.
    points: Vec<[f64; 4]>,
}

/// One cursor sample, in source seconds.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Point {
    pub t: f64,
    pub x: f64,
    pub y: f64,
    pub down: bool,
}

/// A stretch to zoom in on, in source seconds, centred on (x, y).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Focus {
    pub from: f64,
    pub to: f64,
    pub x: f64,
    pub y: f64,
}

/// The stretches where the cursor stays in one spot long enough, or clicks.
pub(crate) fn focuses(points: &[Point]) -> Vec<Focus> {
    let mut out: Vec<Focus> = Vec::new();
    let mut i = 0;
    while i < points.len() {
        let (mut lo_x, mut hi_x, mut lo_y, mut hi_y) =
            (points[i].x, points[i].x, points[i].y, points[i].y);
        let mut clicked = points[i].down;
        let mut j = i + 1;
        while j < points.len() {
            let q = points[j];
            let (nx0, nx1, ny0, ny1) = (lo_x.min(q.x), hi_x.max(q.x), lo_y.min(q.y), hi_y.max(q.y));
            if nx1 - nx0 > SPOT || ny1 - ny0 > SPOT {
                break;
            }
            (lo_x, hi_x, lo_y, hi_y) = (nx0, nx1, ny0, ny1);
            clicked |= q.down;
            j += 1;
        }
        let (from, to) = (points[i].t, points[j - 1].t);
        // Samples come at a steady rate, so the average is where it rested.
        #[allow(clippy::cast_precision_loss)]
        let n = (j - i) as f64;
        let mean_x = points[i..j].iter().map(|q| q.x).sum::<f64>() / n;
        let mean_y = points[i..j].iter().map(|q| q.y).sum::<f64>() / n;
        let long = to - from >= HOLD || (clicked && to - from >= CLICK_HOLD);
        if long {
            let f = Focus {
                from,
                to,
                x: mean_x,
                y: mean_y,
            };
            // Close spots with a short gap become one, so it doesn't bob.
            match out.last_mut() {
                Some(last)
                    if f.from - last.to < MOVE * 2.0
                        && (f.x - last.x).hypot(f.y - last.y) < SPOT / 2.0 =>
                {
                    last.to = f.to;
                }
                _ => out.push(f),
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// Position that puts (cx, cy) in the middle at `zoom`, kept inside the picture.
fn centre(cx: f64, cy: f64, zoom: f64) -> (f64, f64) {
    let room = zoom - 1.0;
    let x = (-2.0 * (cx - 0.5) * zoom).clamp(-room, room);
    let y = (2.0 * (cy - 0.5) * zoom).clamp(-room, room);
    (x, y)
}

/// Keys (source seconds, scale, x, y) that zoom into each focus, pan
/// between close ones and zoom out between far ones, within [start, end].
pub(crate) fn plan(
    focuses: &[Focus],
    zoom: f64,
    start: f64,
    end: f64,
) -> Vec<(f64, f64, f64, f64)> {
    let mut keys: Vec<(f64, f64, f64, f64)> = Vec::new();
    // Still zoomed in from the spot before, so this one pans across.
    let mut panning = false;
    for (n, f) in focuses.iter().enumerate() {
        let (x, y) = centre(f.x, f.y, zoom);
        let arrive = (f.from - MOVE).max(start);
        if !panning {
            keys.push((arrive, 1.0, 0.0, 0.0));
        }
        // A zoom or pan always takes MOVE, even when the spot starts at once.
        let from = keys.last().map_or(arrive, |k| k.0.max(arrive));
        let there = f.from.max(from + MOVE).min(end);
        keys.push((there, zoom, x, y));
        keys.push((f.to.max(there).min(end), zoom, x, y));
        // Zoom back out unless the next spot comes soon: then it pans there.
        panning = focuses
            .get(n + 1)
            .is_some_and(|g| g.from - MOVE - f.to < MOVE);
        if !panning && f.to + MOVE <= end {
            keys.push((f.to + MOVE, 1.0, 0.0, 0.0));
        }
    }
    keys.retain(|k| k.0 >= start && k.0 <= end);
    keys.dedup_by(|b, a| (b.0 - a.0).abs() < 0.01);
    keys
}

fn follow(editor: &mut Editor, args: &Args, who: Author) -> Result<Value, ToolError> {
    let id = args.id("clip")?;
    let zoom = f64::from(args.opt_num("zoom")?.unwrap_or(1.8));
    if !(1.2..=3.0).contains(&zoom) {
        return Err(ToolError::BadArg {
            name: "zoom",
            expected: "a number from 1.2 to 3",
        });
    }
    let project = editor.project();
    let (_, clip) = project
        .timeline
        .find_clip(id)
        .ok_or(ToolError::Edit(EditError::NotFound("clip")))?;
    let ClipContent::Media {
        media,
        kind: MediaKind::Video,
    } = clip.content
    else {
        return Err(ToolError::BadArg {
            name: "clip",
            expected: "a video clip from `mycut record`",
        });
    };
    let path = project
        .media(media)
        .map(|m| Path::new(&m.path).with_extension("cursor.json"));
    let points = path
        .as_deref()
        .and_then(read_points)
        .ok_or(ToolError::BadArg {
            name: "clip",
            expected: "a clip from `mycut record` (its cursor path sits beside the movie)",
        })?;
    let speed = f64::from(clip.speed);
    if speed <= 0.0 {
        return Err(ToolError::BadArg {
            name: "clip",
            expected: "a playing clip, not a freeze frame",
        });
    }
    let start = clip.source_start.as_secs_f64();
    let end = start + clip.source_len().as_secs_f64();
    // Keys are set in timeline time.
    let (placed, ends) = (clip.start.as_secs_f64(), clip.end().as_secs_f64());
    let on_timeline = move |t: f64| (placed + (t - start) / speed).clamp(placed, ends);
    let inside: Vec<Point> = points
        .into_iter()
        .filter(|q| q.t >= start && q.t <= end)
        .collect();
    let keys = plan(&focuses(&inside), zoom, start, end);
    let mut batch = vec![
        Command::ClearKeys {
            clip: id,
            prop: Some(Prop::Scale),
        },
        Command::ClearKeys {
            clip: id,
            prop: Some(Prop::X),
        },
        Command::ClearKeys {
            clip: id,
            prop: Some(Prop::Y),
        },
    ];
    for (t, scale, x, y) in keys {
        let Some(at) = MediaTime::from_secs_f64(on_timeline(t)) else {
            continue;
        };
        #[allow(clippy::cast_possible_truncation)]
        for (prop, value) in [
            (Prop::Scale, scale as f32),
            (Prop::X, x as f32),
            (Prop::Y, y as f32),
        ] {
            batch.push(Command::SetKey {
                clip: id,
                prop,
                at,
                value,
                ease: Ease::InOut,
            });
        }
    }
    edit(editor, Command::Batch(batch), who)
}

fn read_points(path: &Path) -> Option<Vec<Point>> {
    if std::fs::metadata(path).ok()?.len() > MAX_FILE {
        return None;
    }
    let file: CursorFile = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    Some(
        file.points
            .into_iter()
            .filter(|p| p.iter().all(|v| v.is_finite()))
            .map(|[t, x, y, down]| Point {
                t,
                x: x.clamp(0.0, 1.0),
                y: y.clamp(0.0, 1.0),
                down: down > 0.5,
            })
            .collect(),
    )
}
