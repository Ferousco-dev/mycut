//! Versions of an export made for where they'll be posted, sized so the
//! app doesn't squeeze them again and spoil the quality.

use std::ffi::OsStr;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::{ExportError, helper, run_helper};

/// Where a video will be posted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// Sent in a chat: 720p, kept under the 16 MB chat limit so it isn't shrunk.
    WhatsApp,
    /// X (Twitter): 1080p.
    Twitter,
    /// Vertical video: 1080 by 1920, the video fitted inside.
    TikTok,
}

/// How a version is encoded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Encoding {
    pub width: u32,
    pub height: u32,
    pub video_kbps: u32,
    pub audio_kbps: u32,
}

/// The chat limit is 16 MB; this leaves room for the file's overhead.
const WHATSAPP_MB: f64 = 15.0;
/// Below this, screen text gets smeary; better to warn than to post mush.
pub const LOWEST_KBPS: u32 = 700;

impl Platform {
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "whatsapp" => Some(Self::WhatsApp),
            "twitter" | "x" => Some(Self::Twitter),
            "tiktok" => Some(Self::TikTok),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::WhatsApp => "whatsapp",
            Self::Twitter => "twitter",
            Self::TikTok => "tiktok",
        }
    }

    /// Longest video the place takes, in seconds.
    pub fn longest(self) -> f64 {
        match self {
            Self::WhatsApp => 180.0,
            Self::Twitter => 140.0,
            Self::TikTok => 600.0,
        }
    }

    /// The encoding for a video `seconds` long.
    pub fn encoding(self, seconds: f64) -> Encoding {
        match self {
            Self::WhatsApp => {
                let audio = 128;
                // Whole file under the limit, with 4% for the container.
                let budget = WHATSAPP_MB * 8.0 * 1000.0 * 0.96 / seconds.max(1.0);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let video =
                    (budget - f64::from(audio)).clamp(f64::from(LOWEST_KBPS), 2500.0) as u32;
                Encoding {
                    width: 1280,
                    height: 720,
                    video_kbps: video,
                    audio_kbps: audio,
                }
            }
            Self::Twitter => Encoding {
                width: 1920,
                height: 1080,
                video_kbps: 6000,
                audio_kbps: 192,
            },
            Self::TikTok => Encoding {
                width: 1080,
                height: 1920,
                video_kbps: 6000,
                audio_kbps: 192,
            },
        }
    }
}

/// Re-encodes the finished `master` into `out` for `platform`.
pub fn encode_for(
    master: &Path,
    out: &Path,
    platform: Platform,
    seconds: f64,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64),
) -> Result<Encoding, ExportError> {
    let e = platform.encoding(seconds);
    let nums = [e.width, e.height, e.video_kbps, e.audio_kbps].map(|n| n.to_string());
    let helper = helper()?;
    let mut args: Vec<&OsStr> = vec!["encode".as_ref(), master.as_os_str(), out.as_os_str()];
    args.extend(nums.iter().map(|n| OsStr::new(n.as_str())));
    run_helper(&helper, &args, out, cancel, &mut progress)?;
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn megabytes(e: Encoding, seconds: f64) -> f64 {
        f64::from(e.video_kbps + e.audio_kbps) * seconds / 8.0 / 1000.0
    }

    #[test]
    fn whatsapp_stays_under_its_limit() {
        for secs in [20.0, 60.0, 90.0, 120.0] {
            let e = Platform::WhatsApp.encoding(secs);
            assert!(
                megabytes(e, secs) < 15.0,
                "{secs}s is {} MB",
                megabytes(e, secs)
            );
        }
        // Past about two minutes, text would turn to mush: it stops at the
        // floor and the export says to send it as a document instead.
        assert_eq!(Platform::WhatsApp.encoding(150.0).video_kbps, LOWEST_KBPS);
        // Short clips get the full quality, not a squeezed one.
        assert_eq!(Platform::WhatsApp.encoding(20.0).video_kbps, 2500);
    }

    #[test]
    fn each_place_has_its_shape() {
        assert_eq!(Platform::TikTok.encoding(60.0).height, 1920);
        assert_eq!(Platform::Twitter.encoding(60.0).width, 1920);
        assert_eq!(Platform::parse("X"), Some(Platform::Twitter));
        assert_eq!(Platform::parse("myspace"), None);
    }
}
