use mycut_time::{FrameRate, MediaTime};
use serde::{Deserialize, Serialize};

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
}

impl Timeline {
    fn new(main_id: Id) -> Self {
        Self {
            main: Track::new(main_id, TrackKind::Main),
            overlays: Vec::new(),
            audio: Vec::new(),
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: Id,
    pub content: ClipContent,
    /// Where the clip starts on the timeline.
    pub start: MediaTime,
    /// How long it plays on the timeline.
    pub duration: MediaTime,
    /// Where in the source media it starts playing.
    pub source_start: MediaTime,
    pub volume: f32,
    pub opacity: f32,
    pub transform: Transform,
    /// Colour and effects. Older files have none, which means neutral.
    #[serde(default)]
    pub look: Look,
    /// Fade from black (and silence) at the start, in timeline time.
    #[serde(default)]
    pub fade_in: MediaTime,
    /// Fade to black (and silence) at the end.
    #[serde(default)]
    pub fade_out: MediaTime,
}

impl Clip {
    pub fn end(&self) -> MediaTime {
        self.start + self.duration
    }

    pub fn contains(&self, time: MediaTime) -> bool {
        time > self.start && time < self.end()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClipContent {
    Media { media: Id, kind: MediaKind },
    Text(TextStyle),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    pub text: String,
    pub font: String,
    pub size: f32,
    pub color: Rgba,
    #[serde(default = "yes")]
    pub bold: bool,
    /// Shown in capitals. The words themselves keep their case.
    #[serde(default)]
    pub caps: bool,
    /// Outline thickness as a share of the text size, 0 (none) to 0.25.
    #[serde(default)]
    pub outline: f32,
    #[serde(default = "black")]
    pub outline_color: Rgba,
    /// Drop shadow strength, 0 (none) to 1.
    #[serde(default = "soft_shadow")]
    pub shadow: f32,
    /// A box behind the words. Fully see-through means no box.
    #[serde(default = "clear")]
    pub background: Rgba,
}

const fn yes() -> bool {
    true
}
const fn black() -> Rgba {
    Rgba::BLACK
}
const fn soft_shadow() -> f32 {
    0.6
}
const fn clear() -> Rgba {
    Rgba::CLEAR
}

/// Largest outline, as a share of the text size.
pub const MAX_OUTLINE: f32 = 0.25;

impl TextStyle {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            font: "Satoshi".into(),
            size: 64.0,
            color: Rgba::WHITE,
            bold: true,
            caps: false,
            outline: 0.0,
            outline_color: Rgba::BLACK,
            shadow: soft_shadow(),
            background: Rgba::CLEAR,
        }
    }

    /// Size, outline and shadow are in range.
    pub fn is_valid(&self) -> bool {
        self.size.is_finite()
            && self.size > 0.0
            && self.size <= 2000.0
            && (0.0..=MAX_OUTLINE).contains(&self.outline)
            && (0.0..=1.0).contains(&self.shadow)
    }
}

/// Position is from the canvas centre, in canvas fractions (-1 to 1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotation_deg: f32,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
        }
    }
}

/// How a clip looks. Every field is neutral by default.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// -1 to 1, 0 is unchanged.
    pub brightness: f32,
    /// 0 to 2, 1 is unchanged.
    pub contrast: f32,
    /// 0 to 2, 1 is unchanged. 0 is black and white.
    pub saturation: f32,
    /// -1 (cooler) to 1 (warmer).
    pub warmth: f32,
    /// 0 to 1.
    pub blur: f32,
    /// 0 to 1, darkens the corners.
    pub vignette: f32,
    pub filter: Filter,
    /// A film look from a downloaded colour table, applied first.
    pub film: Option<FilmLook>,
    /// 0 to 1, how much of the film look shows.
    pub film_amount: f32,
}

impl Look {
    pub const NEUTRAL: Self = Self {
        brightness: 0.0,
        contrast: 1.0,
        saturation: 1.0,
        warmth: 0.0,
        blur: 0.0,
        vignette: 0.0,
        filter: Filter::None,
        film: None,
        film_amount: 1.0,
    };

    /// Whether every number is inside its range.
    pub fn is_valid(&self) -> bool {
        let within = |v: f32, lo: f32, hi: f32| v.is_finite() && (lo..=hi).contains(&v);
        within(self.brightness, -1.0, 1.0)
            && within(self.contrast, 0.0, 2.0)
            && within(self.saturation, 0.0, 2.0)
            && within(self.warmth, -1.0, 1.0)
            && within(self.blur, 0.0, 1.0)
            && within(self.vignette, 0.0, 1.0)
            && within(self.film_amount, 0.0, 1.0)
    }
}

impl Default for Look {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

/// Film looks from the CC0 colour tables in scernst13/HaldCLUT-Cube-Files.
/// `MyCut` downloads a table the first time it is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilmLook {
    Ektachrome100Gx,
    Ektachrome100Vs,
    EliteChrome200,
    EliteChrome400,
    EliteColor200,
    EliteColor400,
    Kodachrome64,
    Kodachrome200,
    Portra160,
    Portra160Plus,
    Portra400,
    Portra400Plus,
    Portra800,
    Portra800Plus,
}

impl FilmLook {
    pub const ALL: [Self; 14] = [
        Self::Portra160,
        Self::Portra160Plus,
        Self::Portra400,
        Self::Portra400Plus,
        Self::Portra800,
        Self::Portra800Plus,
        Self::Kodachrome64,
        Self::Kodachrome200,
        Self::Ektachrome100Gx,
        Self::Ektachrome100Vs,
        Self::EliteChrome200,
        Self::EliteChrome400,
        Self::EliteColor200,
        Self::EliteColor400,
    ];

    /// The id tools and files use.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ektachrome100Gx => "ektachrome_100_gx",
            Self::Ektachrome100Vs => "ektachrome_100_vs",
            Self::EliteChrome200 => "elite_chrome_200",
            Self::EliteChrome400 => "elite_chrome_400",
            Self::EliteColor200 => "elite_color_200",
            Self::EliteColor400 => "elite_color_400",
            Self::Kodachrome64 => "kodachrome_64",
            Self::Kodachrome200 => "kodachrome_200",
            Self::Portra160 => "portra_160",
            Self::Portra160Plus => "portra_160_plus",
            Self::Portra400 => "portra_400",
            Self::Portra400Plus => "portra_400_plus",
            Self::Portra800 => "portra_800",
            Self::Portra800Plus => "portra_800_plus",
        }
    }

    /// The table's file name in the source repository.
    pub fn file(self) -> &'static str {
        match self {
            Self::Ektachrome100Gx => "Kodak E-100 GX Ektachrome 100.cube",
            Self::Ektachrome100Vs => "Kodak Ektachrome 100 VS.cube",
            Self::EliteChrome200 => "Kodak Elite Chrome 200.cube",
            Self::EliteChrome400 => "Kodak Elite Chrome 400.cube",
            Self::EliteColor200 => "Kodak Elite Color 200.cube",
            Self::EliteColor400 => "Kodak Elite Color 400.cube",
            Self::Kodachrome64 => "Kodak Kodachrome 64 Generic.cube",
            Self::Kodachrome200 => "Kodak Kodachrome 200.cube",
            Self::Portra160 => "Kodak Portra 160.cube",
            Self::Portra160Plus => "Kodak Portra 160 ++.cube",
            Self::Portra400 => "Kodak Portra 400.cube",
            Self::Portra400Plus => "Kodak Portra 400 ++.cube",
            Self::Portra800 => "Kodak Portra 800.cube",
            Self::Portra800Plus => "Kodak Portra 800 ++.cube",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// A ready-made colour style, applied before the adjustments.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filter {
    #[default]
    None,
    Mono,
    Noir,
    Warm,
    Cool,
    Vivid,
    Fade,
    Chrome,
}

impl Filter {
    pub const ALL: [Self; 8] = [
        Self::None,
        Self::Mono,
        Self::Noir,
        Self::Warm,
        Self::Cool,
        Self::Vivid,
        Self::Fade,
        Self::Chrome,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Mono => "mono",
            Self::Noir => "noir",
            Self::Warm => "warm",
            Self::Cool => "cool",
            Self::Vivid => "vivid",
            Self::Fade => "fade",
            Self::Chrome => "chrome",
        }
    }
}
