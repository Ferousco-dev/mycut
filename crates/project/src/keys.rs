//! Keyframes: a clip setting that changes over time.
//!
//! Key times are source time (where in the footage), so splitting,
//! trimming and cutting pauses never move a key off what it animates.

use mycut_time::MediaTime;
use serde::{Deserialize, Serialize};

/// The settings that can be animated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Prop {
    X,
    Y,
    Scale,
    Rotation,
    Opacity,
    Volume,
}

impl Prop {
    pub const ALL: [Self; 6] = [
        Self::X,
        Self::Y,
        Self::Scale,
        Self::Rotation,
        Self::Opacity,
        Self::Volume,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::Y => "y",
            Self::Scale => "scale",
            Self::Rotation => "rotation",
            Self::Opacity => "opacity",
            Self::Volume => "volume",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    /// Whether a value is allowed for this setting.
    pub fn allows(self, v: f32) -> bool {
        v.is_finite()
            && match self {
                Self::X | Self::Y => (-10.0..=10.0).contains(&v),
                Self::Scale => v > 0.0 && v <= 20.0,
                Self::Rotation => (-3600.0..=3600.0).contains(&v),
                Self::Opacity => (0.0..=1.0).contains(&v),
                Self::Volume => (0.0..=4.0).contains(&v),
            }
    }
}

/// How a value travels from one key to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    #[default]
    Linear,
    /// Starts slow.
    In,
    /// Ends slow.
    Out,
    /// Slow at both ends.
    InOut,
    /// Overshoots a little, then settles. Good for pop-ins.
    Pop,
    /// Stays put, then jumps at the next key.
    Hold,
}

impl Ease {
    pub const ALL: [Self; 6] = [
        Self::Linear,
        Self::In,
        Self::Out,
        Self::InOut,
        Self::Pop,
        Self::Hold,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::In => "in",
            Self::Out => "out",
            Self::InOut => "in_out",
            Self::Pop => "pop",
            Self::Hold => "hold",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.name() == name)
    }

    /// Progress 0 to 1 along the curve. `Pop` can go a little past 1.
    pub fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::In => t * t * t,
            Self::Out => 1.0 - (1.0 - t).powi(3),
            Self::InOut => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
            Self::Pop => {
                let c1 = 1.70158;
                let c3 = c1 + 1.0;
                1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
            }
            Self::Hold => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key {
    /// Source time.
    pub at: MediaTime,
    pub value: f32,
    /// The curve from this key to the next one.
    #[serde(default)]
    pub ease: Ease,
}

/// Most keys one setting holds.
pub const MAX_KEYS: usize = 1000;

/// Keys for each setting, each list sorted by time. An empty list means
/// the clip's plain value is used.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Keys {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub x: Vec<Key>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub y: Vec<Key>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scale: Vec<Key>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rotation: Vec<Key>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opacity: Vec<Key>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub volume: Vec<Key>,
}

impl Keys {
    pub fn is_empty(&self) -> bool {
        Prop::ALL.iter().all(|&p| self.get(p).is_empty())
    }

    pub fn get(&self, p: Prop) -> &Vec<Key> {
        match p {
            Prop::X => &self.x,
            Prop::Y => &self.y,
            Prop::Scale => &self.scale,
            Prop::Rotation => &self.rotation,
            Prop::Opacity => &self.opacity,
            Prop::Volume => &self.volume,
        }
    }

    pub fn get_mut(&mut self, p: Prop) -> &mut Vec<Key> {
        match p {
            Prop::X => &mut self.x,
            Prop::Y => &mut self.y,
            Prop::Scale => &mut self.scale,
            Prop::Rotation => &mut self.rotation,
            Prop::Opacity => &mut self.opacity,
            Prop::Volume => &mut self.volume,
        }
    }

    /// Adds a key, or replaces the one already at that time.
    pub fn set(&mut self, p: Prop, key: Key) {
        let list = self.get_mut(p);
        match list.binary_search_by(|k| k.at.cmp(&key.at)) {
            Ok(i) => list[i] = key,
            Err(i) => list.insert(i, key),
        }
    }

    /// Sorted, no two keys at one time, values allowed, not too many.
    pub fn is_valid(&self) -> bool {
        Prop::ALL.iter().all(|&p| {
            let list = self.get(p);
            list.len() <= MAX_KEYS
                && list.iter().all(|k| p.allows(k.value))
                && list.windows(2).all(|w| w[0].at < w[1].at)
        })
    }

    /// The value at a source time, or `None` when the setting has no keys.
    pub fn value(&self, p: Prop, at: MediaTime) -> Option<f32> {
        value_at(self.get(p), at)
    }
}

/// The value of a sorted key list at a time: held before the first key and
/// after the last, eased in between.
pub fn value_at(keys: &[Key], at: MediaTime) -> Option<f32> {
    let first = keys.first()?;
    if at <= first.at {
        return Some(first.value);
    }
    let i = keys.partition_point(|k| k.at <= at);
    let Some(next) = keys.get(i) else {
        return keys.last().map(|k| k.value);
    };
    let prev = keys[i - 1];
    let span = (next.at - prev.at).as_secs_f64();
    let t = (at - prev.at).as_secs_f64() / span;
    let p = prev.ease.apply(t);
    #[allow(clippy::cast_possible_truncation)]
    let v = (f64::from(prev.value) + (f64::from(next.value) - f64::from(prev.value)) * p) as f32;
    Some(v)
}
