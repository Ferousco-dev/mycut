use mycut_time::{FrameRate, MediaTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub u64);

#[derive(Clone, Debug, PartialEq)]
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

#[derive(Clone, Copy, Debug, PartialEq)]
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Background {
    Color(Rgba),
    Blur,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    pub const BLACK: Self = Self([0, 0, 0, 255]);
    pub const WHITE: Self = Self([255, 255, 255, 255]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Video,
    Audio,
    Image,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MediaAsset {
    pub id: Id,
    pub path: String,
    pub kind: MediaKind,
    /// `None` for still images, which can be any length on the timeline.
    pub duration: Option<MediaTime>,
}

/// CapCut-style timeline: one main track for the story, overlay tracks
/// above it (text, picture in picture, stickers), audio tracks below.
#[derive(Clone, Debug, PartialEq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackKind {
    /// Clips sit end to end with no gaps, like the main track in `CapCut`.
    Main,
    Overlay,
    Audio,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: Id,
    pub kind: TrackKind,
    pub muted: bool,
    pub hidden: bool,
    pub locked: bool,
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

#[derive(Clone, Debug, PartialEq)]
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
}

impl Clip {
    pub fn end(&self) -> MediaTime {
        self.start + self.duration
    }

    pub fn contains(&self, time: MediaTime) -> bool {
        time > self.start && time < self.end()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClipContent {
    Media { media: Id, kind: MediaKind },
    Text(TextStyle),
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub text: String,
    pub font: String,
    pub size: f32,
    pub color: Rgba,
}

impl TextStyle {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            font: "Satoshi".into(),
            size: 64.0,
            color: Rgba::WHITE,
        }
    }
}

/// Position is from the canvas centre, in canvas fractions (-1 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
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
