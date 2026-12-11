//! `mycut words`: edit by transcript. Lists every spoken word with a
//! number, cuts chosen words, or cuts fluffed takes that were said again.

use std::path::Path;

use mycut_project::{Author, file};
use serde_json::{Value, json};

use crate::Failure;
use crate::project::run_tool;

/// What to do with the words.
pub(crate) struct WordsJob<'a> {
    pub whisper: bool,
    /// Word numbers like `3-5,9`.
    pub cut: Option<&'a str>,
    pub retakes: bool,
    pub dry: bool,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// `3-5,9` as word numbers.
fn picks(text: &str) -> Option<Vec<usize>> {
    let mut out = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.split_once('-') {
            Some((a, b)) => {
                let (a, b): (usize, usize) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
                if b < a || b - a > 10_000 {
                    return None;
                }
                out.extend(a..=b);
            }
            None => out.push(part.parse().ok()?),
        }
    }
    (!out.is_empty()).then_some(out)
}

pub(crate) fn words(path: &Path, job: &WordsJob, author: Author) -> Result<Value, Failure> {
    let project = file::open(path).map_err(Failure::File)?;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    eprintln!("listening to the sound on this Mac");
    let words = if job.whisper {
        mycut_media::transcribe_whisper(&project, &cancel, |_| {})
    } else {
        mycut_media::transcribe(&project, &cancel, |_| {})
    }
    .map_err(Failure::Export)?;
    if words.is_empty() {
        return Err(Failure::Usage(
            "No speech was heard on the timeline.".into(),
        ));
    }
    let cuts = if job.retakes {
        mycut_media::retakes(&words)
    } else if let Some(text) = job.cut {
        let picks = picks(text).ok_or_else(|| {
            Failure::Usage("Give --cut as word numbers from `mycut words`, like 3-5,9.".into())
        })?;
        mycut_media::word_cuts(&words, &picks)
    } else {
        let list: Vec<Value> = words
            .iter()
            .enumerate()
            .map(|(i, w)| json!([i, w.text, round2(w.start), round2(w.end)]))
            .collect();
        let text: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
        return Ok(json!({
            "text": text.join(" "),
            "words": list,
            "note": "Each word is [number, text, start, end]. Cut some with --cut 3-5,9, or fluffed takes with --retakes.",
        }));
    };
    let ranges: Vec<[f64; 2]> = cuts.iter().map(|&(a, b)| [round2(a), round2(b)]).collect();
    let seconds = round2(cuts.iter().map(|(a, b)| b - a).sum());
    if cuts.is_empty() || job.dry {
        return Ok(json!({ "cuts": ranges, "seconds": seconds }));
    }
    let done = run_tool(path, "time.remove", &json!({ "ranges": ranges }), author)?;
    Ok(json!({ "cuts": ranges, "seconds": seconds, "done": done["done"] }))
}

#[cfg(test)]
mod tests {
    use super::picks;

    #[test]
    fn word_numbers_read_like_page_ranges() {
        assert_eq!(picks("3-5, 9"), Some(vec![3, 4, 5, 9]));
        assert_eq!(picks("5-3"), None);
        assert_eq!(picks("a"), None);
    }
}
