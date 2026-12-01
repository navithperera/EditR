//! Near-duplicate statements: the same fact in different words.
//!
//! Two statements are near-duplicates when their content words mostly coincide (Jaccard
//! similarity of at least 0.75 over four or more words) or one adds nothing to the other, and
//! they agree on every number and on status words such as "not" or "left". Abbreviations
//! common in memories, such as MSc for Master's, count as the same word.
use std::collections::BTreeSet;

const STOP: [&str; 42] = [
    "a",
    "an",
    "the",
    "of",
    "for",
    "to",
    "in",
    "at",
    "on",
    "and",
    "or",
    "with",
    "from",
    "by",
    "is",
    "was",
    "are",
    "were",
    "be",
    "been",
    "has",
    "had",
    "have",
    "as",
    "their",
    "his",
    "her",
    "its",
    "they",
    "them",
    "owner",
    "user",
    "s",
    "this",
    "that",
    "who",
    "which",
    "into",
    "about",
    "also",
    "now",
    "currently",
];
const STATUS: [&str; 9] = [
    "not", "no", "never", "former", "left", "joined", "without", "stopped", "declined",
];
const SAME: [(&str, &str); 10] = [
    ("msc", "master"),
    ("masters", "master"),
    ("ma", "master"),
    ("bsc", "bachelor"),
    ("ba", "bachelor"),
    ("bachelors", "bachelor"),
    ("phd", "doctorate"),
    ("uni", "university"),
    ("dad", "father"),
    ("mom", "mother"),
];

fn stem(word: &str) -> String {
    let w = SAME
        .iter()
        .find(|(a, _)| *a == word)
        .map_or(word, |(_, b)| b);
    for suffix in ["ing", "ed", "es", "s"] {
        if w.len() > suffix.len() + 3 && w.ends_with(suffix) {
            return w[..w.len() - suffix.len()].to_owned();
        }
    }
    w.to_owned()
}
fn raw_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}
/// Content words, stemmed, without stop words or status words.
pub fn content(text: &str) -> BTreeSet<String> {
    raw_words(text)
        .into_iter()
        .filter(|w| !STOP.contains(&w.as_str()) && !STATUS.contains(&w.as_str()))
        .map(|w| stem(&w))
        .collect()
}
fn numbers(text: &str) -> BTreeSet<String> {
    raw_words(text)
        .into_iter()
        .filter(|w| w.bytes().any(|b| b.is_ascii_digit()))
        .collect()
}
fn status(text: &str) -> BTreeSet<String> {
    raw_words(text)
        .into_iter()
        .filter(|w| STATUS.contains(&w.as_str()))
        .collect()
}

/// How alike two statements are, from 0 to 1, or 0 when numbers or status words differ.
pub fn score(a: &str, b: &str) -> f64 {
    if numbers(a) != numbers(b) || status(a) != status(b) {
        return 0.0;
    }
    let (x, y) = (content(a), content(b));
    if x.is_empty() || y.is_empty() {
        return 0.0;
    }
    x.intersection(&y).count() as f64 / x.union(&y).count() as f64
}

/// A statement's words, prepared once for many comparisons.
pub struct Words {
    content: BTreeSet<String>,
    numbers: BTreeSet<String>,
    status: BTreeSet<String>,
}
impl Words {
    pub fn new(text: &str) -> Self {
        Words {
            content: content(text),
            numbers: numbers(text),
            status: status(text),
        }
    }
    /// True when `incoming` says the same thing as `self`, possibly in other words.
    pub fn repeated_by(&self, incoming: &Words) -> bool {
        if self.numbers != incoming.numbers || self.status != incoming.status {
            return false;
        }
        let (old, new) = (&self.content, &incoming.content);
        if new.len() < 2 || old.len() < 2 {
            return false;
        }
        if new.len() >= 3 && new.is_subset(old) {
            return true;
        }
        old.len().min(new.len()) >= 4
            && old.intersection(new).count() as f64 / old.union(new).count() as f64 >= 0.75
    }
}

/// True when `incoming` says the same thing as `existing`, possibly in other words.
pub fn near(existing: &str, incoming: &str) -> bool {
    Words::new(existing).repeated_by(&Words::new(incoming))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_fact_in_other_words() {
        assert!(near(
            "Accepted an offer for the MSc in Marine Biology at Northgate.",
            "Accepted Master's offer from the University of Northgate for Marine Biology."
        ));
        assert!(near(
            "Captained Team 7 in the Northfield case competition.",
            "Was captain of team 7 at the Northfield case competition"
        ));
        // New detail, a different number or a change in status is not a duplicate.
        assert!(!near(
            "Accepted an MSc offer at Northgate.",
            "Accepted an MSc offer at Northgate with a full scholarship and housing."
        ));
        assert!(!near(
            "Scored 85 in the final exam.",
            "Scored 92 in the final exam."
        ));
        assert!(!near(
            "Works at Lumen Studio.",
            "No longer works at Lumen Studio."
        ));
        assert!(!near("Likes tea.", "Likes coffee."));
    }
}
