//! The export plan: the project flattened into what the helper draws.
//! Field names here are the contract with `helper/main.swift`.

use mycut_project::{Clip, ClipContent, MediaKind, Project};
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
}

#[derive(Debug, Serialize)]
pub struct Layer {
    pub clips: Vec<Item>,
}

#[derive(Debug, Serialize)]
pub struct Item {
    /// `video`, `image` or `text`.
    pub kind: &'static str,
    pub path: Option<String>,
    pub at: f64,
    pub from: f64,
    pub length: f64,
    pub opacity: f64,
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub rotation: f64,
    pub fade_in: f64,
    pub fade_out: f64,
    pub look: Look,
    pub text: Option<TextSpec>,
}

#[derive(Debug, Serialize)]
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

#[derive(Debug, Serialize)]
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
}

#[derive(Debug, Serialize)]
pub struct Sound {
    pub path: String,
    pub at: f64,
    pub from: f64,
    pub length: f64,
    pub volume: f64,
    pub fade_in: f64,
    pub fade_out: f64,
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
    })
}

fn unit(colour: mycut_project::Rgba) -> [f64; 4] {
    colour.0.map(|v| f64::from(v) / 255.0)
}
