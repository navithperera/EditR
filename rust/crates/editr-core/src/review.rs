use crate::storage::*;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use similar::{ChangeTag, TextDiff};
use std::{fs, path::Path};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone)]
pub struct Proposal {
    pub proposal_id: Uuid,
    pub target_path: String,
    pub action: String,
    pub source_ai: String,
    pub reason: String,
    pub base_sha256: Option<String>,
    pub created_at: String,
    /// The earlier proposal this one replaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<Uuid>,
    /// The later proposal that replaced this one. A replaced proposal is hidden from review
    /// and removed when its replacement is approved or rejected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<Uuid>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Conflict {
    pub id: Uuid,
    pub target_path: String,
    pub existing: String,
    pub incoming: String,
    pub source_ai: String,
    pub base_sha256: Option<String>,
}
impl Store {
    pub fn note_path(&self, path: &str) -> Result<std::path::PathBuf> {
        let p = self.resolve(path, false)?;
        ensure!(
            is_memory_path(path),
            "Choose a visible Markdown file in profile, projects, knowledge or journal"
        );
        Ok(p)
    }
    pub fn raw(&self, path: &str) -> Result<Option<String>> {
        match fs::read_to_string(self.resolve(path, false)?) {
            Ok(x) => Ok(Some(x)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    pub fn put(&self, path: &str, content: Option<&str>) -> Result<()> {
        let p = self.note_path(path)?;
        match content {
            Some(s) => {
                parse(s)?;
                let text = vault_text(&p, path, s)?;
                atomic(&p, text.as_bytes(), self.mode(path))?
            }
            None => to_trash(&p)?,
        }
        Ok(())
    }
    pub fn user_write(&self, path: &str, content: Option<&str>, msg: &str) -> Result<Value> {
        self.put(path, content)?;
        self.sync(msg)
    }
    pub fn mutate(
        &self,
        path: &str,
        content: Option<&str>,
        source: &str,
        reason: &str,
        base: Option<&str>,
    ) -> Result<Value> {
        self.change(path, content, source, reason, base, false)
    }
    /// Stage a change for review whatever the write mode, such as a migration's changes.
    pub fn propose(
        &self,
        path: &str,
        content: Option<&str>,
        source: &str,
        reason: &str,
        base: Option<&str>,
    ) -> Result<Value> {
        self.change(path, content, source, reason, base, true)
    }
    fn change(
        &self,
        path: &str,
        content: Option<&str>,
        source: &str,
        reason: &str,
        base: Option<&str>,
        review: bool,
    ) -> Result<Value> {
        ensure!(
            !source.trim().is_empty() && !reason.trim().is_empty(),
            "Source and reason required"
        );
        self.note_path(path)?;
        let old = self.raw(path)?;
        let hash_before = old.as_ref().map(|s| hash(s.as_bytes()));
        if let Some(b) = base {
            ensure!(
                (b == "absent" && hash_before.is_none()) || Some(b) == hash_before.as_deref(),
                "Base version changed"
            )
        }
        ensure!(content.is_some() || old.is_some(), "Note does not exist");
        let new = content
            .map(|s| -> Result<String> {
                let (mut m, b) = parse(s)?;
                if let Some(prior) = &old {
                    for (k, v) in parse(prior)?.0 {
                        if !m.contains_key(&k) {
                            m.insert(k, v);
                        }
                    }
                }
                let title = Path::new(path).file_stem().unwrap().to_string_lossy();
                let mut fence = None;
                let title = b
                    .lines()
                    .filter_map(|line| heading_line(line, &mut fence))
                    .map(|line| line.trim_start_matches('#').trim())
                    .find(|title| !title.is_empty())
                    .unwrap_or(&title);
                for (k, v) in parse(&new_note(path, title, "")?)?.0 {
                    if !m.contains_key(&k) {
                        if k.as_str() == Some("sources") {
                            m.insert(k, serde_yaml::Value::Sequence(vec![]));
                        } else {
                            m.insert(k, v);
                        }
                    }
                }
                m.insert("updated".into(), today().into());
                let sources = m
                    .get_mut("sources")
                    .and_then(|s| s.as_sequence_mut())
                    .context("sources must be a list")?;
                // A change staged for review, such as a format upgrade, adds no memories.
                if !review && !sources.iter().any(|s| s.as_str() == Some(source)) {
                    sources.push(source.into())
                }
                render(&m, b)
            })
            .transpose()?;
        if self.config.write_mode == "direct" && !review {
            self.user_write(path, new.as_deref(), &format!("memory({source}): {reason}"))?;
            return Ok(json!({"applied":true,"path":path}));
        }
        let p = Proposal {
            proposal_id: Uuid::new_v4(),
            target_path: path.into(),
            action: if new.is_none() {
                "delete"
            } else if old.is_none() {
                "create"
            } else {
                "update"
            }
            .into(),
            source_ai: source.into(),
            reason: reason.into(),
            base_sha256: hash_before,
            created_at: chrono::Utc::now().to_rfc3339(),
            supersedes: None,
            superseded_by: None,
        };
        let text = format!(
            "---\n{}---\n{}",
            serde_yaml::to_string(&p)?,
            new.as_deref().unwrap_or("")
        );
        atomic(
            &self.resolve(&format!("_inbox/proposals/{}.md", p.proposal_id), false)?,
            text.as_bytes(),
            0o644,
        )?;
        self.sync(&format!("memory({source}): propose {reason}"))?;
        Ok(serde_json::to_value(p)?)
    }
    /// Mark `old` as replaced by `new`: it leaves the review queue and is removed when `new`
    /// is approved or rejected. Only the AI that staged a proposal can replace it.
    pub fn supersede(&self, old: Uuid, new: Option<Uuid>, source: &str) -> Result<()> {
        let (mut p, body) = self.replaceable(old, source)?;
        let file = self.resolve(&format!("_inbox/proposals/{old}.md"), false)?;
        match new {
            Some(id) => {
                ensure!(id != old, "A proposal cannot replace itself");
                p.superseded_by = Some(id);
                atomic(
                    &file,
                    format!("---\n{}---\n{body}", serde_yaml::to_string(&p)?).as_bytes(),
                    0o644,
                )?;
                // Point the replacement back at what it replaces.
                let new_file = self.resolve(&format!("_inbox/proposals/{id}.md"), false)?;
                let (mut q, new_body) = self.proposal(id)?;
                q.supersedes = Some(old);
                atomic(
                    &new_file,
                    format!("---\n{}---\n{new_body}", serde_yaml::to_string(&q)?).as_bytes(),
                    0o644,
                )?;
            }
            // In Direct Edits the replacement is already applied: withdraw the old proposal.
            None => fs::remove_file(file)?,
        }
        Ok(())
    }
    /// Check that `source` may replace proposal `old`, before staging the replacement.
    pub fn replaceable(&self, old: Uuid, source: &str) -> Result<(Proposal, String)> {
        let (p, body) = self
            .proposal(old)
            .context("No pending proposal with that ID")?;
        ensure!(
            p.source_ai == source,
            "Only {} can replace this proposal",
            p.source_ai
        );
        ensure!(
            p.superseded_by.is_none(),
            "That proposal was already replaced"
        );
        Ok((p, body))
    }
    /// Remove the proposals that `id` replaced, and the ones they replaced in turn.
    fn drop_superseded(&self, id: Uuid) -> Result<()> {
        let dir = self.resolve("_inbox/proposals", false)?;
        let Ok(entries) = fs::read_dir(&dir) else {
            return Ok(());
        };
        let mut gone = vec![];
        for e in entries.flatten() {
            let Some(other) = e
                .path()
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse::<Uuid>().ok())
            else {
                continue;
            };
            if let Ok((p, _)) = self.proposal(other)
                && p.superseded_by == Some(id)
            {
                fs::remove_file(e.path())?;
                gone.push(other);
            }
        }
        for other in gone {
            self.drop_superseded(other)?;
        }
        Ok(())
    }
    pub fn proposal(&self, id: Uuid) -> Result<(Proposal, String)> {
        let raw = self
            .raw(&format!("_inbox/proposals/{id}.md"))?
            .context("Proposal missing")?;
        Self::parse_proposal(id, &raw)
    }
    pub(crate) fn parse_proposal(id: Uuid, raw: &str) -> Result<(Proposal, String)> {
        let (meta, body) = parse(raw)?;
        let p: Proposal = serde_yaml::from_value(meta.into())?;
        ensure!(p.proposal_id == id, "Proposal ID mismatch");
        ensure!(
            matches!(p.action.as_str(), "create" | "update" | "delete"),
            "Invalid proposal action"
        );
        Ok((p, body.into()))
    }
    pub fn diff(&self, id: Uuid) -> Result<Value> {
        let (p, new) = self.proposal(id)?;
        self.note_path(&p.target_path)?;
        let old = self.raw(&p.target_path)?.unwrap_or_default();
        let hunks=TextDiff::from_lines(&old,&new).iter_all_changes().map(|c|json!({"kind":match c.tag(){ChangeTag::Equal=>"equal",ChangeTag::Insert=>"insert",ChangeTag::Delete=>"delete"},"old_line":c.old_index().map(|n|n+1),"new_line":c.new_index().map(|n|n+1),"text":c.value()})).collect::<Vec<_>>();
        Ok(json!({"proposal":p,"old":old,"new":new,"hunks":hunks}))
    }
    pub fn review(&self, id: Uuid, approve: bool, override_text: Option<&str>) -> Result<Value> {
        let file = self.resolve(&format!("_inbox/proposals/{id}.md"), false)?;
        let original = match fs::read(&file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return self.sync("user: refresh proposals");
            }
            Err(e) => return Err(e.into()),
        };
        let (p, new) = Self::parse_proposal(id, std::str::from_utf8(&original)?)?;
        if let Some(by) = p.superseded_by {
            ensure!(
                !approve,
                "This proposal was replaced by {by}. Review that one instead."
            );
        }
        let incoming = (p.action != "delete").then_some(override_text.unwrap_or(&new));
        let mut write = false;
        let msg = if approve {
            self.note_path(&p.target_path)?;
            let old = self.raw(&p.target_path)?;
            // Older versions could apply the edit and leave its proposal in the queue.
            write = old.as_deref() != incoming;
            if write {
                ensure!(
                    old.as_ref().map(|s| hash(s.as_bytes())) == p.base_sha256,
                    "Note changed since proposal was created"
                );
                ensure!(
                    (p.action == "create") == old.is_none(),
                    "Proposal action disagrees with current note"
                );
            }
            format!("memory({}): {}", p.source_ai, p.reason)
        } else {
            format!("user: reject proposal {id}")
        };
        // Withdraw the proposal atomically. Keep the original inode available for rollback
        // even if the write fails because the volume is full.
        let withdrawn =
            tempfile::NamedTempFile::new_in(file.parent().context("Proposal directory")?)?
                .into_temp_path();
        match fs::rename(&file, &withdrawn) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return self.sync("user: refresh proposals");
            }
            Err(e) => return Err(e.into()),
        }
        if write && let Err(error) = self.put(&p.target_path, incoming) {
            withdrawn
                .persist(&file)
                .context("Restoring pending proposal")?;
            return Err(error);
        }
        drop(withdrawn);
        self.drop_superseded(id)?;
        self.sync(&msg)
    }
    pub fn conflicts(&self) -> Result<Vec<Conflict>> {
        if !self.files_allowed("_inbox/conflicts.md")? {
            return Ok(vec![]);
        }
        let raw = match fs::read(self.resolve("_inbox/conflicts.md", false)?) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e.into()),
        };
        // A damaged record is reported by `sync` and doesn't hide the others.
        Ok(Self::parse_conflicts(&String::from_utf8_lossy(&raw))
            .flatten()
            .collect())
    }
    pub(crate) fn parse_conflicts(raw: &str) -> impl Iterator<Item = Result<Conflict>> {
        raw.lines()
            .filter_map(|l| {
                l.strip_prefix("<!-- editr-conflict ")
                    .and_then(|s| s.strip_suffix(" -->"))
            })
            .map(|s| Ok(serde_json::from_str(s)?))
    }
    pub fn add_conflict(&self, path: &str, incoming: &str, source: &str) -> Result<Uuid> {
        self.note_path(path)?;
        let old = self.raw(path)?;
        let hash_before = old.as_ref().map(|s| hash(s.as_bytes()));
        if let Some(c) = self.conflicts()?.into_iter().find(|c| {
            c.target_path == path && c.incoming == incoming && c.base_sha256 == hash_before
        }) {
            return Ok(c.id);
        }
        let c = Conflict {
            id: Uuid::new_v4(),
            target_path: path.into(),
            existing: old.unwrap_or_default(),
            incoming: incoming.into(),
            source_ai: source.into(),
            base_sha256: hash_before,
        };
        let p = self.resolve("_inbox/conflicts.md", false)?;
        let mut raw = fs::read_to_string(&p)?;
        raw.push_str(&format!(
            "\n<!-- editr-conflict {} -->\n",
            serde_json::to_string(&c)?
                .replace('<', "\\u003c")
                .replace('>', "\\u003e")
        ));
        atomic(&p, raw.as_bytes(), 0o644)?;
        self.sync("memory: log conflict")?;
        Ok(c.id)
    }
    pub fn resolve_conflict(
        &self,
        id: Uuid,
        resolution: &str,
        custom: Option<&str>,
    ) -> Result<Value> {
        let c = self
            .conflicts()?
            .into_iter()
            .find(|c| c.id == id)
            .context("Conflict missing")?;
        match resolution {
            "keep_existing" => {}
            "use_incoming" | "custom" => {
                ensure!(
                    self.raw(&c.target_path)?.map(|s| hash(s.as_bytes())) == c.base_sha256,
                    "Target changed since conflict"
                );
                let text = if resolution == "custom" {
                    custom.context("Custom text required")?.to_owned()
                } else {
                    let (meta, previous) = parse(&c.existing)?;
                    let body = with_history(&c.incoming, previous, &today());
                    if meta.is_empty() {
                        new_note(&c.target_path, &c.target_path, &body)?
                    } else {
                        render(&meta, &body)?
                    }
                };
                self.put(&c.target_path, Some(&text))?
            }
            _ => bail!("Unknown resolution"),
        }
        let p = self.resolve("_inbox/conflicts.md", false)?;
        let raw = fs::read_to_string(&p)?;
        let text = raw
            .split_inclusive('\n')
            .filter(|l| {
                !(l.starts_with("<!-- editr-conflict ") && l.contains(&format!("\"id\":\"{id}\"")))
            })
            .collect::<String>();
        atomic(&p, text.as_bytes(), 0o644)?;
        self.sync("user: resolve conflict")
    }
}

/// A note as written by EditR for Windows to a vault that may also open on a Mac: UTF-8 without a
/// byte-order mark, in the line endings the note already uses (LF for a new note), and, for a new
/// note, a name both systems can store. The Mac writes the text as it is, as it always has.
fn vault_text<'a>(
    file: &std::path::Path,
    path: &str,
    text: &'a str,
) -> Result<std::borrow::Cow<'a, str>> {
    if !cfg!(windows) {
        let _ = (file, path);
        return Ok(text.into());
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    match fs::read(file) {
        Ok(old) => {
            let crlf = old.windows(2).any(|w| w == b"\r\n");
            Ok(if crlf && !text.contains('\r') {
                text.replace('\n', "\r\n").into()
            } else {
                text.into()
            })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            ensure!(
                path.split('/').all(crate::paths::portable_name),
                "Names can't contain < > : \" | ? * or end in a dot or space, and can't be a device name such as CON, so the note opens on Windows and the Mac"
            );
            Ok(text.into())
        }
        Err(e) => Err(e.into()),
    }
}
