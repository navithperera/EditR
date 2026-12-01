//! Split a statement that joins unrelated facts, so each one is filed on its own.
//!
//! An export bullet such as "Explored building macOS telemetry utilities and a Tide-gauge mass
//! spec browser tool" holds two facts about two different projects. Filed whole, it lands in
//! one of them. The rules here are deliberately narrow: they split on semicolons, on a
//! shouted AND, on "and" between two clauses that each start with a verb, and on "and"
//! between two objects when only one of them is about the note's subject. Lists such as
//! "ChatGPT, Gemini and Claude" and relative clauses such as "who is an engineer and lives in
//! Braga" stay whole.

/// Verbs that start a statement about the owner, such as "Plays piano".
const VERBS: &[&str] = &[
    "is",
    "was",
    "has",
    "had",
    "works",
    "worked",
    "lives",
    "lived",
    "studies",
    "studied",
    "plays",
    "played",
    "speaks",
    "spoke",
    "likes",
    "liked",
    "prefers",
    "uses",
    "used",
    "explored",
    "explores",
    "built",
    "builds",
    "led",
    "leads",
    "wants",
    "plans",
    "planned",
    "joined",
    "left",
    "moved",
    "founded",
    "created",
    "creates",
    "wrote",
    "writes",
    "runs",
    "ran",
    "enjoys",
    "enjoyed",
    "completed",
    "started",
    "finished",
    "won",
    "wins",
    "received",
    "accepted",
    "attended",
    "teaches",
    "taught",
    "manages",
    "managed",
    "owns",
    "volunteers",
    "volunteered",
    "develops",
    "developed",
    "designed",
    "designs",
    "researches",
    "researched",
    "considered",
    "considers",
    "learns",
    "learned",
    "reviews",
    "reviewed",
    "mentors",
    "mentored",
    "supports",
    "supported",
    "helps",
    "helped",
    "coaches",
    "coached",
    "advises",
    "advised",
    "organises",
    "organizes",
    "organised",
    "organized",
    "presents",
    "presented",
    "placed",
    "visits",
    "visited",
    "loves",
    "loved",
];
/// Words that open a noun phrase, so "and a Tide-gauge tool" names a second object.
const DETERMINERS: [&str; 8] = [
    "a", "an", "the", "some", "several", "two", "three", "another",
];
/// Words that open a relative clause: what follows "and" belongs to it.
const RELATIVE: [&str; 4] = ["who", "which", "that", "whose"];
/// Words too general to tell one subject from another.
const GENERAL: [&str; 10] = [
    "project", "projects", "tool", "tools", "app", "the", "and", "for", "with", "new",
];

fn tokens(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}
fn lower_words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}
fn is_verb(word: &str) -> bool {
    let w = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    VERBS.contains(&w.as_str())
}
/// How many leading words form the statement's verb, such as "Explored building".
fn head(words: &[&str]) -> usize {
    words
        .iter()
        .take(3)
        .take_while(|w| {
            let l = w.to_lowercase();
            is_verb(w) || (l.len() > 5 && (l.ends_with("ing") || l.ends_with("ed")))
        })
        .count()
}
fn sentence(text: &str) -> String {
    let t = text.trim().trim_end_matches([',', ';']).trim();
    let mut c = t.chars();
    let mut out = match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => return String::new(),
    };
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}
fn mentions(text: &str, subject: &[String]) -> bool {
    let words = lower_words(text);
    subject.iter().any(|s| words.contains(s))
}

/// One piece of a split statement. `about` is a new subject when the piece is about something
/// other than the note's subject, such as another project.
#[derive(Debug, PartialEq)]
pub struct Piece {
    pub claim: String,
    pub about: Option<String>,
}

/// The subject a piece names after its verb: "Explored building macOS telemetry utilities."
/// is about "macOS telemetry utilities". None for "the docs" or a single word.
fn object(claim: &str) -> Option<String> {
    let words = tokens(claim.trim_end_matches(['.', '!', '?']));
    let rest = &words[head(&words)..];
    let rest = match rest.first().map(|w| w.to_lowercase()) {
        Some(a) if a == "a" || a == "an" => &rest[1..],
        Some(a)
            if matches!(
                a.as_str(),
                "the" | "its" | "their" | "his" | "her" | "our" | "my" | "it" | "them"
            ) =>
        {
            return None;
        }
        _ => rest,
    };
    (rest.len() >= 2).then(|| rest.iter().take(5).copied().collect::<Vec<_>>().join(" "))
}

/// Split a claim into single facts. `subject` is the note the claim was meant for.
pub fn split(claim: &str, subject: &str) -> Vec<Piece> {
    let subject: Vec<String> = lower_words(subject)
        .into_iter()
        .filter(|w| w.len() >= 3 && !GENERAL.contains(&w.as_str()))
        .collect();
    let mut clauses = vec![];
    for (part, shared) in clauses_of(claim) {
        clauses.extend(
            and_split(&part, &subject)
                .into_iter()
                .map(|(c, objects)| (c, objects || shared)),
        );
    }
    if clauses.len() < 2 {
        return vec![Piece {
            claim: claim.trim().to_owned(),
            about: None,
        }];
    }
    // A piece moves to its own note only when another piece stays with the subject.
    let any_about = !subject.is_empty() && clauses.iter().any(|(c, _)| mentions(c, &subject));
    clauses
        .into_iter()
        .map(|(claim, object_split)| {
            let about = (any_about && object_split && !mentions(&claim, &subject))
                .then(|| object(&claim))
                .flatten();
            Piece { claim, about }
        })
        .collect()
}

/// Split on "; " and a shouted " AND " when every part is a clause of its own:
/// (piece, whether it shares its verb with another piece).
fn clauses_of(claim: &str) -> Vec<(String, bool)> {
    let mut out = vec![(claim.trim().to_owned(), false)];
    for sep in ["; ", " AND "] {
        out = out
            .into_iter()
            .flat_map(|(c, shared)| {
                let parts: Vec<&str> = c.split(sep).collect();
                if parts.len() > 1 && parts.iter().all(|p| tokens(p).len() >= 2) {
                    let lead = tokens(parts[0]);
                    let h = &lead[..head(&lead)];
                    parts
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            let w = tokens(p);
                            // "Explored X AND a Tide-gauge tool": the object shares the verb.
                            let objects = !h.is_empty()
                                && parts[1..].iter().any(|p| {
                                    let w = tokens(p);
                                    head(&w) == 0 && !is_verb(w[0])
                                });
                            if i > 0 && !h.is_empty() && head(&w) == 0 && !is_verb(w[0]) {
                                (sentence(&format!("{} {p}", h.join(" "))), objects)
                            } else {
                                (sentence(p), objects)
                            }
                        })
                        .collect::<Vec<_>>()
                } else {
                    vec![(c, shared)]
                }
            })
            .collect();
    }
    out
}

/// Split one clause on " and ": (piece, whether it was split between two objects).
fn and_split(clause: &str, subject: &[String]) -> Vec<(String, bool)> {
    let text = clause.trim();
    let words = tokens(text);
    if words
        .iter()
        .any(|w| RELATIVE.contains(&w.to_lowercase().trim_matches(',')))
    {
        return vec![(text.to_owned(), false)];
    }
    let h = head(&words);
    for (i, w) in words.iter().enumerate() {
        if *w != "and" || i == 0 || i + 1 >= words.len() {
            continue;
        }
        let left = words[..i].join(" ");
        let right = words[i + 1..].join(" ");
        let right_words = &words[i + 1..];
        // "Plays piano and speaks Japanese": two clauses about the owner.
        if h > 0 && i >= 3 && right_words.len() >= 3 && is_verb(right_words[0]) {
            let mut rest = and_split(&right, subject);
            let mut out = vec![(sentence(&left), false)];
            out.append(&mut rest);
            return out;
        }
        // "Explored building X and a Tide-gauge tool": two objects, one of them the subject.
        // "and its tests" refers back to the first object.
        let refers_back = matches!(
            right_words[0].to_lowercase().as_str(),
            "its" | "their" | "his" | "her" | "them" | "it" | "our" | "my"
        );
        // Only a noun phrase is a second object: "and reviews EditR designs" is a clause.
        let noun = DETERMINERS.contains(&right_words[0].to_lowercase().as_str())
            || right_words[0]
                .chars()
                .next()
                .is_some_and(char::is_uppercase);
        if h > 0
            && noun
            && !is_verb(right_words[0])
            && !refers_back
            && !subject.is_empty()
            && i >= h + 2
            && right_words.len() >= 2
            && mentions(&left, subject) != mentions(&right, subject)
        {
            let verb = words[..h].join(" ");
            let right = format!("{verb} {right}");
            let mut out = vec![(sentence(&left), true)];
            out.extend(
                and_split(&right, subject)
                    .into_iter()
                    .map(|(c, _)| (c, true)),
            );
            return out;
        }
    }
    vec![(sentence(text), false)]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn claims(claim: &str, subject: &str) -> Vec<(String, Option<String>)> {
        split(claim, subject)
            .into_iter()
            .map(|p| (p.claim, p.about))
            .collect()
    }
    #[test]
    fn splits_unrelated_objects_and_clauses() {
        assert_eq!(
            claims(
                "Explored building macOS telemetry utilities and an Tide-gauge data viewer tool",
                "Tide-gauge data viewer"
            ),
            [
                (
                    "Explored building macOS telemetry utilities.".to_owned(),
                    Some("macOS telemetry utilities".to_owned())
                ),
                (
                    "Explored building an Tide-gauge data viewer tool.".to_owned(),
                    None
                ),
            ]
        );
        assert_eq!(
            claims(
                "Explored macOS telemetry utilities AND a Tide-gauge browser",
                "Tide-gauge"
            ),
            [
                (
                    "Explored macOS telemetry utilities.".to_owned(),
                    Some("macOS telemetry utilities".to_owned())
                ),
                ("Explored a Tide-gauge browser.".to_owned(), None),
            ]
        );
        assert_eq!(
            claims("Plays the piano and speaks fluent Japanese.", "Profile"),
            [
                ("Plays the piano.".to_owned(), None),
                ("Speaks fluent Japanese.".to_owned(), None)
            ]
        );
        assert_eq!(claims("Uses Vim; prefers dark themes", "Profile").len(), 2);
        // A clause after "and" is not a second object, whatever the subject.
        for subject in ["EditR", "Priya"] {
            assert_eq!(
                claims("Is Alex's mentor and reviews EditR designs.", subject),
                [
                    ("Is Alex's mentor.".to_owned(), None),
                    ("Reviews EditR designs.".to_owned(), None)
                ]
            );
        }
    }
    #[test]
    fn keeps_lists_and_relative_clauses_whole() {
        for (claim, subject) in [
            (
                "EditR now syncs memories from ChatGPT, Gemini and Claude.",
                "EditR",
            ),
            (
                "Has a brother, Leo, who is an engineer and lives in Braga.",
                "Profile",
            ),
            ("Likes salt and pepper on everything.", "Profile"),
            ("Built EditR's sync engine and its tests.", "EditR"),
            ("Iris and Theo.", "Case competition"),
            ("Built a robot and won.", "Robot"),
        ] {
            assert_eq!(split(claim, subject).len(), 1, "{claim}");
        }
    }
}
