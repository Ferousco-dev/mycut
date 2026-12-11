//! Editing by transcript: which stretches of time to cut for chosen words,
//! and for fluffed takes that are said again straight after.

use crate::captions::Word;

/// A pause this long, or a sentence end, ends a phrase.
const PHRASE_GAP: f64 = 0.5;
/// A retake starts with the same this-many words as the take before it.
const SAME_START: usize = 3;
/// A retake comes within this many seconds of the fluffed take.
const RETAKE_WITHIN: f64 = 30.0;
/// After a cut word, a pause longer than this is kept, not cut.
const LONG_PAUSE: f64 = 0.6;

/// One phrase: words `first..=last`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Phrase {
    pub first: usize,
    pub last: usize,
}

fn plain(w: &str) -> String {
    w.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Splits words into phrases at pauses and sentence ends.
pub fn phrases(words: &[Word]) -> Vec<Phrase> {
    let mut out = Vec::new();
    let mut first = 0;
    for i in 0..words.len() {
        let ends_sentence = words[i].text.trim_end().ends_with(['.', '?', '!']);
        let pause = words
            .get(i + 1)
            .is_some_and(|n| n.start - words[i].end >= PHRASE_GAP);
        if ends_sentence || pause || i + 1 == words.len() {
            out.push(Phrase { first, last: i });
            first = i + 1;
        }
    }
    out
}

/// Whether phrase `b` starts over phrase `a`: the same opening words, or
/// `a` is a cut-off start of `b`.
fn starts_over(words: &[Word], a: Phrase, b: Phrase) -> bool {
    let len_a = a.last - a.first + 1;
    let len_b = b.last - b.first + 1;
    let n = SAME_START.min(len_a).min(len_b);
    // One shared word ("Okay. Okay, next") is too little to call a retake.
    if n < 2 || (n < SAME_START && len_a > n) {
        return false;
    }
    (0..n).all(|k| {
        let x = plain(&words[a.first + k].text);
        !x.is_empty() && x == plain(&words[b.first + k].text)
    })
}

/// Fluffed takes: a phrase said again soon after, the later one kept.
/// Returns the stretches to cut, in seconds, from each fluffed phrase's
/// start to its retake's start.
pub fn retakes(words: &[Word]) -> Vec<(f64, f64)> {
    let ps = phrases(words);
    let mut cuts: Vec<(f64, f64)> = Vec::new();
    for (i, &a) in ps.iter().enumerate() {
        // The next phrase or the one after, so "um, wait" between them still counts.
        let retake = ps[i + 1..].iter().take(2).find(|&&b| {
            words[b.first].start - words[a.first].start <= RETAKE_WITHIN && starts_over(words, a, b)
        });
        if let Some(b) = retake {
            let (from, to) = (words[a.first].start, words[b.first].start);
            match cuts.last_mut() {
                Some(last) if from <= last.1 => last.1 = last.1.max(to),
                _ => cuts.push((from, to)),
            }
        }
    }
    cuts
}

/// The stretches to cut for the words numbered `picks` (0-based). Each cut
/// runs to the next word's start, so no gap is left, unless a long pause
/// follows, which is kept.
pub fn word_cuts(words: &[Word], picks: &[usize]) -> Vec<(f64, f64)> {
    let mut picks: Vec<usize> = picks.iter().copied().filter(|&i| i < words.len()).collect();
    picks.sort_unstable();
    picks.dedup();
    let mut cuts: Vec<(f64, f64)> = Vec::new();
    for i in picks {
        let w = &words[i];
        let to = match words.get(i + 1) {
            Some(n) if n.start - w.end < LONG_PAUSE => n.start,
            _ => w.end + 0.05,
        };
        match cuts.last_mut() {
            Some(last) if w.start <= last.1 + 1e-6 => last.1 = last.1.max(to),
            _ => cuts.push((w.start, to)),
        }
    }
    cuts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words spoken one after another, 0.3 s each; "|" is a 1 s pause.
    fn say(text: &str) -> Vec<Word> {
        let mut t = 0.0;
        let mut out = Vec::new();
        for w in text.split_whitespace() {
            if w == "|" {
                t += 1.0;
                continue;
            }
            out.push(Word {
                text: w.into(),
                start: t,
                end: t + 0.25,
            });
            t += 0.3;
        }
        out
    }

    #[test]
    fn a_fluffed_take_is_cut_and_the_retake_kept() {
        let w = say("Here's the new search | Here's the new search box. It finds clips.");
        let cuts = retakes(&w);
        assert_eq!(cuts.len(), 1);
        assert!(
            (cuts[0].0 - 0.0).abs() < 1e-9 && (cuts[0].1 - w[4].start).abs() < 1e-9,
            "{cuts:?}"
        );
    }

    #[test]
    fn a_cut_off_start_counts_as_a_fluff() {
        let w = say("So the | So the search box works.");
        assert_eq!(retakes(&w).len(), 1);
    }

    #[test]
    fn different_sentences_are_left_alone() {
        let w = say("Open the menu. | Open a file. | Then press enter.");
        assert!(retakes(&w).is_empty(), "only two same words, not a retake");
        assert!(retakes(&say("Okay. | Okay, next one.")).is_empty());
    }

    #[test]
    fn cutting_words_closes_the_gap_but_keeps_long_pauses() {
        let w = say("this is um really good | next");
        let cuts = word_cuts(&w, &[2]);
        assert_eq!(cuts, vec![(w[2].start, w[3].start)]);
        let end = word_cuts(&w, &[4]);
        assert!(
            (end[0].1 - (w[4].end + 0.05)).abs() < 1e-9,
            "the pause after stays"
        );
        assert_eq!(word_cuts(&w, &[1, 2]).len(), 1, "neighbours join");
    }
}
