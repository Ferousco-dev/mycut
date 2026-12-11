mod clip;
mod style;

pub use clip::{
    Clip, ClipContent, MAX_TRANSITION, ROUNDING, SPEED_RANGE, Transition, TransitionKind,
};
use mycut_time::{FrameRate, MediaTime};
use serde::{Deserialize, Serialize};
pub use style::{FilmLook, Filter, Look, MAX_OUTLINE, MAX_WORDS, TextStyle, Transform, WordStyle};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Id(pub u64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub settings: Settings,
    pub media: Vec<MediaAsset>,
    pub timeline: Timeline,
    pub(crate) next_id: u64,
}

impl Project {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            media: Vec::new(),
            timeline: Timeline::new(Id(1)),
            next_id: 2,
        }
    }

    pub(crate) fn new_id(&mut self) -> Id {
        let id = Id(self.next_id);
        self.next_id += 1;
        id
    }

    pub fn media(&self, id: Id) -> Option<&MediaAsset> {
        self.media.iter().find(|m| m.id == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub width: u32,
    pub height: u32,
    pub frame_rate: FrameRate,
    pub background: Background,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            frame_rate: FrameRate::FPS_30,
            background: Background::Color(Rgba::BLACK),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    Color(Rgba),
    Blur,
}

/// Saved as `"#rrggbbaa"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    pub const BLACK: Self = Self([0, 0, 0, 255]);
    pub const WHITE: Self = Self([255, 255, 255, 255]);
    pub const CLEAR: Self = Self([0, 0, 0, 0]);

    /// Reads `#rgb`, `#rrggbb` or `#rrggbbaa`.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        if !hex.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        match hex.len() {
            3 => {
                let mut out = [255; 4];
                for (i, c) in hex.chars().enumerate() {
                    let v = u8::try_from(c.to_digit(16)?).ok()?;
                    out[i] = v * 17;
                }
                Some(Self(out))
            }
            6 => Some(Self([byte(0)?, byte(2)?, byte(4)?, 255])),
            8 => Some(Self([byte(0)?, byte(2)?, byte(4)?, byte(6)?])),
            _ => None,
        }
    }
}

impl From<Rgba> for String {
    fn from(colour: Rgba) -> Self {
        let [red, green, blue, alpha] = colour.0;
        format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}")
    }
}

impl TryFrom<String> for Rgba {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text).ok_or("colour must look like #rrggbb or #rrggbbaa")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Video,
    Audio,
    Image,
}

impl MediaKind {
    /// Whether a clip of this kind can play a file of kind `file`. A sound
    /// clip can play a video's sound (detached audio).
    pub fn plays(self, file: Self) -> bool {
        self == file || (self == Self::Audio && file == Self::Video)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MediaAsset {
    pub id: Id,
    pub path: String,
    pub kind: MediaKind,
    /// `None` for still images, which can be any length on the timeline.
    pub duration: Option<MediaTime>,
    /// Who made it and under which licence, for media found online.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit: Option<Credit>,
}

/// Longest text accepted in a credit field.
pub const MAX_CREDIT_CHARS: usize = 600;

/// What the licence asks us to say when we use someone's work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credit {
    pub title: String,
    pub creator: String,
    /// Short licence name, like "CC BY 4.0".
    pub license: String,
    /// Where the work lives online.
    pub url: String,
    /// The full credit line, ready to paste under a video.
    pub line: String,
}

impl Credit {
    pub fn is_valid(&self) -> bool {
        [
            &self.title,
            &self.creator,
            &self.license,
            &self.url,
            &self.line,
        ]
        .iter()
        .all(|f| f.chars().count() <= MAX_CREDIT_CHARS)
            && !self.license.trim().is_empty()
            && !self.line.trim().is_empty()
    }
}

/// CapCut-style timeline: one main track for the story, overlay tracks
/// above it (text, picture in picture, stickers), audio tracks below.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    pub main: Track,
    pub overlays: Vec<Track>,
    pub audio: Vec<Track>,
    /// Notes pinned to moments, in time order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
}

/// A note pinned to a moment on the timeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub id: Id,
    pub at: MediaTime,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// Longest marker note, in characters.
pub const MAX_NOTE_CHARS: usize = 500;
/// Most markers on one timeline.
pub const MAX_MARKERS: usize = 2000;

impl Timeline {
    fn new(main_id: Id) -> Self {
        Self {
            main: Track::new(main_id, TrackKind::Main),
            overlays: Vec::new(),
            audio: Vec::new(),
            markers: Vec::new(),
        }
    }

    pub fn tracks(&self) -> impl Iterator<Item = &Track> {
        std::iter::once(&self.main)
            .chain(&self.overlays)
            .chain(&self.audio)
    }

    pub fn track(&self, id: Id) -> Option<&Track> {
        self.tracks().find(|t| t.id == id)
    }

    pub(crate) fn track_mut(&mut self, id: Id) -> Option<&mut Track> {
        std::iter::once(&mut self.main)
            .chain(&mut self.overlays)
            .chain(&mut self.audio)
            .find(|t| t.id == id)
    }

    /// The track holding this clip, and the clip.
    pub fn find_clip(&self, id: Id) -> Option<(&Track, &Clip)> {
        self.tracks()
            .find_map(|t| t.clips.iter().find(|c| c.id == id).map(|c| (t, c)))
    }

    pub fn duration(&self) -> MediaTime {
        self.tracks()
            .filter_map(|t| t.clips.last().map(Clip::end))
            .max()
            .unwrap_or(MediaTime::ZERO)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    /// Clips sit end to end with no gaps, like the main track in `CapCut`.
    Main,
    Overlay,
    Audio,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
// Four independent switches people flip in the timeline, saved as they are.
#[allow(clippy::struct_excessive_bools)]
pub struct Track {
    pub id: Id,
    pub kind: TrackKind,
    pub muted: bool,
    pub hidden: bool,
    pub locked: bool,
    /// Made by automatic captions: the Captions page styles it as a whole.
    #[serde(default)]
    pub captions: bool,
    /// Always sorted by start time, never overlapping.
    pub clips: Vec<Clip>,
}

impl Track {
    pub(crate) fn new(id: Id, kind: TrackKind) -> Self {
        Self {
            id,
            kind,
            muted: false,
            hidden: false,
            locked: false,
            captions: false,
            clips: Vec::new(),
        }
    }

    pub fn accepts(&self, content: &ClipContent) -> bool {
        match (self.kind, content) {
            (TrackKind::Audio, ClipContent::Media { kind, .. }) => *kind == MediaKind::Audio,
            (_, ClipContent::Media { kind, .. }) => *kind != MediaKind::Audio,
            (TrackKind::Overlay, ClipContent::Text(_)) => true,
            (TrackKind::Main | TrackKind::Audio, ClipContent::Text(_)) => false,
        }
    }
}
