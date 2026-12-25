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

use editr_core::chat_log::{END, Log, MARK, REV};
use std::io::Write;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Post {
    pub id: u64,
    pub sender: String,
    pub message: String,
    pub date: String,
    /// owner, ai or onDevice, as WavR names them.
    pub kind: String,
    /// Files and pictures added to the message. The app keeps their copies outside the memory
    /// folder, named by hash; the chat file records only what they were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    /// Said in Live voice and written down by speech recognition.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spoken: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer_to: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helpers: Vec<Helper>,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Helper {
    id: String,
    parent: Option<String>,
    task: String,
    status: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Attachment {
    pub name: String,
    /// picture, text, document or other.
    pub kind: String,
    pub size: u64,
    pub sha256: String,
}

impl Attachment {
    fn check(&self) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty()
                && self.name.chars().count() <= 255
                && !self.name.contains(['\n', '\r', '/']),
            "An attached file's name is invalid"
        );
        ensure!(
            ["picture", "text", "document", "other"].contains(&self.kind.as_str()),
            "An attached file's kind is invalid"
        );
        ensure!(
            self.sha256.len() == 64 && self.sha256.bytes().all(|b| b.is_ascii_hexdigit()),
            "An attached file's hash is invalid"
        );
        Ok(())
    }
    /// The line a person reading the chat file sees: "📎 notes.pdf (1.2 MB)".
    fn line(&self) -> String {
        format!("{FILE}{} ({})", self.name, size(self.size))
    }
}

const FILE: &str = "📎 ";

/// Bytes for people: "820 KB", "1.4 MB".
fn size(bytes: u64) -> String {
    match bytes {
        b if b < 1000 => format!("{b} bytes"),
        b if b < 1_000_000 => format!("{} KB", b.div_ceil(1000)),
        b => format!("{:.1} MB", b as f64 / 1_000_000.0),
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Meta {
    #[serde(default = "main_branch")]
    branch: String,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    pins: Vec<u64>,
    id: String,
    title: String,
    #[serde(default)]
    project: String,
    created: String,
    updated: String,
    #[serde(default)]
    participants: Vec<String>,
    /// Folders the chat's AIs could read, as absolute paths; offered again when continued.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    folders: Vec<String>,
    /// The AIs EditR ran in the chat, so continuing it brings them back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    members: Vec<Member>,
}

/// An AI EditR ran in a chat: which app or model, its settings, and its own conversation's id,
/// so a continued chat carries on with the same AIs remembering what was said.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Member {
    name: String,
    /// claude, codex, gemini, apple or lmstudio.
    engine: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    model: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    effort: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    search: bool,
    /// The AI app's conversation id, and the working folder it was started in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    session: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    folder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cleared_through: Option<u64>,
}

fn main_branch() -> String {
    "main".into()
}
impl Member {
    fn check(&self) -> Result<()> {
        let short = |v: &str, n: usize| v.chars().count() <= n && !v.contains(['\n', '\r']);
        ensure!(
            !self.name.trim().is_empty() && short(&self.name, 64),
            "A chat member needs a short name"
        );
        ensure!(
            ["claude", "codex", "gemini", "apple", "lmstudio"].contains(&self.engine.as_str()),
            "A chat member's engine must be claude, codex, gemini, apple or lmstudio"
        );
        ensure!(
            short(&self.model, 200) && short(&self.effort, 40) && short(&self.session, 200),
            "A chat member's settings are too long"
        );
        ensure!(
            self.folder.is_empty() || (self.folder.starts_with('/') && short(&self.folder, 1024)),
            "A chat member's folder must be a full path"
        );
        Ok(())
    }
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
            // One that isn't text is left out here, and reported by Check Up.
            if let Ok(text) = String::from_utf8(fs::read(path)?) {
                out.push((rel, text));
            }
        }
    }
    Ok(out)
}
fn read(text: &str) -> Result<(Meta, Vec<Post>)> {
    let log = Log::read(text)?;
    Ok((
        serde_json::from_value(log.meta)?,
        decode(&log.branches[&log.active]),
    ))
}
fn decode(blocks: &[&str]) -> Vec<Post> {
    let mut posts: Vec<Post> = vec![];
    for block in blocks {
        let Some((head, rest)) = block.split_once(" -->") else {
            continue;
        };
        #[derive(Deserialize)]
        struct Head {
            id: u64,
            sender: String,
            kind: String,
            date: String,
            #[serde(default)]
            attachments: Vec<Attachment>,
            #[serde(default)]
            spoken: bool,
            answer_to: Option<u64>,
            original: Option<String>,
            usage: Option<Value>,
            #[serde(default)]
            helpers: Vec<Helper>,
        }
        let Ok(head) = serde_json::from_str::<Head>(head.trim()) else {
            continue;
        };
        // Skip the "**Sender** · time" line; the rest is the message.
        let rest = rest.trim_start_matches('\n');
        let mut message = rest
            .split_once('\n')
            .map_or("", |(_, m)| m)
            .trim_matches('\n')
            .to_owned();
        // The readable lines naming the files close the message; they aren't part of it.
        for file in head.attachments.iter().rev() {
            let line = file.line();
            if let Some(before) = message.strip_suffix(&line) {
                message = before.trim_end_matches('\n').to_owned();
            }
        }
        posts.push(Post {
            id: head.id,
            sender: head.sender,
            message,
            date: head.date,
            kind: head.kind,
            attachments: head.attachments,
            spoken: head.spoken,
            answer_to: head.answer_to,
            original: head.original,
            usage: head.usage,
            helpers: head.helpers,
        });
    }
    posts
}
fn write(meta: &Meta, posts: &[Post]) -> Result<String> {
    let mut body = format!("# {}\n", meta.title);
    for p in posts {
        let mut head = json!({"id": p.id, "sender": p.sender, "kind": p.kind, "date": p.date});
        if !p.attachments.is_empty() {
            head["attachments"] = json!(p.attachments);
        }
        if p.spoken {
            head["spoken"] = json!(true);
        }
        if let Some(id) = p.answer_to {
            head["answer_to"] = json!(id);
        }
        if !p.helpers.is_empty() {
            head["helpers"] = json!(p.helpers);
        }
        if let Some(usage) = &p.usage {
            head["usage"] = usage.clone();
        }
        if let Some(original) = &p.original {
            head["original"] = json!(original);
        }
        // Neither user text nor attachment names can close or open the JSON comment.
        let head = head
            .to_string()
            .replace('<', r"\u003c")
            .replace('>', r"\u003e");
        let when = chrono::DateTime::parse_from_rfc3339(&p.date)
            .map(|d| {
                d.with_timezone(&chrono::Local)
                    .format("%-d %b %Y, %H:%M")
                    .to_string()
            })
            .unwrap_or_else(|_| p.date.clone());
        // A message line that looks like a record marker would split the message on reading.
        let message = p
            .message
            .replace(MARK, "<!--  wavr ")
            .replace("<!-- editr-revision ", "<!--  editr-revision ")
            .replace("<!-- editr-end -->", "<!--  editr-end -->");
        let files: Vec<String> = p.attachments.iter().map(Attachment::line).collect();
        let text = [message.trim().to_owned(), files.join("\n")]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        body.push_str(&format!(
            "\n{MARK}{head} -->\n**{}** · {when}\n\n{text}\n",
            p.sender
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
    if let Some(old) = old {
        let source = s.resolve(old, false)?;
        let previous = fs::read_to_string(&source)?;
        let log = Log::read(&previous)?;
        ensure!(log.meta["id"] == meta.id, "Chat changed while saving");
        let base = if log.branches.contains_key(&meta.branch) {
            &meta.branch
        } else {
            &log.active
        };
        ensure!(
            log.branches.len() < 128 || log.branches.contains_key(&meta.branch),
            "Too many branches"
        );
        let prior = decode(&log.branches[base]);
        let keep = prior.iter().zip(posts).take_while(|(a, b)| a == b).count();
        let suffix = write(meta, &posts[keep..])?;
        let (_, body) = parse(&suffix)?;
        let messages = body.split_once('\n').map_or("", |(_, s)| s);
        let head = json!({"meta":meta,"base":base,"keep":keep})
            .to_string()
            .replace('<', r"\u003c")
            .replace('>', r"\u003e");
        let update = format!("{REV}{head} -->\n{messages}{END}\n");
        if old == rel {
            let mut file = fs::OpenOptions::new().append(true).open(&target)?;
            file.write_all(update.as_bytes())?;
        } else {
            atomic(&target, (previous + &update).as_bytes(), 0o644)?;
        }
    } else {
        atomic(&target, write(meta, posts)?.as_bytes(), 0o644)?;
    }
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
    json!({"branch":meta.branch,"pinned":meta.pinned,"pins":meta.pins,"id": meta.id, "title": meta.title, "project": meta.project, "path": rel,
        "created": meta.created, "updated": meta.updated, "posts": posts.len(),
        "participants": meta.participants, "folders": meta.folders, "members": meta.members})
}

// Cleanup must fail closed even when an older branch, an inactive vault or an
// excluded chat can't be read. Normal chat display can tolerate partial records.
fn collect_attachments(
    vault: &Path,
    hashes: &mut std::collections::BTreeSet<String>,
) -> Result<()> {
    ensure!(vault.symlink_metadata()?.is_dir(), "Missing vault");
    let folder = vault.join(CHATS);
    match folder.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        info => ensure!(info?.is_dir(), "Invalid chat folder"),
    }
    let mut stack = vec![folder];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                stack.push(path);
                continue;
            }
            ensure!(kind.is_file(), "Unexpected link or special file");
            if !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("md"))
            {
                continue;
            }
            let text = fs::read_to_string(path)?;
            let log = Log::read(&text)?;
            serde_json::from_value::<Meta>(log.meta)?;
            ensure!(
                text.split(REV).skip(1).all(|part| part.contains(END)),
                "Incomplete chat revision"
            );
            for blocks in log.branches.values() {
                let posts = decode(blocks);
                ensure!(
                    !posts.is_empty() && posts.len() == blocks.len(),
                    "Incomplete chat"
                );
                for post in posts {
                    for file in post.attachments {
                        file.check()?;
                        hashes.insert(file.sha256);
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn run(s: &Store, cmd: &str, a: &Value) -> Result<Value> {
    let opt = |k: &str| a.get(k).and_then(Value::as_str);
    let req = |k: &str| opt(k).with_context(|| format!("Missing {k}"));
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let result = match cmd {
        // Every attachment a saved chat in any memory folder still names, so the app can delete
        // copies nothing uses. Folders that can't be read count as using everything: the app
        // then deletes nothing.
        "chats attachments" => {
            let mut hashes = std::collections::BTreeSet::new();
            let complete = s
                .config
                .vaults
                .iter()
                .all(|vault| collect_attachments(&vault.path, &mut hashes).is_ok());
            return Ok(json!({"sha256": hashes, "complete": complete}));
        }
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
        "chats search" => {
            ensure!(
                opt("client").is_none() && opt("client_id").is_none(),
                "Desktop search only"
            );
            let terms = req("query")?
                .split_whitespace()
                .take(16)
                .map(|word| format!("\"{}\"*", word.replace('"', "\"\"")))
                .collect::<Vec<_>>();
            if terms.is_empty() {
                return Ok(json!([]));
            }
            let db = s.db()?;
            let mut stmt=db.prepare("SELECT chat,post,date,title,sender,message FROM chat_search WHERE chat_search MATCH ? ORDER BY rank LIMIT 100")?;
            let hits=stmt.query_map([terms.join(" AND ")],|r|Ok(json!({"chat":r.get::<_,String>(0)?,"post":r.get::<_,i64>(1)?,"date":r.get::<_,String>(2)?,"title":r.get::<_,String>(3)?,"sender":r.get::<_,String>(4)?,"message":r.get::<_,String>(5)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
            return Ok(json!(hits));
        }
        "chats read" => {
            let (rel, meta, posts) = find(s, req("id")?)?;
            let mut v = summary(&rel, &meta, &posts);
            let mut posts = posts;
            if opt("originals") == Some("desktop") {
                let raw = fs::read_to_string(s.resolve(&rel, false)?)?;
                let log = Log::read(&raw)?;
                v["branches"] = json!(log.order);
                if let Some(branch) = opt("branch") {
                    posts = decode(log.branches.get(branch).context("Unknown branch")?);
                    v["branch"] = json!(branch);
                    if branch != log.active {
                        v["pins"] = log.pins[branch].clone();
                        for member in v["members"].as_array_mut().into_iter().flatten() {
                            member["session"] = json!("");
                            member["folder"] = json!("");
                        }
                    }
                }
            }
            if opt("originals") != Some("desktop") {
                for post in &mut posts {
                    post.original = None;
                    post.usage = None;
                    post.helpers.clear();
                }
            }
            v["messages"] = json!(posts);
            return Ok(v);
        }
        "chats save" => {
            let input: Value =
                serde_json::from_str(req("content")?).context("Chat input must be JSON")?;
            let posts: Vec<Post> = serde_json::from_value(input["posts"].clone())
                .context("Chat messages are missing")?;
            ensure!(!posts.is_empty(), "There is nothing in this chat to save");
            for p in &posts {
                ensure!(
                    p.attachments.len() <= 10,
                    "A message can have up to 10 files"
                );
                p.attachments.iter().try_for_each(Attachment::check)?;
                ensure!(
                    p.helpers.len() <= 32
                        && p.helpers.iter().all(|h| h.id.len() <= 120
                            && h.task.len() <= 160
                            && h.status.len() <= 30
                            && h.parent.as_ref().is_none_or(|s| s.len() <= 120)),
                    "Invalid helper summary"
                );
            }
            let folders: Vec<String> = match input.get("folders") {
                Some(v) if !v.is_null() => serde_json::from_value(v.clone())
                    .context("Chat folders must be a list of paths")?,
                _ => vec![],
            };
            ensure!(folders.len() <= 5, "A chat can read up to 5 folders");
            for f in &folders {
                // A full path on a Mac (/…) or on Windows (C:\…).
                let full = f.starts_with('/') || f.as_bytes().get(1..3) == Some(b":\\".as_slice());
                ensure!(
                    full && f.chars().count() <= 1024 && !f.contains(['\n', '\r']),
                    "A chat folder must be a full path"
                );
            }
            let members: Vec<Member> = match input.get("members") {
                Some(v) if !v.is_null() => serde_json::from_value(v.clone())
                    .context("Chat members must be a list of AIs")?,
                _ => vec![],
            };
            ensure!(members.len() <= 12, "A chat can keep up to 12 AIs");
            members.iter().try_for_each(Member::check)?;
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
            let previous = existing.as_ref().map(|(_, m, _)| m);
            let branch = input["branch"]
                .as_str()
                .map(str::to_owned)
                .or_else(|| previous.map(|m| m.branch.clone()))
                .unwrap_or_else(main_branch);
            ensure!(
                branch == "main" || uuid::Uuid::parse_str(&branch).is_ok(),
                "Invalid branch"
            );
            let meta = Meta {
                branch,
                pinned: input["pinned"]
                    .as_bool()
                    .unwrap_or_else(|| previous.is_some_and(|m| m.pinned)),
                pins: if let Some(value) = input.get("pins") {
                    serde_json::from_value(value.clone())?
                } else {
                    previous.map(|m| m.pins.clone()).unwrap_or_default()
                },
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
                folders,
                members,
            };
            let rel = store(
                s,
                existing.as_ref().map(|(r, _, _)| r.as_str()),
                &meta,
                &posts,
            )?;
            json!({"id": meta.id, "path": rel})
        }
        "chats pin" => {
            ensure!(opt("_client").is_none(), "Desktop pinning only");
            let pinned = req("pinned")?.parse::<bool>()?;
            let (rel, mut meta, posts) = find(s, req("id")?)?;
            if meta.pinned == pinned {
                return Ok(json!({"id": meta.id, "path": rel}));
            }
            meta.pinned = pinned;
            json!({"id": meta.id, "path": store(s, Some(&rel), &meta, &posts)?})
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
            branch: main_branch(),
            pinned: false,
            pins: vec![],
            id: "0c25feb3-2211-494e-846a-7cfe93f5bce7".into(),
            title: "Windows port".into(),
            project: "EditR".into(),
            created: "2026-11-26T03:00:00Z".into(),
            updated: "2026-11-26T03:05:00Z".into(),
            participants: vec!["Codex".into()],
            folders: vec![],
            members: vec![],
        };
        let posts = vec![
            Post {
                id: 1,
                sender: "You".into(),
                message: "Make a Windows version.".into(),
                date: "2026-11-26T03:00:00Z".into(),
                kind: "owner".into(),
                attachments: vec![],
                spoken: false,
                answer_to: Some(42),
                usage: None,
                helpers: vec![],
                original: Some("Notes --> <!-- wavr sample".into()),
            },
            Post {
                id: 2,
                sender: "Codex".into(),
                message: "Plan:\n\n1. Engine first.\n<!-- wavr {\"id\":9} -->\n2. Then the app."
                    .into(),
                date: "2026-11-26T03:01:00Z".into(),
                kind: "ai".into(),
                attachments: vec![],
                spoken: false,
                answer_to: None,
                usage: None,
                helpers: vec![],
                original: None,
            },
        ];
        let text = write(&meta, &posts).unwrap();
        assert!(text.contains("# Windows port\n") && text.contains("**Codex** · "));
        let (back, read_posts) = read(&text).unwrap();
        assert_eq!(read_posts[0].original, posts[0].original);
        assert_eq!(read_posts[0].answer_to, Some(42));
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

    #[test]
    fn attachments_round_trip_and_read_as_lines() {
        let meta = Meta {
            branch: main_branch(),
            pinned: false,
            pins: vec![],
            id: "4d3c2b1a-2211-494e-846a-7cfe93f5bce7".into(),
            title: "Files".into(),
            project: String::new(),
            created: "2026-12-06T03:00:00Z".into(),
            updated: "2026-12-06T03:05:00Z".into(),
            participants: vec![],
            folders: vec!["/Users/me/Projects/Site".into()],
            members: vec![Member {
                name: "Claude".into(),
                engine: "claude".into(),
                model: "opus".into(),
                effort: "high".into(),
                search: true,
                session: "8f0c-session".into(),
                folder: "/private/var/folders/x/T/editr-chat-1".into(),
                cleared_through: Some(41),
            }],
        };
        let file = |name: &str, kind: &str, size: u64| Attachment {
            name: name.into(),
            kind: kind.into(),
            size,
            sha256: "ab".repeat(32),
        };
        let posts = vec![
            Post {
                id: 1,
                sender: "You".into(),
                message: "What's in these?\n📎 not a file line".into(),
                date: "2026-12-06T03:00:00Z".into(),
                kind: "owner".into(),
                attachments: vec![
                    file("chart.png", "picture", 1_400_000),
                    file("notes.pdf", "document", 820),
                ],
                spoken: false,
                answer_to: None,
                usage: None,
                helpers: vec![],
                original: None,
            },
            Post {
                id: 2,
                sender: "You".into(),
                message: String::new(),
                date: "2026-12-06T03:01:00Z".into(),
                kind: "owner".into(),
                attachments: vec![file("log.txt", "text", 12_345)],
                spoken: true,
                answer_to: None,
                usage: None,
                helpers: vec![],
                original: None,
            },
            Post {
                id: 3,
                sender: "Claude".into(),
                message: "A chart and some notes.".into(),
                date: "2026-12-06T03:02:00Z".into(),
                kind: "ai".into(),
                attachments: vec![],
                spoken: false,
                answer_to: None,
                usage: None,
                helpers: vec![],
                original: None,
            },
        ];
        let text = write(&meta, &posts).unwrap();
        assert!(text.contains("📎 chart.png (1.4 MB)\n📎 notes.pdf (820 bytes)"));
        assert!(text.contains("📎 log.txt (13 KB)"));
        let (back_meta, back) = read(&text).unwrap();
        assert_eq!(back, posts);
        assert_eq!(back_meta.folders, meta.folders);
        assert_eq!(back_meta.members, meta.members);
        let mut bad = meta.members[0].clone();
        bad.engine = "shell".into();
        assert!(bad.check().is_err());
        // Posts without files, or typed, are written as before; spoken ones say so.
        assert!(!text.contains("\"attachments\":[]"));
        assert_eq!(text.matches("\"spoken\":true").count(), 1);
        assert!(!text.contains("\"spoken\":false"));
        for bad in [
            file("a/b.png", "picture", 1),
            file("a.png", "virus", 1),
            Attachment {
                sha256: "zz".repeat(32),
                ..file("a.png", "picture", 1)
            },
        ] {
            assert!(bad.check().is_err());
        }
    }
}
