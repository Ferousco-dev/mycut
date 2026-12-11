//! Media time as whole numbers.
//!
//! Time is counted in ticks, 120,000 per second. That number divides evenly
//! by every common frame rate (23.976 aside, which uses a fraction) and by
//! 48 kHz audio, so cuts land exactly on frames and never drift.

use std::fmt;
use std::ops::{Add, Sub};

pub const TICKS_PER_SECOND: i64 = 120_000;

/// Saved as a plain number of ticks.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(transparent)]
pub struct MediaTime(i64);

impl MediaTime {
    pub const ZERO: Self = Self(0);

    pub const fn from_ticks(ticks: i64) -> Self {
        Self(ticks)
    }

    /// This length times `factor`, to the nearest tick. Used for clip speed.
    #[must_use]
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    pub fn scaled(self, factor: f64) -> Self {
        Self((self.0 as f64 * factor).round() as i64)
    }

    pub const fn ticks(self) -> i64 {
        self.0
    }

    pub const fn from_secs(seconds: i64) -> Self {
        Self(seconds * TICKS_PER_SECOND)
    }

    pub const fn from_millis(millis: i64) -> Self {
        Self(millis * (TICKS_PER_SECOND / 1000))
    }

    /// Returns `None` for NaN, infinity or values too large to hold.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    pub fn from_secs_f64(seconds: f64) -> Option<Self> {
        let ticks = (seconds * TICKS_PER_SECOND as f64).round();
        if ticks.is_finite() && ticks.abs() < i64::MAX as f64 {
            Some(Self(ticks as i64))
        } else {
            None
        }
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn as_secs_f64(self) -> f64 {
        self.0 as f64 / TICKS_PER_SECOND as f64
    }

    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    pub fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }

    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub fn clamp_to(self, min: Self, max: Self) -> Self {
        Self(self.0.clamp(min.0, max.0))
    }

    pub fn from_frame(frame: i64, rate: FrameRate) -> Self {
        // Exact for any rate: frame * den / num seconds.
        let ticks = i128::from(frame) * i128::from(TICKS_PER_SECOND) * i128::from(rate.den)
            / i128::from(rate.num);
        Self(saturate(ticks))
    }

    /// The frame this time falls in.
    pub fn frame_floor(self, rate: FrameRate) -> i64 {
        let scaled = i128::from(self.0) * i128::from(rate.num);
        let per = i128::from(TICKS_PER_SECOND) * i128::from(rate.den);
        saturate(scaled.div_euclid(per))
    }

    /// The nearest frame, rounding halves up.
    pub fn frame_round(self, rate: FrameRate) -> i64 {
        let scaled = i128::from(self.0) * i128::from(rate.num);
        let per = i128::from(TICKS_PER_SECOND) * i128::from(rate.den);
        saturate((scaled * 2 + per).div_euclid(per * 2))
    }

    pub fn snap_to_frame(self, rate: FrameRate) -> Self {
        Self::from_frame(self.frame_round(rate), rate)
    }

    /// `HH:MM:SS:FF` timecode, non-drop-frame.
    pub fn timecode(self, rate: FrameRate) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let frame = MediaTime(self.0.abs()).frame_floor(rate);
        let fps = rate.whole_fps();
        let (secs, ff) = (frame / fps, frame % fps);
        format!(
            "{sign}{:02}:{:02}:{:02}:{ff:02}",
            secs / 3600,
            secs / 60 % 60,
            secs % 60
        )
    }

    /// Reads `HH:MM:SS:FF`, `HH:MM:SS`, `MM:SS`, `SS`, any of them with
    /// `.fraction` seconds (like `00:12.5`), or plain seconds with an `s`.
    pub fn parse(text: &str, rate: FrameRate) -> Result<Self, ParseTimeError> {
        let text = text.trim();
        let (negative, text) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let text = text.strip_suffix('s').unwrap_or(text);
        if text.is_empty() {
            return Err(ParseTimeError);
        }
        let parts: Vec<&str> = text.split(':').collect();
        let time = match parts.as_slice() {
            [h, m, s, f] => {
                let base = clock(parse_int(h)?, parse_int(m)?, parse_int(s)?)?;
                let frames = parse_int(f)?;
                if frames >= rate.whole_fps() {
                    return Err(ParseTimeError);
                }
                base.checked_add(Self::from_frame(frames, rate))
                    .ok_or(ParseTimeError)?
            }
            [h, m, s] => clock(parse_int(h)?, parse_int(m)?, 0)?
                .checked_add(parse_seconds(s, true)?)
                .ok_or(ParseTimeError)?,
            [m, s] => clock(0, parse_int(m)?, 0)?
                .checked_add(parse_seconds(s, true)?)
                .ok_or(ParseTimeError)?,
            [s] => parse_seconds(s, false)?,
            _ => return Err(ParseTimeError),
        };
        Ok(if negative { Self(-time.0) } else { time })
    }
}

impl Add for MediaTime {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

impl Sub for MediaTime {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl fmt::Display for MediaTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.3}s", self.as_secs_f64())
    }
}

/// Frames per second as a fraction, so 29.97 is exactly 30000/1001.
/// Saved as `{"num": 30000, "den": 1001}`. Loading refuses zeros.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "RawFrameRate")]
pub struct FrameRate {
    num: u32,
    den: u32,
}

impl FrameRate {
    pub const FPS_24: Self = Self { num: 24, den: 1 };
    pub const FPS_25: Self = Self { num: 25, den: 1 };
    pub const FPS_30: Self = Self { num: 30, den: 1 };
    pub const FPS_60: Self = Self { num: 60, den: 1 };
    pub const NTSC_30: Self = Self {
        num: 30_000,
        den: 1001,
    };

    pub fn new(num: u32, den: u32) -> Option<Self> {
        (num > 0 && den > 0).then_some(Self { num, den })
    }

    pub fn num(self) -> u32 {
        self.num
    }

    pub fn den(self) -> u32 {
        self.den
    }

    pub fn as_f64(self) -> f64 {
        f64::from(self.num) / f64::from(self.den)
    }

    /// Frames per timecode second: 30 for 29.97.
    fn whole_fps(self) -> i64 {
        i64::from(self.num.div_ceil(self.den))
    }
}

#[derive(serde::Deserialize)]
struct RawFrameRate {
    num: u32,
    den: u32,
}

impl TryFrom<RawFrameRate> for FrameRate {
    type Error = &'static str;

    fn try_from(raw: RawFrameRate) -> Result<Self, Self::Error> {
        Self::new(raw.num, raw.den).ok_or("frame rate needs a number above zero on both sides")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseTimeError;

impl fmt::Display for ParseTimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("That time doesn't look right. Try 00:12, 1:05.5 or 00:00:12:15.")
    }
}

impl std::error::Error for ParseTimeError {}

fn saturate(value: i128) -> i64 {
    i64::try_from(value).unwrap_or(if value < 0 { i64::MIN } else { i64::MAX })
}

fn parse_int(text: &str) -> Result<i64, ParseTimeError> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ParseTimeError);
    }
    text.parse().map_err(|_| ParseTimeError)
}

fn parse_seconds(text: &str, in_clock: bool) -> Result<MediaTime, ParseTimeError> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let whole = parse_int(whole)?;
    if in_clock && whole >= 60 {
        return Err(ParseTimeError);
    }
    let mut time = MediaTime::from_secs(whole);
    if !fraction.is_empty() {
        let digits = &fraction[..fraction.len().min(6)];
        let value = parse_int(digits)?;
        let scale = 10_i64.pow(u32::try_from(digits.len()).map_err(|_| ParseTimeError)?);
        time = time + MediaTime(value * TICKS_PER_SECOND / scale);
    }
    Ok(time)
}

fn clock(hours: i64, minutes: i64, seconds: i64) -> Result<MediaTime, ParseTimeError> {
    if minutes >= 60 || seconds >= 60 {
        return Err(ParseTimeError);
    }
    hours
        .checked_mul(3600)
        .and_then(|h| h.checked_add(minutes * 60 + seconds))
        .and_then(|s| s.checked_mul(TICKS_PER_SECOND))
        .map(MediaTime)
        .ok_or(ParseTimeError)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_frame_rates_divide_evenly() {
        for fps in [24, 25, 30, 48, 50, 60, 120] {
            assert_eq!(TICKS_PER_SECOND % fps, 0, "{fps} fps");
        }
        assert_eq!(TICKS_PER_SECOND * 2 % 48_000, 0);
    }

    #[test]
    fn frames_round_trip_exactly() {
        for rate in [
            FrameRate::FPS_24,
            FrameRate::FPS_30,
            FrameRate::FPS_60,
            FrameRate::NTSC_30,
        ] {
            for frame in [0, 1, 29, 30, 1799, 107_892] {
                let time = MediaTime::from_frame(frame, rate);
                assert_eq!(time.frame_floor(rate), frame, "{rate:?} frame {frame}");
                assert_eq!(time.frame_round(rate), frame);
            }
        }
    }

    #[test]
    fn rounding_picks_the_nearest_frame() {
        let rate = FrameRate::FPS_30;
        let half_frame = MediaTime::from_ticks(2000);
        assert_eq!(MediaTime::from_ticks(1999).frame_round(rate), 0);
        assert_eq!(half_frame.frame_round(rate), 1);
        assert_eq!(MediaTime::from_ticks(-1).frame_floor(rate), -1);
    }

    #[test]
    fn timecode_formats() {
        let rate = FrameRate::FPS_30;
        let time = MediaTime::from_secs(3723) + MediaTime::from_frame(15, rate);
        assert_eq!(time.timecode(rate), "01:02:03:15");
        assert_eq!(MediaTime::from_secs(-2).timecode(rate), "-00:00:02:00");
    }

    #[test]
    fn parses_the_ways_people_type_times() {
        let rate = FrameRate::FPS_30;
        let p = |s| MediaTime::parse(s, rate);
        assert_eq!(p("12"), Ok(MediaTime::from_secs(12)));
        assert_eq!(p("12s"), Ok(MediaTime::from_secs(12)));
        assert_eq!(p("0.4s"), Ok(MediaTime::from_millis(400)));
        assert_eq!(p("00:12"), Ok(MediaTime::from_secs(12)));
        assert_eq!(p("1:05.5"), Ok(MediaTime::from_millis(65_500)));
        assert_eq!(p("01:00:00"), Ok(MediaTime::from_secs(3600)));
        assert_eq!(
            p("00:00:01:15"),
            Ok(MediaTime::from_secs(1) + MediaTime::from_millis(500))
        );
        assert_eq!(p("-3"), Ok(MediaTime::from_secs(-3)));
    }

    #[test]
    fn rejects_bad_times() {
        let rate = FrameRate::FPS_30;
        for bad in [
            "",
            "abc",
            "1:60",
            "00:00:00:30",
            "1:2:3:4:5",
            "-",
            "1.2.3",
            "+5",
            " :12",
        ] {
            assert_eq!(MediaTime::parse(bad, rate), Err(ParseTimeError), "{bad:?}");
        }
    }

    #[test]
    fn bad_floats_are_refused() {
        assert_eq!(MediaTime::from_secs_f64(f64::NAN), None);
        assert_eq!(MediaTime::from_secs_f64(f64::INFINITY), None);
        assert_eq!(MediaTime::from_secs_f64(1e30), None);
        assert_eq!(
            MediaTime::from_secs_f64(1.5),
            Some(MediaTime::from_millis(1500))
        );
    }

    #[test]
    fn frame_rate_must_be_positive() {
        assert_eq!(FrameRate::new(0, 1), None);
        assert_eq!(FrameRate::new(30, 0), None);
        assert!((FrameRate::NTSC_30.as_f64() - 29.97).abs() < 0.001);
    }
}
