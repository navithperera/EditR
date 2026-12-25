//! What each connected AI may see.
//!
//! A statement can carry a sensitivity level in its tag, `_(chatgpt · personal)_`, and a whole
//! note can set `sensitivity: personal` or `private` in its frontmatter. Each MCP client gets
//! a level in Settings; it sees statements and notes up to that level. The app and the
//! command line act for the owner and see everything.
//!
//! Commands filter what they return. As a second line of defence, [`Access::redact`] walks
//! any reply and removes entries for hidden notes and text from hidden statements.
use anyhow::{Result, ensure};
use editr_core::statement::{Tag, level, tag};
use editr_core::storage::{Store, parse};
use serde_json::Value;
use std::collections::BTreeSet;

/// The lowercase name a client is listed under.
pub fn client_key(name: &str) -> String {
    let key = name.trim().to_lowercase();
    if key.is_empty() {
        "unknown".into()
    } else {
        key
    }
}

/// A note's own level from its `sensitivity` frontmatter. A note whose frontmatter can't be
/// read counts as private, since its level can't be known.
pub fn note_level(raw: &str) -> usize {
    parse(raw)
        .ok()
        .map(|(meta, _)| editr_core::statement::note_level(&meta))
        .unwrap_or(2)
}
fn line_level(line: &str) -> usize {
    tag(line).map_or(0, |t| level(Tag::parse(t).sensitivity.as_deref()))
}

pub struct Access {
    /// The client's name, or None for the owner.
    pub client: Option<String>,
    /// The most sensitive level visible: 0 normal, 1 personal, 2 private.
    pub level: usize,
    hidden_paths: BTreeSet<String>,
    hidden_texts: Vec<String>,
}
impl Access {
    pub fn owner() -> Self {
        Access {
            client: None,
            level: 2,
            hidden_paths: BTreeSet::new(),
            hidden_texts: vec![],
        }
    }
    /// The access for an MCP client, registering it at the default level on first use.
    pub fn client(s: &mut Store, name: &str) -> Result<Self> {
        Self::capped(s, name, None)
    }
    /// A client's access, lowered to `cap` when one is given: never raised. Another Mac asks
    /// with the level of the AI it is asking for, so that AI sees no more there than here.
    pub fn capped(s: &mut Store, name: &str, cap: Option<&str>) -> Result<Self> {
        let key = client_key(name);
        if !s.config.clients.contains_key(&key) {
            let default = s.config.default_access.clone();
            s.config.clients.insert(key.clone(), default);
            s.save()?;
        }
        let own = level(s.config.clients.get(&key).map(String::as_str));
        let level = cap.map_or(own, |c| own.min(level(Some(c))));
        let mut access = Access {
            client: Some(key),
            level,
            hidden_paths: BTreeSet::new(),
            hidden_texts: vec![],
        };
        if level < 2 && s.config.active_vault_id.is_some() {
            access.survey(s)?;
        }
        Ok(access)
    }
    /// A desktop draft may use only the lowest level shared by all chats.
    /// No client registration or settings write is needed for a preview.
    pub fn writer(s: &Store) -> Result<Self> {
        let mut access = Self::owner();
        access.level = 0;
        access.survey(s)?;
        Ok(access)
    }
    pub fn restricted(&self) -> bool {
        self.level < 2
    }
    /// Find the notes and statements above this client's level.
    fn survey(&mut self, s: &Store) -> Result<()> {
        for (rel, path) in s.files()? {
            if !editr_core::storage::is_memory_path(&rel) {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(path) else {
                self.hidden_paths.insert(rel);
                continue;
            };
            let keep = |text: String, texts: &mut Vec<String>| {
                if text.chars().count() >= 8 {
                    texts.push(text);
                }
            };
            if note_level(&raw) > self.level {
                self.hidden_paths.insert(rel.clone());
                for b in editr_core::statement::bullets(&raw) {
                    keep(b.text, &mut self.hidden_texts);
                }
            }
            // Tagged lines, wherever they sit, History included.
            for line in raw.lines().filter(|l| line_level(l) > self.level) {
                keep(editr_core::statement::bare(line), &mut self.hidden_texts);
            }
        }
        Ok(())
    }
    pub fn sees(&self, path: &str) -> bool {
        !self.hidden_paths.contains(path)
    }
    /// A note's text without the lines this client may not see, or None for a hidden note.
    pub fn filter(&self, path: &str, raw: &str) -> Option<String> {
        if !self.sees(path) || note_level(raw) > self.level {
            return None;
        }
        Some(
            raw.split_inclusive('\n')
                .filter(|l| line_level(l) <= self.level)
                .collect(),
        )
    }
    /// Refuse to let a client replace or delete text it cannot see.
    pub fn check_write(&self, path: &str, current: Option<&str>) -> Result<()> {
        if let Some(raw) = current {
            ensure!(
                self.filter(path, raw).as_deref() == Some(raw),
                "This note holds memories above your access level. Add facts with reconcile_memory_dump instead of replacing the note."
            );
        }
        Ok(())
    }
    /// Remove hidden notes and hidden statement text from a reply.
    pub fn redact(&self, value: &mut Value) {
        if !self.restricted() {
            return;
        }
        match value {
            Value::Array(items) => {
                items.retain(|v| {
                    v.get("path")
                        .or_else(|| v.get("target_path"))
                        .and_then(Value::as_str)
                        .is_none_or(|p| self.sees(p))
                });
                items.iter_mut().for_each(|v| self.redact(v));
            }
            Value::Object(map) => {
                for (key, v) in map.iter_mut() {
                    if matches!(key.as_str(), "existing_path") {
                        if v.as_str().is_some_and(|p| !self.sees(p)) {
                            *v = Value::String("[hidden]".into());
                        }
                        continue;
                    }
                    self.redact(v);
                }
            }
            Value::String(text) if self.hidden_texts.iter().any(|h| text.contains(h.as_str())) => {
                *text = text
                    .split_inclusive('\n')
                    .filter(|l| !self.hidden_texts.iter().any(|h| l.contains(h.as_str())))
                    .collect();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_note_level_reads_past_a_mark_and_fails_closed() {
        let note = |s: &str| format!("---\ntitle: X\nsensitivity: {s}\n---\n# X\n");
        assert_eq!(note_level(&format!("\u{feff}{}", note("private"))), 2);
        assert_eq!(note_level(&note("Personal")), 1);
        for open in ["normal", "", "null"] {
            assert_eq!(note_level(&note(open)), 0, "{open}");
        }
        for unknown in ["confidential", "privat", "3", "[private]"] {
            assert_eq!(note_level(&note(unknown)), 2, "{unknown}");
        }
    }
    #[test]
    fn filters_lines_and_notes_above_the_level() {
        let mut a = Access::owner();
        a.level = 0;
        let raw = "---\ntitle: X\n---\n# X\n\n- Open. _(chatgpt)_\n- Family. _(chatgpt · personal)_\n- Secret. _(user · private)_\n";
        assert_eq!(
            a.filter("knowledge/x.md", raw).unwrap(),
            "---\ntitle: X\n---\n# X\n\n- Open. _(chatgpt)_\n"
        );
        a.level = 1;
        assert!(a.filter("knowledge/x.md", raw).unwrap().contains("Family"));
        assert!(a.check_write("knowledge/x.md", Some(raw)).is_err());
        let private = "---\nsensitivity: private\n---\n# Y\n";
        assert_eq!(a.filter("knowledge/y.md", private), None);
        a.hidden_paths.insert("knowledge/y.md".into());
        a.hidden_texts.push("Secret.".into());
        let mut reply = serde_json::json!([
            {"path": "knowledge/y.md", "snippet": "y"},
            {"path": "knowledge/x.md", "snippet": "Open\n- Secret.\n"},
        ]);
        a.redact(&mut reply);
        assert_eq!(
            reply,
            serde_json::json!([{"path": "knowledge/x.md", "snippet": "Open\n"}])
        );
    }
}
