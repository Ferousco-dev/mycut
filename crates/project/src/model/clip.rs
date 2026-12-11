//! Clips, their content and transitions.

use super::style::{Look, TextStyle, Transform};
use super::{Id, MediaKind};
use crate::keys::Keys;
use mycut_time::MediaTime;
use serde::{Deserialize, Serialize};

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
    /// Settings that change over time. Empty means none.
    #[serde(default, skip_serializing_if = "Keys::is_empty")]
    pub keys: Keys,
    /// How fast the footage plays: 2 is double speed, 0 is a freeze frame.
    #[serde(default = "normal_speed", skip_serializing_if = "is_normal_speed")]
    pub speed: f32,
    /// How the cut into this clip looks, on the main track.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<Transition>,
}

/// A transition across the cut before a main-track clip, centred on the cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: TransitionKind,
    pub length: MediaTime,
}

/// Longest transition.
pub const MAX_TRANSITION: MediaTime = MediaTime::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    Dissolve,
    DipBlack,
    DipWhite,
    SlideLeft,
    SlideRight,
    PushLeft,
    PushRight,
    Zoom,
    WipeLeft,
    WipeRight,
}

impl TransitionKind {
    pub const ALL: [Self; 10] = [
        Self::Dissolve,
        Self::DipBlack,
        Self::DipWhite,
        Self::SlideLeft,
        Self::SlideRight,
        Self::PushLeft,
        Self::PushRight,
        Self::Zoom,
        Self::WipeLeft,
        Self::WipeRight,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dissolve => "dissolve",
            Self::DipBlack => "dip_black",
            Self::DipWhite => "dip_white",
            Self::SlideLeft => "slide_left",
            Self::SlideRight => "slide_right",
            Self::PushLeft => "push_left",
            Self::PushRight => "push_right",
            Self::Zoom => "zoom",
            Self::WipeLeft => "wipe_left",
            Self::WipeRight => "wipe_right",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }
}

fn normal_speed() -> f32 {
    1.0
}

#[allow(clippy::trivially_copy_pass_by_ref, clippy::float_cmp)]
fn is_normal_speed(s: &f32) -> bool {
    *s == 1.0
}

/// Slack for speed maths rounding to whole ticks when checking a clip
/// against the end of its media.
pub const ROUNDING: MediaTime = MediaTime::from_millis(1);

/// Slowest and fastest a clip can play (a freeze frame is 0).
pub const SPEED_RANGE: std::ops::RangeInclusive<f32> = 0.1..=10.0;

impl Clip {
    /// Where in the source a timeline time falls, with the clip's speed.
    pub fn source_at(&self, time: MediaTime) -> MediaTime {
        self.source_start + (time - self.start).scaled(f64::from(self.speed))
    }

    /// How much of the source the clip plays.
    pub fn source_len(&self) -> MediaTime {
        self.duration.scaled(f64::from(self.speed))
    }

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
