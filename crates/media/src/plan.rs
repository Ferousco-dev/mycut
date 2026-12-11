//! The export plan: the project flattened into what the helper draws.
//! Field names here are the contract with `helper/main.swift`.

use mycut_project::{Clip, ClipContent, MediaKind, Project, Prop};
use mycut_time::MediaTime;
use serde::Serialize;

use crate::{Codec, s};

#[derive(Debug, Serialize)]
pub struct Plan {
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub duration: f64,
    pub codec: Codec,
    /// Bottom first: the main track, then overlays.
    pub layers: Vec<Layer>,
    pub audio: Vec<Sound>,
    /// Target loudness in LUFS, or none to leave the mix as it is.
    pub loudness: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Layer {
    pub clips: Vec<Item>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    /// `video`, `image` or `text`.
    pub kind: &'static str,
    pub path: Option<String>,
    pub at: f64,
    pub from: f64,
    pub length: f64,
    /// Footage seconds per timeline second; 0 holds the frame at `from`.
    pub speed: f64,
    pub opacity: f64,
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub rotation: f64,
    pub fade_in: f64,
    pub fade_out: f64,
    pub look: Look,
    pub text: Option<TextSpec>,
    /// Keyframed movement, one entry per frame, when the clip has keys.
    pub motion: Option<Motion>,
    /// Transition from the clip before, centred on this clip's start.
    pub trans_in: Option<Trans>,
    /// Transition into the clip after, centred on this clip's end.
    pub trans_out: Option<Trans>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Trans {
    pub kind: &'static str,
    /// Seconds, half before the cut and half after.
    pub length: f64,
}

/// Joins neighbouring main-track items that have a transition between them.
/// The length never runs past the middle of either clip.
pub(crate) fn link_transitions(clips: &[Clip], items: &mut [Option<Item>]) {
    for i in 1..clips.len().min(items.len()) {
        let Some(t) = clips[i].transition else {
            continue;
        };
        let room = clips[i - 1].duration.min(clips[i].duration);
        let trans = Trans {
            kind: t.kind.name(),
            length: s(t.length.min(room)),
        };
        if let (Some(_), Some(_)) = (&items[i - 1], &items[i]) {
            if let Some(a) = items[i - 1].as_mut() {
                a.trans_out = Some(trans);
            }
            if let Some(b) = items[i].as_mut() {
                b.trans_in = Some(trans);
            }
        }
    }
}

/// Position, size, turn and opacity worked out for every frame of a clip,
/// so the helper never needs the easing maths.
#[derive(Debug, Clone, Serialize)]
pub struct Motion {
    /// Frames per second of the samples.
    pub fps: f64,
    /// `[x, y, scale, rotation, opacity]` per frame from the clip's start.
    pub frames: Vec<[f32; 5]>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Look {
    pub brightness: f64,
    pub contrast: f64,
    pub saturation: f64,
    pub warmth: f64,
    pub blur: f64,
    pub vignette: f64,
    pub filter: &'static str,
    /// Path to the film look's colour table, if it has one.
    pub film: Option<String>,
    pub film_amount: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TextSpec {
    pub text: String,
    pub font: String,
    pub size: f64,
    /// Red, green, blue, alpha, each 0 to 1.
    pub color: [f64; 4],
    pub bold: bool,
    pub caps: bool,
    /// Share of the text size.
    pub outline: f64,
    pub outline_color: [f64; 4],
    pub shadow: f64,
    /// Alpha 0 means no box.
    pub background: [f64; 4],
    /// Characters to colour with `highlight`: start and length in UTF-16
    /// units, the way the helper counts them.
    pub mark: Option<[usize; 2]>,
    pub highlight: Option<[f64; 4]>,
}

#[derive(Debug, Serialize)]
pub struct Sound {
    pub path: String,
    pub at: f64,
    pub from: f64,
    pub length: f64,
    /// Footage seconds per timeline second.
    pub speed: f64,
    pub volume: f64,
    pub fade_in: f64,
    pub fade_out: f64,
    /// `[time, volume]` points every 50 ms when the volume is keyframed;
    /// fades are already in them.
    pub envelope: Vec<[f64; 2]>,
}

/// Longest clip, in frames, that gets per-frame motion (an hour at 60 fps).
const MAX_MOTION_FRAMES: usize = 216_000;

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn motion(project: &Project, c: &Clip) -> Option<Motion> {
    let k = &c.keys;
    if [Prop::X, Prop::Y, Prop::Scale, Prop::Rotation, Prop::Opacity]
        .iter()
        .all(|&p| k.get(p).is_empty())
    {
        return None;
    }
    let fps = project.settings.frame_rate.as_f64();
    let count = ((s(c.duration) * fps).ceil() as usize + 1).min(MAX_MOTION_FRAMES);
    let at = |p: Prop, base: f32, t: MediaTime| k.value(p, t).unwrap_or(base);
    let frames = (0..count)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let offset = MediaTime::from_secs_f64(i as f64 / fps).unwrap_or(MediaTime::ZERO);
            let t = c.source_at(c.start + offset);
            [
                at(Prop::X, c.transform.x, t),
                at(Prop::Y, c.transform.y, t),
                at(Prop::Scale, c.transform.scale, t).max(0.0001),
                at(Prop::Rotation, c.transform.rotation_deg, t),
                at(Prop::Opacity, c.opacity, t).clamp(0.0, 1.0),
            ]
        })
        .collect();
    Some(Motion { fps, frames })
}

/// Volume points every 50 ms, fades included, for a clip with volume keys.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn envelope(c: &Clip) -> Vec<[f64; 2]> {
    if c.keys.volume.is_empty() {
        return Vec::new();
    }
    let step = 0.05;
    let len = s(c.duration);
    let (fin, fout) = (s(c.fade_in), s(c.fade_out));
    let count = (len / step).ceil() as usize;
    (0..=count)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let local = (i as f64 * step).min(len);
            let t =
                c.source_at(c.start + MediaTime::from_secs_f64(local).unwrap_or(MediaTime::ZERO));
            let mut v = f64::from(c.keys.value(Prop::Volume, t).unwrap_or(c.volume));
            if fin > 0.0 && local < fin {
                v *= local / fin;
            }
            if fout > 0.0 && len - local < fout {
                v *= (len - local) / fout;
            }
            [s(c.start) + local, v]
        })
        .collect()
}

pub(crate) fn item(project: &Project, c: &Clip) -> Option<Item> {
    let (kind, path, text) = match &c.content {
        ClipContent::Media { media, kind } => {
            let asset = project.media(*media)?;
            let kind = match kind {
                MediaKind::Video => "video",
                MediaKind::Image => "image",
                MediaKind::Audio => return None,
            };
            (kind, Some(asset.path.clone()), None)
        }
        ClipContent::Text(style) => {
            let spec = TextSpec {
                text: style.text.clone(),
                font: style.font.clone(),
                size: f64::from(style.size),
                color: unit(style.color),
                bold: style.bold,
                caps: style.caps,
                outline: f64::from(style.outline),
                outline_color: unit(style.outline_color),
                shadow: f64::from(style.shadow),
                background: unit(style.background),
                mark: None,
                highlight: None,
            };
            ("text", None, Some(spec))
        }
    };
    let look = c.look;
    Some(Item {
        kind,
        path,
        at: s(c.start),
        from: s(c.source_start),
        length: s(c.duration),
        speed: f64::from(c.speed),
        opacity: f64::from(c.opacity),
        x: f64::from(c.transform.x),
        y: f64::from(c.transform.y),
        scale: f64::from(c.transform.scale),
        rotation: f64::from(c.transform.rotation_deg),
        fade_in: s(c.fade_in),
        fade_out: s(c.fade_out),
        look: Look {
            brightness: f64::from(look.brightness),
            contrast: f64::from(look.contrast),
            saturation: f64::from(look.saturation),
            warmth: f64::from(look.warmth),
            blur: f64::from(look.blur),
            vignette: f64::from(look.vignette),
            filter: look.filter.name(),
            film: look
                .film
                .and_then(|f| crate::film_path(f).ok())
                .map(|p| p.display().to_string()),
            film_amount: f64::from(look.film_amount),
        },
        text,
        motion: motion(project, c),
        trans_in: None,
        trans_out: None,
    })
}

pub(crate) fn unit(colour: mycut_project::Rgba) -> [f64; 4] {
    colour.0.map(|v| f64::from(v) / 255.0)
}
