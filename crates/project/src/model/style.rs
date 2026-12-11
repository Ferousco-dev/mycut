//! Text styles, placement and looks.

use super::Rgba;
use mycut_time::MediaTime;
use serde::{Deserialize, Serialize};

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
    /// When each word of `text` is spoken, in the clip's own time (like
    /// `source_start`), one per word. Empty when unknown, or when the text
    /// was edited to a different number of words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<MediaTime>,
    /// How the words appear as they're spoken.
    #[serde(default, skip_serializing_if = "WordStyle::is_none")]
    pub animate: WordStyle,
    /// Colour of the word being spoken, for karaoke.
    #[serde(default = "yellow")]
    pub highlight: Rgba,
}

/// How caption words appear as they're spoken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WordStyle {
    /// The whole line at once.
    #[default]
    None,
    /// The whole line, with words lighting up as they're said.
    Karaoke,
    /// One word at a time, each popping in.
    Pop,
}

impl WordStyle {
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Karaoke => "karaoke",
            Self::Pop => "pop",
        }
    }
}

/// Most word times one text may hold.
pub const MAX_WORDS: usize = 400;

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
/// Apple's system yellow.
const fn yellow() -> Rgba {
    Rgba([255, 214, 10, 255])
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
            words: Vec::new(),
            animate: WordStyle::None,
            highlight: yellow(),
        }
    }

    /// Word times that match the text: one per word, in order, else none.
    pub fn word_times(&self) -> &[MediaTime] {
        let fits = !self.words.is_empty()
            && self.words.len() == self.text.split_whitespace().count()
            && self.words.windows(2).all(|w| w[0] <= w[1])
            && self.words.first().is_some_and(|t| *t >= MediaTime::ZERO);
        if fits { &self.words } else { &[] }
    }

    /// Size, outline and shadow are in range.
    pub fn is_valid(&self) -> bool {
        self.size.is_finite()
            && self.size > 0.0
            && self.size <= 2000.0
            && (0.0..=MAX_OUTLINE).contains(&self.outline)
            && (0.0..=1.0).contains(&self.shadow)
            && self.words.len() <= MAX_WORDS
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
