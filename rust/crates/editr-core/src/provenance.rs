//! Where each statement came from, kept beside the vault so it travels with it.
//!
//! A note's bullet carries a short tag such as `_(chatgpt · learned 2025-12)_`. The longer
//! evidence (conversation, supporting excerpt, capture date) lives in
//! `_provenance/<note id>.jsonl`, one JSON record per line, so agents can ask for it without
//! every read paying for it. Records are matched to statements by a key computed from the
//! statement's words, so reformatting a bullet or changing its tag keeps its evidence.
use crate::storage::{Store, atomic, hash, parse};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;

/// The folder at the vault root that holds provenance sidecars.
pub const FOLDER: &str = "_provenance";
/// Longest supporting excerpt kept per record, in characters.
pub const EXCERPT_CHARS: usize = 280;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Record {
    /// The statement key, see [`key`].
    pub key: String,
    /// The statement as it was written when the record was made.
    pub statement: String,
    /// The AI or person the statement came from, such as chatgpt, gemini, claude or user.
    pub source: String,
    /// The conversation ID or title the statement came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    /// A short passage from the source that supports the statement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<String>,
    /// The day EditR captured the statement (YYYY-MM-DD).
    pub captured: String,
    /// When the source AI learned the fact, if it said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub learned: Option<String>,
    /// When the fact happened or took effect, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective: Option<String>,
    /// The agent that relayed a statement on someone else's behalf, such as the AI a user
    /// confirmed a fact through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
}

/// A stable key for a statement: its lowercase words, ignoring a bullet marker, punctuation
/// and the trailing provenance tag.
pub fn key(statement: &str) -> String {
    let t = statement.trim();
    let t = t
        .strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .unwrap_or(t);
    let t = match t.rfind(" _(") {
        Some(i) if t.ends_with(")_") => &t[..i],
        _ => t,
    };
    let words = t
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ");
    hash(words.as_bytes())[..16].to_owned()
}

/// Shorten an excerpt to [`EXCERPT_CHARS`] on a word boundary, on one line.
pub fn excerpt(text: &str) -> Option<String> {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return None;
    }
    if flat.chars().count() <= EXCERPT_CHARS {
        return Some(flat);
    }
    let cut: String = flat.chars().take(EXCERPT_CHARS).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    Some(format!("{cut} …"))
}

/// The sidecar name for a note: its frontmatter `id`, or a name derived from its path.
pub fn note_key(path: &str, text: Option<&str>) -> String {
    let id = text
        .and_then(|t| parse(t).ok())
        .and_then(|(meta, _)| meta.get("id").and_then(|v| v.as_str()).map(str::to_owned));
    let clean = |s: &str| {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect::<String>()
    };
    match id
        .map(|i| clean(&i))
        .filter(|i| !i.trim_matches('-').is_empty())
    {
        Some(id) => id,
        None => format!("path-{}", clean(path.trim_end_matches(".md"))),
    }
}

impl Store {
    fn sidecar(&self, note: &str) -> Result<std::path::PathBuf> {
        self.resolve(&format!("{FOLDER}/{note}.jsonl"), false)
    }
    /// All records kept for a note, oldest first.
    pub fn records(&self, note: &str) -> Result<Vec<Record>> {
        let path = self.sidecar(note)?;
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e.into()),
        };
        // Skip a damaged line rather than hide every other record.
        Ok(text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect())
    }
    /// Add records for a note, skipping any already kept.
    pub fn record(&self, note: &str, new: &[Record]) -> Result<()> {
        if new.is_empty() {
            return Ok(());
        }
        let mut all = self.records(note)?;
        let before = all.len();
        for r in new {
            if !all.contains(r) {
                all.push(r.clone());
            }
        }
        if all.len() == before {
            return Ok(());
        }
        let mut text = String::new();
        for r in &all {
            text.push_str(&serde_json::to_string(r)?);
            text.push('\n');
        }
        atomic(&self.sidecar(note)?, text.as_bytes(), 0o644)
    }
    /// The records for the statements a memory note holds now, newest first. A note excluded
    /// by `.editrignore` has none.
    pub fn provenance(&self, path: &str) -> Result<Vec<Record>> {
        self.note_path(path)?;
        let raw = self.raw(path)?.context("Note missing")?;
        let keys: std::collections::BTreeSet<String> = parse(&raw)?
            .1
            .lines()
            .filter(|l| {
                let t = l.trim_start();
                t.starts_with("- ") || t.starts_with("* ")
            })
            .map(key)
            .collect();
        let mut records: Vec<Record> = self
            .records(&note_key(path, Some(&raw)))?
            .into_iter()
            .filter(|r| keys.contains(&r.key))
            .collect();
        records.reverse();
        Ok(records)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_ignore_marker_tag_and_punctuation() {
        assert_eq!(
            key("- Led Team 7 to the final. _(chatgpt · 2025-12)_"),
            key("led team 7 to the final")
        );
        assert_ne!(key("Led Team 7"), key("Led Team 8"));
        assert_eq!(note_key("projects/a b.md", None), "path-projects-a-b");
        assert_eq!(
            note_key("x.md", Some("---\nid: abc-1\n---\n# X\n")),
            "abc-1"
        );
        let long = "word ".repeat(100);
        let short = excerpt(&long).unwrap();
        assert!(short.chars().count() <= EXCERPT_CHARS + 2 && short.ends_with('…'));
        assert_eq!(excerpt("  a\n b "), Some("a b".into()));
    }
}
