//! Lining Whisper's loose word times up with where speech really is in
//! the sound: each word goes to the nearest stretch of speech, and the
//! words in a stretch share it by length.

use crate::captions::Word;

/// 10 ms windows.
const WINDOW: f64 = 0.01;
/// Gaps shorter than this stay inside one stretch of speech.
const BRIDGE: f64 = 0.2;
/// Stretches shorter than this are clicks, not speech.
const SHORTEST: f64 = 0.08;

/// Stretches of speech, in seconds, from 16-bit mono samples.
pub(crate) fn speech_runs(samples: &[i16], rate: u32) -> Vec<(f64, f64)> {
    // 160 samples at 16 kHz; rates are small positive numbers.
    let size = (rate / 100).max(1) as usize;
    let levels: Vec<f64> = samples
        .chunks(size)
        .map(|c| {
            let sum: f64 = c.iter().map(|&s| (f64::from(s) / 32768.0).powi(2)).sum();
            #[allow(clippy::cast_precision_loss)]
            let mean = sum / c.len() as f64;
            10.0 * mean.max(1e-12).log10()
        })
        .collect();
    let peak = levels.iter().copied().fold(f64::MIN, f64::max);
    let floor = (peak - 35.0).max(-50.0);
    let mut runs: Vec<(f64, f64)> = Vec::new();
    for (n, &l) in levels.iter().enumerate() {
        if l < floor {
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let t = n as f64 * WINDOW;
        match runs.last_mut() {
            Some(last) if t - last.1 <= BRIDGE => last.1 = t + WINDOW,
            _ => runs.push((t, t + WINDOW)),
        }
    }
    runs.retain(|r| r.1 - r.0 >= SHORTEST);
    runs
}

/// How much room a word takes when spoken, roughly.
fn weight(w: &Word) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let letters = w.text.chars().filter(|c| c.is_alphanumeric()).count() as f64;
    letters + 2.0
}

/// Moves each word into the stretch of speech nearest its own middle,
/// keeping the order, and shares each stretch among its words by length.
pub(crate) fn align(words: &[Word], runs: &[(f64, f64)]) -> Vec<Word> {
    if runs.is_empty() {
        return words.to_vec();
    }
    let distance = |r: (f64, f64), t: f64| {
        if t < r.0 {
            r.0 - t
        } else if t > r.1 {
            t - r.1
        } else {
            0.0
        }
    };
    let mut groups: Vec<Vec<&Word>> = vec![Vec::new(); runs.len()];
    let mut floor = 0;
    for w in words {
        let mid = f64::midpoint(w.start, w.end);
        let best = (floor..runs.len())
            .min_by(|&a, &b| distance(runs[a], mid).total_cmp(&distance(runs[b], mid)))
            .unwrap_or(floor);
        floor = best;
        groups[best].push(w);
    }
    let mut out = Vec::with_capacity(words.len());
    for (run, group) in runs.iter().zip(groups) {
        let total: f64 = group.iter().map(|w| weight(w)).sum();
        let mut t = run.0;
        for w in group {
            let length = (run.1 - run.0) * weight(w) / total;
            out.push(Word {
                text: w.text.clone(),
                start: t,
                end: t + length,
            });
            t += length;
        }
    }
    out
}

/// Samples from a 16-bit mono WAV file, with the rate.
pub(crate) fn read_wav(bytes: &[u8]) -> Option<(Vec<i16>, u32)> {
    if bytes.get(0..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut at = 12;
    let mut rate = None;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().ok()?) as usize;
        let body = bytes.get(at + 8..(at + 8).checked_add(len)?.min(bytes.len()))?;
        if id == b"fmt " {
            let channels = u16::from_le_bytes(body.get(2..4)?.try_into().ok()?);
            let bits = u16::from_le_bytes(body.get(14..16)?.try_into().ok()?);
            if channels != 1 || bits != 16 {
                return None;
            }
            rate = Some(u32::from_le_bytes(body.get(4..8)?.try_into().ok()?));
        } else if id == b"data" {
            let samples = body
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                .collect();
            return Some((samples, rate?));
        }
        at += 8 + len + (len & 1);
    }
    None
}

/// A little room kept before and after the speech, in seconds.
const EDGE: f64 = 0.06;
/// The longest pause kept between sentences, in seconds.
const MAX_PAUSE: f64 = 0.45;

/// The same mono 16-bit WAV with the quiet before the first word and after
/// the last one taken off, and long pauses shortened, so spoken lines run
/// on like normal talking.
/// `None` when the file isn't a WAV this can read or holds no speech.
pub(crate) fn trim_silence(bytes: &[u8]) -> Option<Vec<u8>> {
    let (samples, rate) = read_wav(bytes)?;
    let runs = speech_runs(&samples, rate);
    let (first, last) = (runs.first()?.0, runs.last()?.1);
    let at = |secs: f64| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = (secs.max(0.0) * f64::from(rate)) as usize;
        i.min(samples.len())
    };
    // Long stops between sentences are cut down to a natural breath.
    let mut kept = Vec::with_capacity(samples.len());
    let mut from = first - EDGE;
    for pair in runs.windows(2) {
        let (end, next) = (pair[0].1, pair[1].0);
        if next - end > MAX_PAUSE {
            kept.extend_from_slice(&samples[at(from)..at(end + MAX_PAUSE / 2.0)]);
            from = next - MAX_PAUSE / 2.0;
        }
    }
    kept.extend_from_slice(&samples[at(from)..at(last + EDGE)]);
    Some(wav_bytes(&kept, rate))
}

/// A mono 16-bit PCM WAV file.
pub(crate) fn wav_bytes(samples: &[i16], rate: u32) -> Vec<u8> {
    let data = u32::try_from(samples.len() * 2).unwrap_or(u32::MAX - 36);
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, start: f64, end: f64) -> Word {
        Word {
            text: text.into(),
            start,
            end,
        }
    }

    #[test]
    fn runs_are_found_where_the_sound_is() {
        let rate = 16_000;
        let mut s = vec![0i16; rate as usize]; // 1 s quiet
        s.extend((0..rate / 2).map(|n| if n % 2 == 0 { 8000 } else { -8000 })); // 0.5 s loud
        s.extend(vec![0i16; rate as usize / 2]);
        let runs = speech_runs(&s, rate);
        assert_eq!(runs.len(), 1);
        assert!(
            (runs[0].0 - 1.0).abs() < 0.02 && (runs[0].1 - 1.5).abs() < 0.02,
            "{runs:?}"
        );
    }

    #[test]
    fn early_words_move_into_the_speech() {
        // Whisper says the first word starts at 0, but speech starts at 1.2.
        let words = [
            word("Here's", 0.0, 0.99),
            word("the", 0.99, 1.28),
            word("box.", 2.06, 2.74),
            word("Type", 2.84, 3.1),
        ];
        let runs = [(1.22, 2.37), (2.75, 4.49)];
        let out = align(&words, &runs);
        assert!((out[0].start - 1.22).abs() < 1e-9);
        assert!(out[2].end <= 2.37 + 1e-9, "box stays in the first stretch");
        assert!((out[3].start - 2.75).abs() < 1e-9);
        assert!(out.windows(2).all(|w| w[0].end <= w[1].start + 1e-9));
    }

    #[test]
    fn quiet_ends_are_trimmed_and_the_middle_kept() {
        let rate = 1000;
        // 0.5 s quiet, 0.4 s talk, 0.3 s pause, 0.4 s talk, 0.6 s quiet.
        let mut s = vec![0i16; 500];
        s.extend((0..400).map(|i| if i % 2 == 0 { 8000 } else { -8000 }));
        s.extend(vec![0i16; 300]);
        s.extend((0..400).map(|i| if i % 2 == 0 { 8000 } else { -8000 }));
        s.extend(vec![0i16; 600]);
        let out = trim_silence(&wav_bytes(&s, rate)).unwrap_or_default();
        let (kept, r) = read_wav(&out).unwrap_or_default();
        assert_eq!(r, rate);
        // 0.06 + 0.4 + 0.3 + 0.4 + 0.06 seconds.
        assert!(kept.len().abs_diff(1220) <= 20, "kept {}", kept.len());
    }

    #[test]
    fn long_pauses_between_sentences_are_shortened() {
        let rate = 1000;
        let talk = || (0..400).map(|i| if i % 2 == 0 { 8000_i16 } else { -8000 });
        // 0.4 s talk, a 1.2 s stop, 0.4 s talk.
        let mut s: Vec<i16> = talk().collect();
        s.extend(vec![0i16; 1200]);
        s.extend(talk());
        let out = trim_silence(&wav_bytes(&s, rate)).unwrap_or_default();
        let (kept, _) = read_wav(&out).unwrap_or_default();
        // 0.4 + 0.45 + 0.4 seconds; no quiet at the ends to keep.
        assert!(kept.len().abs_diff(1250) <= 20, "kept {}", kept.len());
    }
}
