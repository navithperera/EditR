//! What an agent reads at the start of every conversation. It stays small whatever the vault
//! holds: the owner's preferences, the memory map, a short protocol and open questions.
//! Profile sections and notes are read on demand with `read_note`.
use crate::access::Access;
use anyhow::Result;
use editr_core::map::{Node, render};
use editr_core::storage::{Store, parse};
use serde_json::{Value, json};

/// The protocol for MCP clients. The server applies `.editrignore`, computes base hashes and
/// files facts; AGENTS.md keeps the full protocol for agents that edit files directly.
pub const PROTOCOL: &str = include_str!("../resources/AGENTS-mcp.md");

fn prune(nodes: &mut Vec<Node>, access: &Access) {
    for node in nodes.iter_mut() {
        node.notes.retain(|n| access.sees(&n.path));
        prune(&mut node.children, access);
    }
    nodes.retain(|n| n.total() > 0);
}

/// How many open questions the overview carries.
pub const QUESTIONS: usize = 8;

/// Weak notes turned into questions an agent can ask naturally: notes with a single fact, then
/// notes marked `confidence: inferred`, most recently updated first. Profile and journal notes
/// are left out: the profile is broad, and a journal entry is complete as it stands.
pub fn open_questions(s: &Store, access: &Access) -> Result<Vec<Value>> {
    let rows: Vec<(String, String)> = s
        .db()?
        .prepare(
            "SELECT path, title FROM notes WHERE note_type NOT IN ('profile', 'journal')
             AND path NOT LIKE 'profile/%' AND path NOT LIKE 'journal/%'
             ORDER BY updated DESC, path",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut single = vec![];
    let mut inferred = vec![];
    for (path, title) in rows {
        let Some(raw) = s.raw(&path)? else { continue };
        let Some(visible) = access.filter(&path, &raw) else {
            continue;
        };
        let (meta, _) = parse(&visible)?;
        let statements = editr_core::statement::bullets(&visible);
        let Some(first) = statements.first() else {
            continue;
        };
        let guessed = meta.get("confidence").and_then(|v| v.as_str()) == Some("inferred");
        if statements.len() == 1 {
            single.push(json!({"path": path, "title": title, "reason": "one fact",
                "statement": first.text,
                "question": format!("What else should I know about {title}? So far: {}", first.text)}));
        } else if guessed {
            inferred.push(json!({"path": path, "title": title, "reason": "inferred",
                "statement": first.text,
                "question": format!("Is this right about {title}? {}", first.text)}));
        }
    }
    Ok(single.into_iter().chain(inferred).take(QUESTIONS).collect())
}

pub fn build(s: &Store, access: &Access) -> Result<Value> {
    let preferences = s
        .raw("profile/preferences.md")
        .ok()
        .flatten()
        .and_then(|raw| access.filter("profile/preferences.md", &raw))
        .map(|raw| parse(&raw).map(|(_, body)| body.trim().to_owned()))
        .transpose()?;
    let mut map = editr_core::map::build(&s.db()?)?;
    prune(&mut map, access);
    Ok(json!({
        "protocol": PROTOCOL,
        "preferences": preferences,
        "memory_map": render(&map),
        "open_questions": open_questions(s, access)?,
        "next": "Read a note, or one section of it, with read_note(path, section) when the conversation needs it. The map lists every note and profile section.",
    }))
}
