//! The memories that match what the owner just said in a chat, for the AIs EditR runs there.
//!
//! Every AI in a chat reads the others' replies, so all of them share one access level, listed
//! in Settings as [`CHATS`]. The owner can raise or lower it like any other AI's.
use crate::access::Access;
use anyhow::{Result, ensure};
use editr_core::storage::Store;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The name chats' access level is listed under.
pub const CHATS: &str = "editr chats";
/// Longest message searched with, in bytes. The start and end say most.
const LONGEST: usize = 4096;
/// Words that say nothing about which memory is meant.
const COMMON: &str = " a about after again all also am an and any anything are as ask at be because been before being but by can \
could did do does doing done don for from get give go going good got had has have having he hello help her here hey hi him his \
how i if in into is isn it its just know let like ll look made make many maybe me mean mine more most much my need no not now of off \
ok okay on one only or other our out over please re really right s said say see she should show so some something sure t tell than \
thank thanks that the their them then there these they thing things think this those to too try up us use ve very want was way we \
well were what when where which while who why will with would write yeah yes you your ";

/// The words worth searching for, in order, once each.
fn telling(text: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.chars().count() > 1 && !COMMON.contains(&format!(" {w} ")))
        .filter(|w| seen.insert(w.clone()))
        .take(24)
        .collect()
}
/// At most `LONGEST` bytes: the start and the end of a long message.
fn shortened(text: &str) -> String {
    if text.len() <= LONGEST {
        return text.to_owned();
    }
    let (mut head, mut tail) = (LONGEST / 2, text.len() - LONGEST / 2);
    while !text.is_char_boundary(head) {
        head -= 1;
    }
    while !text.is_char_boundary(tail) {
        tail += 1;
    }
    format!("{} {}", &text[..head], &text[tail..])
}

/// Up to `limit` statements for the message. A short follow-up, such as "and her address?", is
/// searched together with the owner's `earlier` message.
pub fn find(s: &mut Store, message: &str, earlier: &str, limit: usize) -> Result<Value> {
    ensure!(limit <= 20, "Ask for at most 20 memories");
    let access = Access::client(s, CHATS)?;
    let mut words = telling(&shortened(message));
    if !words.is_empty() && words.len() < 3 {
        for word in telling(&shortened(earlier)) {
            if !words.contains(&word) {
                words.push(word);
            }
        }
    }
    if words.is_empty() || limit == 0 {
        return Ok(json!([]));
    }
    let mut hits = json!(s.search_at(&words.join(" "), None, limit, access.level)?);
    access.redact(&mut hits);
    let found = hits.as_array().cloned().unwrap_or_default();
    Ok(json!(
        found
            .iter()
            .map(|h| json!({"path": h["path"], "title": h["title"], "heading": h["heading"], "text": h["text"]}))
            .collect::<Vec<_>>()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_telling_words_are_searched() {
        assert_eq!(
            telling("What should I get my sister for her birthday?"),
            ["sister", "birthday"]
        );
        assert!(telling("hello, can you help me with this please").is_empty());
        assert_eq!(telling("Lamp lamp LAMP"), ["lamp"]);
    }
    #[test]
    fn a_long_message_is_cut_on_character_boundaries() {
        let text = "é".repeat(6000);
        assert!(shortened(&text).len() <= LONGEST + 1);
    }
}
