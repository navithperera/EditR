//! Reorganizing chosen notes with an AI, with a backup to undo it for one day.
//!
//! The app asks an AI to rewrite, merge or split the notes the owner picked, shows the result,
//! and on Apply sends the new contents here. Before anything is written, the notes as they were
//! are kept in EditR's data folder for this vault, outside the memory folder:
//!
//! ```text
//! VaultData/<vault id>/reorganize/<backup id>.json
//! ```
//!
//! Revert puts every note back as it was, including deleting notes the AI created. Backups
//! older than a day are deleted whenever reorganizations are listed, applied or reverted.
//! History still has every version after that.
use anyhow::{Context, Result, bail, ensure};
use editr_core::storage::{Store, atomic, hash, new_note, parse, render};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

/// How long a backup is kept: a day for a reorganization, a week for a DreamR dream, and a
/// month after replacing every memory with another Mac's.
pub const KEEP_HOURS: i64 = 24;
pub const DREAM_KEEP_HOURS: i64 = 24 * 7;
pub const REPLACE_KEEP_HOURS: i64 = 24 * 30;
fn keep_hours(kind: &str) -> i64 {
    match kind {
        "dream" => DREAM_KEEP_HOURS,
        "replace" => REPLACE_KEEP_HOURS,
        "import" => DREAM_KEEP_HOURS,
        _ => KEEP_HOURS,
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct Change {
    path: String,
    /// The note before; None when the AI created it.
    before: Option<String>,
    /// The note after; None when the AI deleted it.
    after: Option<String>,
}
#[derive(Serialize, Deserialize, Debug)]
struct Backup {
    id: String,
    /// "reorganize" or "dream".
    #[serde(default)]
    kind: String,
    created: String,
    prompt: String,
    ai: String,
    changes: Vec<Change>,
}

fn dir(s: &Store) -> Result<PathBuf> {
    let d = s.data()?.join("reorganize");
    fs::create_dir_all(&d)?;
    Ok(d)
}
fn load(s: &Store, id: &str) -> Result<(PathBuf, Backup)> {
    ensure!(
        !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
        "Unknown backup"
    );
    let p = dir(s)?.join(format!("{id}.json"));
    let bytes = fs::read(&p).context("This backup has expired or was already used")?;
    Ok((p, serde_json::from_slice(&bytes)?))
}
fn expires(created: &str, kind: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(created)
        .map(|d| {
            (d + chrono::Duration::hours(keep_hours(kind)))
                .to_utc()
                .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
        })
        .unwrap_or_default()
}

/// Delete backups past their keeping time (a day, or a week for dreams), and any that can't
/// be read.
pub fn purge(s: &Store) -> Result<usize> {
    let now = chrono::Utc::now();
    let mut removed = 0;
    for entry in fs::read_dir(dir(s)?)? {
        let p = entry?.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let old = fs::read(&p)
            .ok()
            .and_then(|b| serde_json::from_slice::<Backup>(&b).ok())
            .and_then(|b| {
                chrono::DateTime::parse_from_rfc3339(&b.created)
                    .ok()
                    .map(|d| d + chrono::Duration::hours(keep_hours(&b.kind)))
            })
            .is_none_or(|until| until < now);
        if old {
            fs::remove_file(&p)?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// The new file for a note: the AI's text as it is when it has frontmatter, otherwise the
/// note's own frontmatter (or a new note's) around the AI's body.
fn complete(path: &str, before: Option<&str>, text: &str) -> Result<String> {
    if text.trim_start().starts_with("---") {
        parse(text).context(format!("The new {path} has broken frontmatter"))?;
        return Ok(text.to_owned());
    }
    match before {
        Some(old) => {
            let (meta, _) = parse(old)?;
            render(&meta, text)
        }
        None => {
            let title = text
                .lines()
                .find_map(|l| l.strip_prefix("# "))
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    std::path::Path::new(path)
                        .file_stem()
                        .and_then(|x| x.to_str())
                        .unwrap_or("Note")
                        .to_owned()
                });
            new_note(path, &title, text)
        }
    }
}

/// Keep a backup of every note a change touches, outside the memory folder, then write the
/// changes. `changes` holds each path with the note before and after (None: absent). Revert puts
/// the notes back; `reorganize list` shows the backup until it expires.
pub fn record_and_apply(
    s: &Store,
    kind: &str,
    prompt: &str,
    ai: &str,
    changes: Vec<(String, Option<String>, Option<String>)>,
) -> Result<Value> {
    let created = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let backup = Backup {
        id: uuid::Uuid::new_v4().to_string(),
        kind: kind.into(),
        created: created.clone(),
        prompt: prompt.chars().take(2000).collect(),
        ai: ai.chars().take(80).collect(),
        changes: changes
            .into_iter()
            .map(|(path, before, after)| Change {
                path,
                before,
                after,
            })
            .collect(),
    };
    // Keep the backup before writing anything.
    let file = dir(s)?.join(format!("{}.json", backup.id));
    atomic(&file, &serde_json::to_vec(&backup)?, 0o600)?;
    for c in &backup.changes {
        if let Err(e) = s.put(&c.path, c.after.as_deref()) {
            // Put back what was written so far, then report the failure.
            for done in &backup.changes {
                if done.path == c.path {
                    break;
                }
                let _ = s.put(&done.path, done.before.as_deref());
            }
            let _ = fs::remove_file(&file);
            return Err(e.context(format!("Couldn't write {}", c.path)));
        }
    }
    let what = match kind {
        "dream" => "dream over",
        "replace" => "replace memories with",
        "import" => "add memories to",
        _ => "reorganize",
    };
    s.sync(&format!(
        "user: {what} {} notes with {}",
        backup.changes.len(),
        backup.ai
    ))?;
    Ok(json!({
        "id": backup.id, "kind": kind, "created": created,
        "expires": expires(&backup.created, kind),
        "paths": backup.changes.iter().map(|c| &c.path).collect::<Vec<_>>(),
    }))
}

pub fn run(s: &Store, cmd: &str, a: &Value) -> Result<Value> {
    let opt = |k: &str| a.get(k).and_then(Value::as_str);
    let req = |k: &str| opt(k).with_context(|| format!("Missing {k}"));
    purge(s)?;
    match cmd {
        "reorganize list" => {
            let mut list = Vec::new();
            for entry in fs::read_dir(dir(s)?)? {
                let p = entry?.path();
                let Ok(b) = serde_json::from_slice::<Backup>(&fs::read(&p)?) else {
                    continue;
                };
                list.push(json!({
                    "id": b.id, "kind": if b.kind.is_empty() { "reorganize" } else { &b.kind },
                    "created": b.created, "expires": expires(&b.created, &b.kind),
                    "prompt": b.prompt, "ai": b.ai,
                    "paths": b.changes.iter().map(|c| &c.path).collect::<Vec<_>>(),
                }));
            }
            list.sort_by(|x, y| y["created"].as_str().cmp(&x["created"].as_str()));
            Ok(json!(list))
        }
        "reorganize apply" => {
            let input: Value =
                serde_json::from_str(req("content")?).context("Reorganize input must be JSON")?;
            let items = input["changes"]
                .as_array()
                .context("Nothing to reorganize")?;
            ensure!(!items.is_empty(), "The AI suggested no changes");
            ensure!(items.len() <= 200, "Reorganize at most 200 notes at a time");
            let mut changes: Vec<Change> = Vec::new();
            for item in items {
                let path = item["path"].as_str().context("A change has no path")?;
                s.note_path(path)?;
                ensure!(
                    !changes.iter().any(|c| c.path == path),
                    "{path} is changed twice"
                );
                let before = s.raw(path)?;
                if let Some(base) = item["base_sha256"].as_str() {
                    let actual = before
                        .as_deref()
                        .map(|t| hash(t.as_bytes()))
                        .unwrap_or_else(|| "absent".into());
                    ensure!(
                        actual == base,
                        "{path} changed after it was sent to the AI. Reorganize again."
                    );
                }
                let after = match &item["content"] {
                    Value::Null => None,
                    Value::String(text) => Some(complete(path, before.as_deref(), text)?),
                    _ => bail!("The new {path} must be text"),
                };
                if before == after {
                    continue;
                }
                changes.push(Change {
                    path: path.into(),
                    before,
                    after,
                });
            }
            ensure!(!changes.is_empty(), "The AI's version matches your notes");
            let kind = match input["kind"].as_str() {
                Some("dream") => "dream",
                _ => "reorganize",
            };
            let changes = changes
                .into_iter()
                .map(|c| (c.path, c.before, c.after))
                .collect();
            record_and_apply(
                s,
                kind,
                input["prompt"].as_str().unwrap_or(""),
                input["ai"].as_str().unwrap_or("AI"),
                changes,
            )
        }
        "reorganize revert" => {
            let (file, backup) = load(s, req("id")?)?;
            let force = a["force"] == true || opt("force") == Some("true");
            let edited: Vec<&str> = backup
                .changes
                .iter()
                .filter(|c| s.raw(&c.path).ok().flatten() != c.after)
                .map(|c| c.path.as_str())
                .collect();
            if !edited.is_empty() && !force {
                bail!(
                    "Changed since the reorganization: {}. Reverting puts them back as they were before it, losing those changes.",
                    edited.join(", ")
                );
            }
            for c in &backup.changes {
                s.put(&c.path, c.before.as_deref())?;
            }
            s.sync(&format!(
                "user: revert reorganization of {} notes",
                backup.changes.len()
            ))?;
            fs::remove_file(file)?;
            Ok(json!({"reverted": backup.changes.len()}))
        }
        "reorganize discard" => {
            let (file, _) = load(s, req("id")?)?;
            fs::remove_file(file)?;
            Ok(json!({"discarded": true}))
        }
        _ => bail!("Unknown reorganize command"),
    }
}
