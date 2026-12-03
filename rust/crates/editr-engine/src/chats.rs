//! Saved WavR chats in `_chats/` inside the memory folder, one Markdown file per chat, in a
//! subfolder per project.
//!
//! A chat file is readable on its own: a title, then each message with its sender and time.
//! A one-line comment before each message keeps what EditR needs to continue the chat, such as
//! the message's number and whether an owner, a connected AI or an on-device AI sent it:
//!
//! ```text
//! <!-- wavr {"id":3,"sender":"Codex","kind":"ai","date":"2026-11-26T03:20:00Z"} -->
//! **Codex** · 26 Nov 2026, 14:20
//!
//! The message as written.
//! ```
//!
//! The files sit outside the memory folders, so AIs cannot read them through EditR's tools.
//! They are kept in History and moved with the memory folder like notes.
use anyhow::{Context, Result, bail, ensure};
use editr_core::storage::{CHATS, Store, atomic, parse, render, to_trash};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::Path};

const MARK: &str = "<!-- wavr ";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Post {
    pub id: u64,
    pub sender: String,
    pub message: String,
    pub date: String,
    /// owner, ai or onDevice, as WavR names them.
    pub kind: String,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Meta {
    id: String,
    title: String,
    #[serde(default)]
    project: String,
    created: String,
    updated: String,
    #[serde(default)]
    participants: Vec<String>,
}

fn slug(text: &str, fallback: &str) -> String {
    let s = crate::organize::slug(text);
    if s.is_empty() { fallback.to_owned() } else { s }
}
fn clean(text: &str, what: &str, max: usize) -> Result<String> {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    ensure!(
        t.chars().count() <= max,
        "Keep the {what} under {max} characters"
    );
    Ok(t)
}
fn path_for(meta: &Meta) -> String {
    let file = format!(
        "{}-{}.md",
        slug(&meta.title, "chat"),
        &meta.id[..8.min(meta.id.len())]
    );
    if meta.project.is_empty() {
        format!("{CHATS}/{file}")
    } else {
        format!("{CHATS}/{}/{file}", slug(&meta.project, "project"))
    }
}

/// Every chat file: (vault-relative path, text).
fn files(s: &Store) -> Result<Vec<(String, String)>> {
    let mut out = vec![];
    for (rel, path) in s.files()? {
        if rel.starts_with(&format!("{CHATS}/")) && rel.ends_with(".md") {
            out.push((rel, fs::read_to_string(path)?));
        }
    }
    Ok(out)
}
fn read(text: &str) -> Result<(Meta, Vec<Post>)> {
    let (meta, body) = parse(text)?;
    let meta: Meta = serde_yaml::from_value(meta.into()).context("Chat details are missing")?;
    let mut posts: Vec<Post> = vec![];
    for block in body.split(MARK).skip(1) {
        let Some((head, rest)) = block.split_once(" -->") else {
            continue;
        };
        #[derive(Deserialize)]
        struct Head {
            id: u64,
            sender: String,
            kind: String,
            date: String,
        }
        let Ok(head) = serde_json::from_str::<Head>(head.trim()) else {
            continue;
        };
        // Skip the "**Sender** · time" line; the rest is the message.
        let rest = rest.trim_start_matches('\n');
        let message = rest.split_once('\n').map_or("", |(_, m)| m);
        posts.push(Post {
            id: head.id,
            sender: head.sender,
            message: message.trim_matches('\n').to_owned(),
            date: head.date,
            kind: head.kind,
        });
    }
    Ok((meta, posts))
}
fn write(meta: &Meta, posts: &[Post]) -> Result<String> {
    let mut body = format!("# {}\n", meta.title);
    for p in posts {
        let head = json!({"id": p.id, "sender": p.sender, "kind": p.kind, "date": p.date});
        let when = chrono::DateTime::parse_from_rfc3339(&p.date)
            .map(|d| {
                d.with_timezone(&chrono::Local)
                    .format("%-d %b %Y, %H:%M")
                    .to_string()
            })
            .unwrap_or_else(|_| p.date.clone());
        // A message line that looks like a record marker would split the message on reading.
        let message = p.message.replace(MARK, "<!--  wavr ");
        body.push_str(&format!(
            "\n{MARK}{head} -->\n**{}** · {when}\n\n{}\n",
            p.sender,
            message.trim()
        ));
    }
    render(
        &serde_yaml::to_value(meta)?
            .as_mapping()
            .cloned()
            .unwrap_or_default(),
        &body,
    )
}
fn find(s: &Store, id: &str) -> Result<(String, Meta, Vec<Post>)> {
    for (rel, text) in files(s)? {
        if let Ok((meta, posts)) = read(&text)
            && meta.id == id
        {
            return Ok((rel, meta, posts));
        }
    }
    bail!("That chat is no longer saved")
}
/// Write a chat to the file its title and project call for, removing a file it moved from.
fn store(s: &Store, old: Option<&str>, meta: &Meta, posts: &[Post]) -> Result<String> {
    let rel = path_for(meta);
    let target = s.resolve(&rel, false)?;
    if old != Some(rel.as_str()) {
        ensure!(!target.exists(), "Another chat already uses that name");
    }
    atomic(&target, write(meta, posts)?.as_bytes(), 0o644)?;
    if let Some(old) = old.filter(|o| *o != rel) {
        let from = s.resolve(old, false)?;
        editr_core::platform::remove_file(&from)?;
        // Leave no empty project folder behind.
        if let Some(dir) = from.parent()
            && dir.file_name().is_some_and(|n| n != CHATS)
            && fs::read_dir(dir)?.next().is_none()
        {
            fs::remove_dir(dir)?;
        }
    }
    Ok(rel)
}
fn summary(rel: &str, meta: &Meta, posts: &[Post]) -> Value {
    json!({"id": meta.id, "title": meta.title, "project": meta.project, "path": rel,
        "created": meta.created, "updated": meta.updated, "posts": posts.len(),
        "participants": meta.participants})
}

pub fn run(s: &Store, cmd: &str, a: &Value) -> Result<Value> {
    let opt = |k: &str| a.get(k).and_then(Value::as_str);
    let req = |k: &str| opt(k).with_context(|| format!("Missing {k}"));
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let result = match cmd {
        "chats list" => {
            let mut list: Vec<Value> = files(s)?
                .iter()
                .filter_map(|(rel, text)| {
                    let (meta, posts) = read(text).ok()?;
                    Some(summary(rel, &meta, &posts))
                })
                .collect();
            list.sort_by(|a, b| b["updated"].as_str().cmp(&a["updated"].as_str()));
            return Ok(json!(list));
        }
        "chats read" => {
            let (rel, meta, posts) = find(s, req("id")?)?;
            let mut v = summary(&rel, &meta, &posts);
            v["messages"] = json!(posts);
            return Ok(v);
        }
        "chats save" => {
            let input: Value =
                serde_json::from_str(req("content")?).context("Chat input must be JSON")?;
            let posts: Vec<Post> = serde_json::from_value(input["posts"].clone())
                .context("Chat messages are missing")?;
            ensure!(!posts.is_empty(), "There is nothing in this chat to save");
            let title = clean(input["title"].as_str().unwrap_or(""), "title", 120)?;
            ensure!(!title.is_empty(), "Give the chat a title");
            let project = clean(input["project"].as_str().unwrap_or(""), "project name", 80)?;
            let mut participants: Vec<String> = vec![];
            for p in &posts {
                if p.kind != "owner" && !participants.contains(&p.sender) {
                    participants.push(p.sender.clone());
                }
            }
            // Saving a chat that was continued updates the same file.
            let existing = input["id"].as_str().and_then(|id| find(s, id).ok());
            let meta = Meta {
                id: input["id"]
                    .as_str()
                    .filter(|_| existing.is_some())
                    .map(str::to_owned)
                    .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
                title,
                project,
                created: existing
                    .as_ref()
                    .map_or_else(|| now.clone(), |(_, m, _)| m.created.clone()),
                updated: now,
                participants,
            };
            let rel = store(
                s,
                existing.as_ref().map(|(r, _, _)| r.as_str()),
                &meta,
                &posts,
            )?;
            json!({"id": meta.id, "path": rel})
        }
        "chats rename" | "chats move" => {
            let (rel, mut meta, posts) = find(s, req("id")?)?;
            if cmd == "chats rename" {
                meta.title = clean(req("title")?, "title", 120)?;
                ensure!(!meta.title.is_empty(), "Give the chat a title");
            } else {
                meta.project = clean(opt("project").unwrap_or(""), "project name", 80)?;
            }
            meta.updated = now;
            json!({"id": meta.id, "path": store(s, Some(&rel), &meta, &posts)?})
        }
        "chats rename-project" => {
            let from = req("from")?;
            let to = clean(opt("to").unwrap_or(""), "project name", 80)?;
            let mut moved = 0;
            for (rel, text) in files(s)? {
                let Ok((mut meta, posts)) = read(&text) else {
                    continue;
                };
                if meta.project == from {
                    meta.project = to.clone();
                    store(s, Some(&rel), &meta, &posts)?;
                    moved += 1;
                }
            }
            json!({"moved": moved})
        }
        "chats delete" => {
            let (rel, _, _) = find(s, req("id")?)?;
            to_trash(&s.resolve(&rel, false)?)?;
            if let Some(dir) = Path::new(&rel).parent()
                && dir != Path::new(CHATS)
            {
                let dir = s.resolve(dir.to_str().unwrap_or(CHATS), false)?;
                if fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_none()) {
                    fs::remove_dir(dir)?;
                }
            }
            json!({"deleted": rel})
        }
        _ => bail!("Unknown command: {cmd}"),
    };
    s.sync(&format!("user: {cmd}"))?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chats_round_trip_through_markdown() {
        let meta = Meta {
            id: "0c25feb3-2211-494e-846a-7cfe93f5bce7".into(),
            title: "Windows port".into(),
            project: "EditR".into(),
            created: "2026-11-26T03:00:00Z".into(),
            updated: "2026-11-26T03:05:00Z".into(),
            participants: vec!["Codex".into()],
        };
        let posts = vec![
            Post {
                id: 1,
                sender: "You".into(),
                message: "Make a Windows version.".into(),
                date: "2026-11-26T03:00:00Z".into(),
                kind: "owner".into(),
            },
            Post {
                id: 2,
                sender: "Codex".into(),
                message: "Plan:\n\n1. Engine first.\n<!-- wavr {\"id\":9} -->\n2. Then the app."
                    .into(),
                date: "2026-11-26T03:01:00Z".into(),
                kind: "ai".into(),
            },
        ];
        let text = write(&meta, &posts).unwrap();
        assert!(text.contains("# Windows port\n") && text.contains("**Codex** · "));
        let (back, read_posts) = read(&text).unwrap();
        assert_eq!(back.title, "Windows port");
        assert_eq!(read_posts.len(), 2);
        assert_eq!(read_posts[0], posts[0]);
        assert!(
            read_posts[1]
                .message
                .starts_with("Plan:\n\n1. Engine first.")
        );
        assert!(read_posts[1].message.ends_with("2. Then the app."));
        assert_eq!(path_for(&meta), "_chats/editr/windows-port-0c25feb3.md");
    }
}
