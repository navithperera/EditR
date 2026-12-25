use crate::{
    DEFAULT_IGNORE, PREVIOUS_PROTOCOLS, VAULT_PROTOCOL,
    paths::checked_path,
    platform,
    protocol::{with_mode, without_mode},
};
use anyhow::{Context, Result, bail, ensure};
use chrono::Utc;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use serde_yaml::Mapping;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use uuid::Uuid;

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}
pub fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
/// A file written beside its destination and not yet in place.
pub struct Staged {
    file: NamedTempFile,
    mode: u32,
}
impl Staged {
    /// Move the staged file into place over `path`, then give it its mode. On Windows a
    /// read-only file at `path` is replaced too, as macOS allows.
    pub fn persist(self, path: &Path) -> Result<()> {
        platform::make_replaceable(path)?;
        self.file.persist(path)?;
        platform::set_mode(path, self.mode)?;
        Ok(())
    }
}
pub fn stage_file(path: &Path, bytes: &[u8], mode: u32) -> Result<Staged> {
    let parent = path.parent().context("Missing parent directory")?;
    fs::create_dir_all(parent)?;
    let mut file = NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    // macOS: the mode is set before the rename, so the file never appears with another mode.
    // Windows: a read-only file is set after it is in place, by `persist`.
    #[cfg(unix)]
    platform::set_mode(file.path(), mode)?;
    file.as_file().sync_all()?;
    Ok(Staged { file, mode })
}
pub fn atomic(path: &Path, bytes: &[u8], mode: u32) -> Result<()> {
    stage_file(path, bytes, mode)?.persist(path)
}
/// Return ATX headings outside backtick and tilde fences. A closing fence must
/// use the opening character and be at least as long as its opener.
pub fn heading_line<'a>(line: &'a str, fence: &mut Option<(char, usize)>) -> Option<&'a str> {
    let text = line.trim_end().trim_start_matches(' ');
    if line.len() - line.trim_start_matches(' ').len() > 3 {
        return None;
    }
    if let Some(ch @ ('`' | '~')) = text.chars().next() {
        let count = text.chars().take_while(|c| *c == ch).count();
        // "```code```" on one line is inline code, not the start of a block.
        let inline = fence.is_none() && ch == '`' && text[count..].contains('`');
        if count >= 3 && !inline {
            match *fence {
                None => *fence = Some((ch, count)),
                Some((open, n)) if open == ch && count >= n && text[count..].trim().is_empty() => {
                    *fence = None
                }
                _ => {}
            }
            return None;
        }
    }
    let n = text.bytes().take_while(|&c| c == b'#').count();
    (fence.is_none() && (1..=6).contains(&n) && text[n..].starts_with(' ')).then_some(text)
}
/// Which lines belong to a fenced code block, its fences included. Headings and bullets there
/// are code. A fence that is never closed marks nothing, so one stray fence can't hide the
/// rest of a note.
pub fn fenced<S: AsRef<str>>(lines: &[S]) -> Vec<bool> {
    let mut out = vec![false; lines.len()];
    let mut fence = None;
    let mut start = 0;
    for (i, line) in lines.iter().enumerate() {
        let inside = fence.is_some();
        heading_line(line.as_ref(), &mut fence);
        match (inside, fence.is_some()) {
            (false, true) => start = i,
            (true, false) => out[start..=i].fill(true),
            _ => {}
        }
    }
    out
}
pub fn parse(text: &str) -> Result<(Mapping, &str)> {
    // Notepad and other Windows editors may start a file with a byte-order mark.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.split_inclusive('\n');
    if lines.next().map(str::trim_end) != Some("---") {
        return Ok((Mapping::new(), text));
    }
    let start = text.find('\n').context("Unclosed frontmatter")? + 1;
    let mut pos = start;
    for line in lines {
        if matches!(line.trim_end(), "---" | "...") {
            let yaml = &text[start..pos];
            return Ok((
                if yaml.trim().is_empty() {
                    Mapping::new()
                } else {
                    serde_yaml::from_str(yaml)?
                },
                &text[pos + line.len()..],
            ));
        }
        pos += line.len();
    }
    bail!("Unclosed YAML frontmatter")
}
pub fn render(meta: &Mapping, body: &str) -> Result<String> {
    Ok(format!(
        "---\n{}---\n{}",
        serde_yaml::to_string(meta)?,
        body
    ))
}
/// Split a note body into its main text and the entries of its `## History` section.
fn split_history(body: &str) -> (String, String) {
    let mut main = String::new();
    let mut entries = String::new();
    let mut inside = false;
    let lines: Vec<&str> = body.split_inclusive('\n').collect();
    for (line, code) in lines.iter().zip(fenced(&lines)) {
        let trimmed = line.trim_end();
        if !code && trimmed == "## History" {
            inside = true;
            continue;
        }
        if inside && !code && (trimmed.starts_with("## ") || trimmed.starts_with("# ")) {
            inside = false;
        }
        if inside {
            entries.push_str(line)
        } else {
            main.push_str(line)
        }
    }
    (main, entries.trim().to_owned())
}

/// Replace a note body with `current` and move the previous passage under one `## History`
/// section, newest first. Earlier history entries are kept, and a leading `# Title` survives.
pub fn with_history(current: &str, previous_body: &str, date: &str) -> String {
    let (main, entries) = split_history(previous_body);
    let main = main.trim();
    let (title, passage) = match main.split_once('\n') {
        Some((first, rest)) if first.starts_with("# ") => (Some(first.trim_end()), rest.trim()),
        None if main.starts_with("# ") => (Some(main), ""),
        _ => (None, main),
    };
    let mut out = String::new();
    let current = current.trim();
    if let Some(title) = title.filter(|_| !current.starts_with("# ")) {
        out.push_str(&format!("{title}\n\n"));
    }
    if passage.is_empty() && entries.is_empty() {
        out.push_str(&format!("{current}\n"));
        return out;
    }
    out.push_str(&format!("{current}\n\n## History\n\n"));
    if !passage.is_empty() {
        out.push_str(&format!("{date} — {passage}\n"));
    }
    if !entries.is_empty() {
        out.push_str(&format!("\n{entries}\n"));
    }
    out
}

/// Topic sections in a note body, with how many statements each holds. `## Related` and
/// `## History` are maintained by EditR and are not topics.
pub fn topic_sections(body: &str) -> Vec<(String, usize)> {
    outline(body).into_iter().map(|(h, n, _)| (h, n)).collect()
}
/// A topic section: heading, statement count, and its `### ` sub-branches with their counts.
pub type SectionOutline = (String, usize, Vec<(String, usize)>);
/// Each topic section with its statement count and its `### ` sub-branches. Statements before
/// the first section come first under an empty heading.
pub fn outline(body: &str) -> Vec<SectionOutline> {
    let mut out: Vec<SectionOutline> = vec![(String::new(), 0, vec![])];
    let mut topic = true;
    let lines: Vec<&str> = body.lines().collect();
    for (line, code) in lines.iter().zip(fenced(&lines)) {
        if code {
            continue;
        }
        if let Some(h) = line.strip_prefix("## ") {
            let h = h.trim();
            topic = !["related", "history"].contains(&h.to_lowercase().as_str());
            if topic {
                out.push((h.to_owned(), 0, vec![]));
            }
            continue;
        }
        if !topic {
            continue;
        }
        let last = out.last_mut().unwrap();
        if let Some(sub) = line.strip_prefix("### ") {
            if !last.0.is_empty() {
                last.2.push((sub.trim().to_owned(), 0));
            }
            continue;
        }
        let t = line.trim();
        if !t.is_empty() && !t.starts_with('#') && !t.starts_with("<!--") {
            last.1 += 1;
            if let Some(sub) = last.2.last_mut() {
                sub.1 += 1;
            }
        }
    }
    if out[0].1 == 0 {
        out.remove(0);
    }
    out
}

/// Move a file to the Trash, where the owner can recover it.
pub fn to_trash(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        let mut trash = trash::TrashContext::default();
        trash.set_delete_method(DeleteMethod::NsFileManager);
        trash.delete(path)?;
    }
    #[cfg(not(target_os = "macos"))]
    trash::delete(path)?;
    Ok(())
}

pub const MEMORY_FOLDERS: [&str; 4] = ["profile", "projects", "knowledge", "journal"];
/// Saved WavR chats, beside the notes but outside the memory folders, so AIs cannot read them
/// through EditR's tools.
pub const CHATS: &str = "_chats";
pub const INBOX_FOLDERS: [&str; 2] = ["_inbox/proposals", "_inbox/dumps"];

pub fn is_memory_path(path: &str) -> bool {
    path.split_once('/')
        .is_some_and(|(folder, _)| MEMORY_FOLDERS.contains(&folder))
        && path.ends_with(".md")
        && path
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.'))
}

fn folder_type(path: &str) -> &str {
    match path.split('/').next() {
        Some("projects") => "project",
        Some("journal") => "journal",
        Some("profile") => "profile",
        _ => "knowledge",
    }
}
pub fn new_note(path: &str, title: &str, body: &str) -> Result<String> {
    let kind = folder_type(path);
    let value = json!({"id":Uuid::new_v4().to_string(),"title":title,"type":kind,"status":"active","tags":[],"created":today(),"updated":today(),"confidence":"verified","sources":["user"]});
    render(&serde_json::from_value(value)?, body)
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Vault {
    pub id: Uuid,
    pub name: String,
    pub path: PathBuf,
    pub is_cloud_synced: bool,
    pub last_opened: String,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub active_vault_id: Option<Uuid>,
    pub vaults: Vec<Vault>,
    pub write_mode: String,
    pub lock_memory_files: bool,
    pub shadow_git_enabled: bool,
    pub enable_menu_bar_utility: bool,
    /// The most sensitive level each MCP client may see, by its lowercase clientInfo name:
    /// normal, personal or private. Clients appear here the first time they connect.
    pub clients: BTreeMap<String, String>,
    /// The level a client gets when it first connects.
    pub default_access: String,
    /// Rank search results by meaning as well as by words, using Apple's on-device model.
    pub semantic_search: bool,
    /// How much each MCP client is given when it reads a note: brief, standard or full.
    /// Notes are always saved in full; this only changes what a client reads.
    pub detail: BTreeMap<String, String>,
    /// The detail level for clients without their own.
    pub default_detail: String,
    /// How long, in seconds, an AI app's permission request waits for an answer in EditR
    /// before the app shows its own prompt.
    pub permission_wait: u64,
    /// What explains a permission request in plain words: apple (Apple Intelligence on this
    /// Mac), apps (the owner's installed AI command-line tools) or wavr (the AI in the room).
    pub explainer: String,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            active_vault_id: None,
            vaults: vec![],
            write_mode: "approval".into(),
            lock_memory_files: false,
            shadow_git_enabled: true,
            enable_menu_bar_utility: false,
            clients: BTreeMap::new(),
            default_access: "normal".into(),
            semantic_search: false,
            detail: BTreeMap::new(),
            default_detail: "standard".into(),
            permission_wait: 60,
            explainer: "apple".into(),
        }
    }
}
/// Whether a folder is inside a cloud service's synced folder: iCloud Drive, Google Drive,
/// Dropbox or OneDrive, on macOS or Windows.
pub fn cloud(p: &Path) -> bool {
    let s = format!("{}/", p.display()).to_lowercase();
    // Windows paths use backslashes.
    let s = if cfg!(windows) {
        s.replace('\\', "/")
    } else {
        s
    };
    let mac = [
        "/library/cloudstorage/",
        "/google drive",
        "/mobile documents/",
        "/dropbox/",
        "/onedrive/",
    ];
    // Windows' own folder names for Google Drive, iCloud and OneDrive for work.
    let windows: &[&str] = if cfg!(windows) {
        &["/my drive/", "/iclouddrive/", "/onedrive - "]
    } else {
        &[]
    };
    mac.iter().chain(windows).any(|x| s.contains(x))
}
pub struct Store {
    pub home: PathBuf,
    pub config: Config,
    /// Free bytes history needs on its disk before it saves a new entry. Below this, memories
    /// and the index are still saved, and the changes wait in `pending_history` until there's
    /// room, so a full disk can't leave history half-written.
    pub history_reserve: u64,
    _lock: fs::File,
}
/// 500 MB: room for Git's objects and its own temporary files, with plenty to spare.
pub const HISTORY_RESERVE: u64 = 500 * 1024 * 1024;
impl Store {
    pub fn open(home: PathBuf) -> Result<Self> {
        fs::create_dir_all(&home)?;
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(home.join("config.lock"))?;
        fs2::FileExt::lock_exclusive(&lock)?;
        let config = match fs::read(home.join("config.json")) {
            Ok(b) => serde_json::from_slice(&b)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(e) => return Err(e.into()),
        };
        Ok(Self {
            home,
            config,
            history_reserve: HISTORY_RESERVE,
            _lock: lock,
        })
    }
    pub fn save(&self) -> Result<()> {
        atomic(
            &self.home.join("config.json"),
            &serde_json::to_vec_pretty(&self.config)?,
            0o600,
        )
    }
    pub fn vault(&self) -> Result<&Vault> {
        self.config
            .vaults
            .iter()
            .find(|v| Some(v.id) == self.config.active_vault_id)
            .context("Choose a vault first")
    }
    pub fn root(&self) -> Result<&Path> {
        Ok(&self.vault()?.path)
    }
    pub fn data(&self) -> Result<PathBuf> {
        let p = self
            .home
            .join("VaultData")
            .join(self.vault()?.id.to_string());
        fs::create_dir_all(&p)?;
        Ok(p)
    }
    fn ignore(&self) -> Result<Gitignore> {
        let root = self.root()?;
        let p = checked_path(root, Path::new(".editrignore"))?;
        let mut builder = GitignoreBuilder::new(root);
        builder.case_insensitive(true)?;
        if p.exists()
            && let Some(e) = builder.add(p)
        {
            return Err(e.into());
        }
        Ok(builder.build()?)
    }
    pub fn files_allowed(&self, rel: &str) -> Result<bool> {
        let path = checked_path(self.root()?, Path::new(rel))?;
        Ok(!self
            .ignore()?
            .matched_path_or_any_parents(&path, path.is_dir())
            .is_ignore())
    }
    pub fn resolve(&self, rel: &str, allow_private: bool) -> Result<PathBuf> {
        let p = checked_path(self.root()?, Path::new(rel))?;
        ensure!(
            allow_private
                || !self
                    .ignore()?
                    .matched_path_or_any_parents(&p, p.is_dir())
                    .is_ignore(),
            "Path is excluded by .editrignore"
        );
        Ok(p)
    }
    pub fn init(&mut self, path: &Path, name: &str) -> Result<Vault> {
        fs::create_dir_all(path)?;
        let path = crate::platform::canonicalize(path)?;
        let home = crate::platform::canonicalize(&self.home)?;
        ensure!(
            !home.starts_with(&path) && !path.starts_with(&home),
            "Vault and Application Support must be separate"
        );
        if let Some(v) = self.config.vaults.iter().find(|v| v.path == path) {
            let id = v.id;
            self.switch(id)?;
            return Ok(self.vault()?.clone());
        }
        for dir in MEMORY_FOLDERS.into_iter().chain(INBOX_FOLDERS) {
            fs::create_dir_all(checked_path(&path, Path::new(dir))?)?
        }
        for (rel, data) in [
            ("AGENTS.md", VAULT_PROTOCOL.to_owned()),
            (".editrignore", DEFAULT_IGNORE.into()),
            (
                "_inbox/conflicts.md",
                include_str!("../resources/vault/_inbox/conflicts.md").into(),
            ),
            (
                "profile/core.md",
                new_note("profile/core.md", "Core profile", "# Core profile\n")?,
            ),
            (
                "profile/preferences.md",
                new_note("profile/preferences.md", "Preferences", "# Preferences\n")?,
            ),
        ] {
            let target = checked_path(&path, Path::new(rel))?;
            if !target.exists() {
                atomic(&target, data.as_bytes(), 0o644)?
            }
        }
        let v = Vault {
            id: Uuid::new_v4(),
            name: name.into(),
            is_cloud_synced: cloud(&path),
            path,
            last_opened: Utc::now().to_rfc3339(),
        };
        let index = checked_path(&v.path, Path::new("INDEX.md"))?;
        if index.exists() && !fs::read_to_string(&index)?.starts_with("<!-- EditR index -->") {
            let backup = checked_path(&v.path, Path::new("pre-editr-index.md"))?;
            ensure!(
                !backup.exists(),
                "Move the existing INDEX.md to a unique name before adopting this vault"
            );
            fs::rename(&index, backup)?;
        }
        self.config.vaults.push(v.clone());
        self.switch(v.id)?;
        Ok(v)
    }
    pub fn switch(&mut self, id: Uuid) -> Result<()> {
        let v = self
            .config
            .vaults
            .iter_mut()
            .find(|v| v.id == id)
            .context("Unknown vault")?;
        v.last_opened = Utc::now().to_rfc3339();
        if v.is_cloud_synced {
            self.config.lock_memory_files = false
        }
        self.config.active_vault_id = Some(id);
        self.configure()?;
        self.sync("user: open vault")?;
        Ok(())
    }
    pub fn configure(&self) -> Result<()> {
        ensure!(
            matches!(self.config.write_mode.as_str(), "direct" | "approval"),
            "Unknown write mode"
        );
        let p = self.resolve("AGENTS.md", true)?;
        let old = fs::read_to_string(&p)?;
        // Upgrade a protocol the owner never edited; keep any customized or adopted one.
        let base = if PREVIOUS_PROTOCOLS
            .iter()
            .any(|p| without_mode(&old) == without_mode(p))
        {
            VAULT_PROTOCOL
        } else {
            &old
        };
        let text =
            with_mode(base, self.config.write_mode == "approval").map_err(anyhow::Error::msg)?;
        if old != text {
            atomic(&p, text.as_bytes(), 0o644)?
        }
        for (rel, p) in self.files()? {
            let mode = self.mode(&rel);
            if platform::mode(&p.metadata()?) != mode {
                platform::set_mode(&p, mode)?
            }
        }
        self.save()
    }
    pub fn mode(&self, rel: &str) -> u32 {
        if self.config.lock_memory_files
            && rel.ends_with(".md")
            && rel != "INDEX.md"
            && !rel.starts_with("_inbox/")
        {
            0o444
        } else {
            0o644
        }
    }
    pub fn files(&self) -> Result<BTreeMap<String, PathBuf>> {
        let root = self.root()?;
        let rules = self.ignore()?;
        let mut result = BTreeMap::new();
        let mut dirs = vec![root.to_owned()];
        while let Some(dir) = dirs.pop() {
            for ent in fs::read_dir(&dir)? {
                let e = ent?;
                let t = e.file_type()?;
                let p = e.path();
                let n = e.file_name();
                if dir == root {
                    let name = n.to_string_lossy();
                    let allowed = if t.is_dir() {
                        MEMORY_FOLDERS.contains(&name.as_ref())
                            || name == "_inbox"
                            || name == crate::provenance::FOLDER
                            || name == CHATS
                    } else {
                        matches!(name.as_ref(), "INDEX.md" | "AGENTS.md" | ".editrignore")
                    };
                    if !allowed {
                        continue;
                    }
                }
                if t.is_symlink()
                    || (n.as_encoded_bytes().starts_with(b".") && n != ".editrignore")
                    || rules
                        .matched_path_or_any_parents(&p, t.is_dir())
                        .is_ignore()
                {
                    continue;
                }
                if t.is_dir() {
                    dirs.push(p)
                } else if t.is_file()
                    && (p.extension().is_some_and(|e| e == "md")
                        || n == ".editrignore"
                        || (p.extension().is_some_and(|e| e == "jsonl")
                            && p.parent() == Some(root.join(crate::provenance::FOLDER).as_path())))
                {
                    result.insert(crate::paths::slash_path(p.strip_prefix(root)?)?, p);
                }
            }
        }
        Ok(result)
    }
    pub fn db(&self) -> Result<Connection> {
        let db = Connection::open(self.data()?.join("index.sqlite"))?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        ensure!(version <= 6, "Index format requires a newer EditR");
        if version < 6 {
            db.execute_batch(include_str!("../resources/sql/schema.sql"))?;
        }
        Ok(db)
    }
    /// Replace an unedited 0.2.0 protocol with the current one, keeping the write-mode block.
    fn upgrade_protocol(&self) -> Result<()> {
        let p = self.resolve("AGENTS.md", true)?;
        if let Ok(old) = fs::read_to_string(&p)
            && PREVIOUS_PROTOCOLS
                .iter()
                .any(|p| without_mode(&old) == without_mode(p))
        {
            let text = with_mode(VAULT_PROTOCOL, self.config.write_mode == "approval")
                .map_err(anyhow::Error::msg)?;
            atomic(&p, text.as_bytes(), 0o644)?;
        }
        Ok(())
    }
    /// Why a file's text can't be used, or None when it can.
    fn problem(rel: &str, text: &str) -> Option<&'static str> {
        if is_memory_path(rel) {
            return parse(text)
                .is_err()
                .then_some("the properties between the --- lines at its top aren't valid YAML");
        }
        if let Some(name) = rel.strip_prefix("_inbox/proposals/") {
            let id = name.strip_suffix(".md").and_then(|n| n.parse().ok());
            return id
                .is_none_or(|id| Self::parse_proposal(id, text).is_err())
                .then_some("it isn't a suggested change EditR can read");
        }
        (rel == "_inbox/conflicts.md" && Self::parse_conflicts(text).any(|c| c.is_err()))
            .then_some("it holds a conflict EditR can't read")
    }
    /// Take a file out of the index.
    fn forget(tx: &rusqlite::Transaction<'_>, rel: &str) -> Result<()> {
        for table in [
            "chat_search",
            "note_sections",
            "note_subsections",
            "note_branch",
            "statements",
            "notes",
        ] {
            tx.execute(&format!("DELETE FROM {table} WHERE path=?"), [rel])?;
        }
        tx.execute("DELETE FROM note_links WHERE source=?", [rel])?;
        Ok(())
    }
    /// Bring the index, INDEX.md and history up to date with the folder. A file that can't be
    /// read as what it is, such as a note with broken frontmatter, is left out of the index and
    /// listed under `unreadable`, so it can't stop everything else. History still keeps it.
    pub fn sync(&self, message: &str) -> Result<Value> {
        self.upgrade_protocol()?;
        let files = self.files()?;
        let mut db = self.db()?;
        let tx = db.transaction()?;
        crate::chat_log::setup(&tx)?;
        if !tx.table_exists(None, "unreadable")? {
            // Like the chat index, this leaves the version alone so 0.7 clients still work. Notes
            // are read again once: earlier versions missed the sensitivity of some.
            tx.execute_batch(
                "CREATE TABLE unreadable (path TEXT PRIMARY KEY, problem TEXT NOT NULL) WITHOUT ROWID;
                 UPDATE file_state SET mtime_secs = -1, sha256 = printf('%064d', 0)
                 WHERE path IN (SELECT path FROM notes);",
            )?;
        }
        let mut known = tx
            .prepare("SELECT path,mtime_secs,mtime_nanos,size_bytes,sha256 FROM file_state")?
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    (
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, String>(4)?,
                    ),
                ))
            })?
            .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
        let mut changed = BTreeSet::new();
        let mut indexed = 0;
        let mut proposals = 0;
        for (rel, p) in &files {
            if rel == "INDEX.md" {
                continue;
            }
            if rel.starts_with("_inbox/proposals/") {
                proposals += 1
            }
            let m = p.metadata()?;
            let stamp = platform::stamp(&m);
            let old = known.remove(rel);
            if old.as_ref().is_some_and(|s| (s.0, s.1, s.2) == stamp) {
                continue;
            }
            let bytes = fs::read(p).with_context(|| format!("Reading {rel}"))?;
            let digest = hash(&bytes);
            tx.execute(
                "INSERT OR REPLACE INTO file_state VALUES (?1,?2,?3,?4,?5)",
                params![rel, stamp.0, stamp.1, stamp.2, digest],
            )?;
            if old.is_some_and(|s| s.3 == digest) {
                continue;
            }
            changed.insert(rel.clone());
            tx.execute("DELETE FROM unreadable WHERE path=?", [rel])?;
            let text = String::from_utf8(bytes).map_err(|_| "it isn't UTF-8 text");
            let raw = match text.and_then(|t| Self::problem(rel, &t).map_or(Ok(t), Err)) {
                Ok(raw) => raw,
                Err(problem) => {
                    Self::forget(&tx, rel)?;
                    tx.execute(
                        "INSERT INTO unreadable(path, problem) VALUES (?,?)",
                        [rel.as_str(), problem],
                    )?;
                    continue;
                }
            };
            if rel.starts_with("_chats/") && rel.ends_with(".md") {
                crate::chat_log::index(&tx, rel, &raw)?;
            }
            if is_memory_path(rel) {
                let (meta, body) = parse(&raw).with_context(|| format!("Reading {rel}"))?;
                let field = |key: &str| meta.get(key).and_then(|v| v.as_str());
                let title = field("title")
                    .or_else(|| body.lines().find_map(|l| l.strip_prefix("# ")))
                    .unwrap_or(rel);
                let summary = body
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty() && !l.starts_with('#'))
                    .unwrap_or("")
                    .chars()
                    .take(140)
                    .collect::<String>();
                let tags = meta
                    .get("tags")
                    .and_then(|v| v.as_sequence())
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                tx.execute("INSERT INTO notes(path,title,note_type,updated,summary,tags,body) VALUES(?,?,?,?,?,?,?) ON CONFLICT(path) DO UPDATE SET title=excluded.title,note_type=excluded.note_type,updated=excluded.updated,summary=excluded.summary,tags=excluded.tags,body=excluded.body",params![rel,title,field("type").unwrap_or_else(|| folder_type(rel)),field("updated").unwrap_or(""),summary,tags,body])?;
                for table in ["note_sections", "note_subsections", "note_branch"] {
                    tx.execute(&format!("DELETE FROM {table} WHERE path=?"), [rel])?;
                }
                for (ord, (heading, count, subs)) in outline(body).into_iter().enumerate() {
                    tx.execute(
                        "INSERT INTO note_sections(path,ord,heading,statements) VALUES (?,?,?,?)",
                        params![rel, ord as i64, heading, count as i64],
                    )?;
                    for (k, (sub, n)) in subs.into_iter().enumerate() {
                        tx.execute(
                            "INSERT OR REPLACE INTO note_subsections(path,section,ord,heading,statements) VALUES (?,?,?,?,?)",
                            params![rel, heading, k as i64, sub, n as i64],
                        )?;
                    }
                }
                if let Some(branch) = field("branch").map(str::trim).filter(|b| !b.is_empty()) {
                    tx.execute(
                        "INSERT INTO note_branch(path,branch) VALUES (?,?)",
                        params![rel, branch],
                    )?;
                }
                tx.execute("DELETE FROM statements WHERE path=?", [rel])?;
                let note_level = crate::statement::note_level(&meta);
                for b in crate::statement::bullets(&raw) {
                    let level =
                        note_level.max(crate::statement::level(b.tag.sensitivity.as_deref()));
                    tx.execute(
                        "INSERT INTO statements(path,line,title,heading,sub,text,key,level) VALUES (?,?,?,?,?,?,?,?)",
                        params![rel, b.line as i64, title, b.heading, b.sub, b.text,
                            crate::provenance::key(&b.text), level as i64],
                    )?;
                }
                tx.execute("DELETE FROM note_links WHERE source=?", [rel])?;
                let mut insert = tx.prepare_cached(
                    "INSERT OR IGNORE INTO note_links(target,source) VALUES (?,?)",
                )?;
                for link in raw
                    .split("[[")
                    .skip(1)
                    .filter_map(|part| part.split_once("]]"))
                {
                    let target = link.0.split(['|', '#']).next().unwrap_or("");
                    if !target.is_empty() {
                        insert.execute(params![target, rel])?;
                    }
                }
                indexed += 1
            }
        }
        for rel in known.keys() {
            Self::forget(&tx, rel)?;
            tx.execute("DELETE FROM unreadable WHERE path=?", [rel])?;
            tx.execute("DELETE FROM file_state WHERE path=?", [rel])?;
            changed.insert(rel.clone());
        }
        let index = self.resolve("INDEX.md", true)?;
        if !changed.is_empty() || !index.exists() {
            // The memory map first: AIs read the structure, then only the notes they need.
            let map = crate::map::render(&crate::map::build(&tx)?);
            let mut text = String::from("<!-- EditR index -->\n# Memory index\n\n");
            if !map.is_empty() {
                text.push_str(&format!("## Memory map\n\n{map}\n## Notes\n\n"));
            }
            for row in tx
                .prepare(
                    "SELECT path,title,summary,tags,updated,
                        (SELECT group_concat(heading, ', ') FROM
                            (SELECT heading FROM note_sections s WHERE s.path = notes.path AND heading != '' ORDER BY ord))
                     FROM notes ORDER BY path",
                )?
                .query_map([], |r| {
                    let sections = r
                        .get::<_, Option<String>>(5)?
                        .map(|s| format!(" | sections: {s}"))
                        .unwrap_or_default();
                    Ok(format!(
                        "- `{}` — {} | {} | {} | {}{}\n",
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        sections
                    ))
                })?
            {
                text.push_str(&row?)
            }
            if fs::read(&index).ok().as_deref() != Some(text.as_bytes()) {
                atomic(&index, text.as_bytes(), 0o644)?;
                changed.insert("INDEX.md".into());
            }
        }
        for path in &changed {
            tx.execute("INSERT OR IGNORE INTO pending_history VALUES (?)", [path])?;
        }
        let mut history_waiting = 0;
        if self.config.shadow_git_enabled {
            for path in tx
                .prepare("SELECT path FROM pending_history")?
                .query_map([], |row| row.get::<_, String>(0))?
            {
                changed.insert(path?);
            }
            let needs_baseline = !self.data()?.join("shadow.git/HEAD").exists();
            if needs_baseline {
                changed.extend(files.keys().cloned());
                changed.insert("INDEX.md".into());
            }
            if !changed.is_empty() {
                let data = self.data()?;
                // An unreadable size isn't a reason to stop: Git reports a real failure itself.
                if fs2::available_space(&data).is_ok_and(|free| free < self.history_reserve) {
                    history_waiting = changed.len();
                } else {
                    self.commit_paths(&changed, &files, message)?;
                    tx.execute("DELETE FROM pending_history", [])?;
                }
            }
        }
        let unreadable = tx
            .prepare("SELECT path, problem FROM unreadable ORDER BY path")?
            .query_map([], |r| {
                Ok(json!({"path": r.get::<_, String>(0)?, "problem": r.get::<_, String>(1)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        proposals -= unreadable
            .iter()
            .filter(|u| {
                u["path"]
                    .as_str()
                    .is_some_and(|p| p.starts_with("_inbox/proposals/"))
            })
            .count();
        tx.commit()?;
        if self.config.semantic_search {
            self.fill_vectors(&mut db)?;
        }
        let mut result = json!({"indexed":indexed,"changed":changed.len(),"proposals":proposals,"conflicts": self.conflicts()?.len()});
        if !unreadable.is_empty() {
            result["unreadable"] = json!(unreadable);
        }
        if history_waiting > 0 {
            result["history_waiting"] = json!(history_waiting);
        }
        Ok(result)
    }
    /// Compute meaning vectors for statements that have none, and drop unused ones.
    fn fill_vectors(&self, db: &mut Connection) -> Result<()> {
        db.execute(
            "DELETE FROM statement_vectors WHERE key NOT IN (SELECT key FROM statements)",
            [],
        )?;
        let missing: Vec<(String, String)> = db
            .prepare(
                "SELECT key, min(text) FROM statements
                 WHERE key NOT IN (SELECT key FROM statement_vectors) GROUP BY key",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for chunk in missing.chunks(64) {
            let texts: Vec<&str> = chunk.iter().map(|(_, t)| t.as_str()).collect();
            let Some(vectors) = crate::embed::vectors(&texts) else {
                return Ok(());
            };
            let tx = db.transaction()?;
            for ((key, _), v) in chunk.iter().zip(vectors) {
                if !v.is_empty() {
                    tx.execute(
                        "INSERT OR REPLACE INTO statement_vectors(key, vector) VALUES (?, ?)",
                        params![key, crate::embed::to_blob(&v)],
                    )?;
                }
            }
            tx.commit()?;
        }
        Ok(())
    }
    pub fn search(&self, q: &str, kind: Option<&str>, limit: usize) -> Result<Vec<Value>> {
        self.search_at(q, kind, limit, 2)
    }
    /// Statements matching a query, up to a sensitivity level (0 normal, 1 personal, 2
    /// private). Each hit is one statement with its note, section and line. With semantic
    /// search on, statements close in meaning join the word matches, merged by reciprocal
    /// rank fusion.
    pub fn search_at(
        &self,
        q: &str,
        kind: Option<&str>,
        limit: usize,
        max_level: usize,
    ) -> Result<Vec<Value>> {
        let limit = limit.clamp(1, 100);
        let terms = q
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .map(|s| format!("\"{s}\"*"))
            .collect::<Vec<_>>()
            .join(" OR ");
        if terms.is_empty() {
            return Ok(vec![]);
        }
        let db = self.db()?;
        let row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<(i64, Value)> {
            Ok((
                r.get(8)?,
                json!({"path":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,
                    "updated":r.get::<_,String>(2)?,"snippet":r.get::<_,String>(3)?,
                    "heading":r.get::<_,String>(4)?,"sub":r.get::<_,Option<String>>(5)?,
                    "line":r.get::<_,i64>(6)?,"text":r.get::<_,String>(7)?}),
            ))
        };
        let words: Vec<(i64, Value)> = db
            .prepare(include_str!("../resources/sql/search.sql"))?
            .query_map(
                rusqlite::named_params! {":query":terms,":note_type":kind,
                ":result_limit":(limit * 3) as i64,":max_level":max_level as i64},
                row,
            )?
            .collect::<rusqlite::Result<_>>()?;
        let meaning = if self.config.semantic_search {
            self.by_meaning(&db, q, kind, max_level)?
        } else {
            vec![]
        };
        if meaning.is_empty() {
            return Ok(words.into_iter().take(limit).map(|(_, v)| v).collect());
        }
        let mut fused: BTreeMap<i64, (f64, Value, bool, bool)> = BTreeMap::new();
        for (rank, (id, v)) in words.into_iter().enumerate() {
            let e = fused.entry(id).or_insert((0.0, v, false, false));
            e.0 += 1.0 / (60.0 + rank as f64);
            e.2 = true;
        }
        // A meaning match counts slightly less than a word match at the same rank.
        for (rank, (id, v)) in meaning.into_iter().enumerate() {
            let e = fused.entry(id).or_insert((0.0, v, false, false));
            e.0 += 0.9 / (60.0 + rank as f64);
            e.3 = true;
        }
        let mut hits: Vec<_> = fused.into_values().collect();
        hits.sort_by(|a, b| b.0.total_cmp(&a.0));
        Ok(hits
            .into_iter()
            .take(limit)
            .map(|(_, mut v, by_words, by_meaning)| {
                v["match"] = json!(match (by_words, by_meaning) {
                    (true, true) => "words and meaning",
                    (true, false) => "words",
                    _ => "meaning",
                });
                v
            })
            .collect())
    }
    /// Statements whose meaning stands out as close to the query: within 0.03 of the closest
    /// statement and at least one standard deviation above the vault's average similarity,
    /// at most 10. The model's similarities sit in a narrow band, so the bounds are relative.
    fn by_meaning(
        &self,
        db: &Connection,
        q: &str,
        kind: Option<&str>,
        max_level: usize,
    ) -> Result<Vec<(i64, Value)>> {
        let Some(query) = crate::embed::vectors(&[q]).and_then(|mut v| v.pop()) else {
            return Ok(vec![]);
        };
        let mut scored: Vec<(f32, i64, Value)> = db
            .prepare(
                "SELECT s.path, s.title, notes.updated, s.text, s.heading, s.sub, s.line, s.text,
                        s.id, v.vector
                 FROM statements s JOIN statement_vectors v ON v.key = s.key
                 JOIN notes ON notes.path = s.path
                 WHERE s.level <= ?1 AND (?2 IS NULL OR notes.note_type = ?2)",
            )?
            .query_map(params![max_level as i64, kind], |r| {
                let vector: Vec<u8> = r.get(9)?;
                Ok((
                    crate::embed::cosine(&query, &crate::embed::from_blob(&vector)),
                    r.get::<_, i64>(8)?,
                    json!({"path":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,
                        "updated":r.get::<_,String>(2)?,"snippet":r.get::<_,String>(3)?,
                        "heading":r.get::<_,String>(4)?,"sub":r.get::<_,Option<String>>(5)?,
                        "line":r.get::<_,i64>(6)?,"text":r.get::<_,String>(7)?}),
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        if scored.len() < 2 {
            return Ok(vec![]);
        }
        let n = scored.len() as f32;
        let mean = scored.iter().map(|s| s.0).sum::<f32>() / n;
        let sd = (scored.iter().map(|s| (s.0 - mean).powi(2)).sum::<f32>() / n).sqrt();
        let best = scored.iter().map(|s| s.0).fold(f32::MIN, f32::max);
        scored.retain(|s| sd > 0.0 && (s.0 - mean) / sd >= 1.0 && s.0 >= best - 0.03);
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        Ok(scored
            .into_iter()
            .take(10)
            .map(|(_, id, v)| (id, v))
            .collect())
    }
    pub fn git(&self, args: &[&str]) -> Result<std::process::Output> {
        let repo = self.data()?.join("shadow.git");
        repair_branch(&repo);
        let mut c = platform::command(platform::git_program());
        c.env_remove("GIT_INDEX_FILE")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", platform::NULL_DEVICE)
            .env("GIT_LITERAL_PATHSPECS", "1")
            .current_dir(self.root()?)
            .arg("--git-dir")
            .arg(repo)
            .arg("--work-tree")
            .arg(self.root()?)
            .args([
                // Bare histories keep no log of the branch by default; the crash repair needs one.
                "-c",
                "core.logAllRefUpdates=always",
                "-c",
                &format!("core.hooksPath={}", platform::NULL_DEVICE),
                "-c",
                "user.name=EditR",
                "-c",
                "user.email=editr@localhost",
            ]);
        if cfg!(windows) {
            // History keeps notes byte for byte, whatever Git for Windows' line-ending setting,
            // and long vault paths work.
            c.args(["-c", "core.autocrlf=false", "-c", "core.longpaths=true"]);
        }
        c.args(args);
        let o = c.output()?;
        ensure!(
            o.status.success(),
            "Git: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        Ok(o)
    }
    fn commit_paths(
        &self,
        paths: &BTreeSet<String>,
        files: &BTreeMap<String, PathBuf>,
        msg: &str,
    ) -> Result<()> {
        let repo = self.data()?.join("shadow.git");
        if !repo.join("HEAD").exists() {
            let status = platform::command(platform::git_program())
                .args(["init", "--quiet", "--bare"])
                .arg(&repo)
                .status()?;
            ensure!(status.success(), "Shadow Git initialization failed")
        }
        let (added, removed): (Vec<_>, Vec<_>) = paths
            .iter()
            .map(String::as_str)
            .partition(|p| files.contains_key(*p) || *p == "INDEX.md");
        // Bounded groups fit macOS argv and Windows command-line limits even with maximum-length
        // vault paths.
        for (prefix, paths) in [
            (&["add", "-f", "--"][..], added),
            (
                &["rm", "--cached", "--quiet", "--ignore-unmatch", "--"][..],
                removed,
            ),
        ] {
            for group in paths.chunks(64) {
                let mut args = prefix.to_vec();
                args.extend_from_slice(group);
                self.git(&args)?;
            }
        }
        if !self
            .git(&["diff", "--cached", "--name-only", "-z"])?
            .stdout
            .is_empty()
        {
            self.git(&["commit", "--quiet", "-m", msg])?;
        }
        Ok(())
    }
    pub fn historic(&self, rev: &str, path: &str) -> Result<Vec<u8>> {
        self.resolve(path, false)?;
        ensure!(
            (7..=64).contains(&rev.len()) && rev.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid revision"
        );
        Ok(self.git(&["show", &format!("{rev}:{path}")])?.stdout)
    }
}

/// Put history back on its newest entry when a crash wiped the branch file, as a crash in
/// the middle of a commit can leave it: full of zeros or cut short, so every Git command fails
/// with "your current branch appears to be broken". The newest entry Git's own log names that
/// still exists in the history is used, and the broken file is kept beside the history as
/// `<branch>.broken-after-crash`. A kernel panic or power cut on the Mac can leave it the same
/// way.
fn repair_branch(repo: &Path) -> Option<String> {
    let valid = |id: &str| {
        id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit()) && id.bytes().any(|b| b != b'0')
    };
    let head = fs::read_to_string(repo.join("HEAD")).ok()?;
    let branch = head.trim().strip_prefix("ref: ")?.to_owned();
    if !branch.starts_with("refs/heads/") || branch.contains("..") {
        return None;
    }
    let file = repo.join(&branch);
    // A missing file is a branch kept in packed-refs, or a history with no entries yet.
    let bytes = fs::read(&file).ok()?;
    if valid(String::from_utf8_lossy(&bytes).trim()) {
        return None;
    }
    let git = |args: &[&str], input: Option<String>| -> Option<String> {
        use std::{io::Write, process::Stdio};
        let mut child = platform::command(platform::git_program())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", platform::NULL_DEVICE)
            .arg("--git-dir")
            .arg(repo)
            .args(args)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        // Written from another thread, so a long list can't fill both pipes and stall.
        let writer = input.and_then(|text| {
            let mut stdin = child.stdin.take()?;
            Some(std::thread::spawn(move || stdin.write_all(text.as_bytes())))
        });
        let out = child.wait_with_output().ok()?;
        if let Some(w) = writer {
            w.join().ok()?.ok()?;
        }
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    // A commit counts only when it and its tree survived the crash.
    let exists = |id: &str| git(&["cat-file", "-e", &format!("{id}^{{tree}}")], None).is_some();
    let logged = [repo.join("logs").join(&branch), repo.join("logs/HEAD")]
        .iter()
        .filter_map(|log| fs::read_to_string(log).ok())
        .find_map(|log| {
            log.lines()
                .rev()
                .filter_map(|line| line.split(' ').nth(1))
                .find(|id| valid(id) && exists(id))
                .map(str::to_owned)
        });
    // Histories made before EditR kept a log of the branch: the newest whole commit stored in
    // the history, as EditR's history is one line of commits.
    let newest = logged.or_else(|| {
        let objects = git(
            &[
                "cat-file",
                "--batch-all-objects",
                "--batch-check=%(objectname) %(objecttype)",
            ],
            None,
        )?;
        let commits: String = objects
            .lines()
            .filter_map(|line| line.strip_suffix(" commit"))
            .map(|id| format!("{id}\n"))
            .collect();
        // Newest first, each with its parents. A commit another one builds on isn't the
        // newest, even when both were made in the same second.
        let listed = git(
            &["rev-list", "--no-walk=sorted", "--parents", "--stdin"],
            Some(commits),
        )?;
        let parents: std::collections::HashSet<&str> = listed
            .lines()
            .flat_map(|line| line.split_whitespace().skip(1))
            .collect();
        listed
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .find(|id| !parents.contains(id) && valid(id) && exists(id))
            .map(str::to_owned)
    })?;
    let name = branch.rsplit('/').next().unwrap_or("branch");
    fs::write(repo.join(format!("{name}.broken-after-crash")), &bytes).ok()?;
    atomic(&file, format!("{newest}\n").as_bytes(), 0o644).ok()?;
    Some(newest)
}

#[cfg(test)]
mod repair_tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = platform::command(platform::git_program())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", platform::NULL_DEVICE)
            .current_dir(dir)
            .args(["-c", "user.name=EditR", "-c", "user.email=editr@localhost"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    #[test]
    fn a_branch_wiped_by_a_crash_goes_back_to_its_newest_entry() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        git(d, &["init", "--quiet", "--initial-branch=master"]);
        for text in ["one", "two"] {
            fs::write(d.join("note.md"), text).unwrap();
            git(d, &["add", "note.md"]);
            git(d, &["commit", "--quiet", "-m", text]);
        }
        let newest = git(d, &["rev-parse", "HEAD"]);
        let repo = d.join(".git");
        let file = repo.join("refs/heads/master");
        // Healthy history is left alone.
        assert_eq!(repair_branch(&repo), None);
        // A crash left the branch file full of zeros.
        fs::write(&file, [0u8; 41]).unwrap();
        assert_eq!(repair_branch(&repo), Some(newest.clone()));
        assert_eq!(git(d, &["rev-parse", "HEAD"]), newest);
        assert_eq!(
            fs::read(repo.join("master.broken-after-crash")).unwrap(),
            [0u8; 41]
        );
        // Cut short, it's repaired the same way.
        fs::write(&file, &newest.as_bytes()[..12]).unwrap();
        assert_eq!(repair_branch(&repo), Some(newest.clone()));
        assert_eq!(git(d, &["rev-list", "--count", "HEAD"]), "2");
        // Emptied, as a file system can leave a file written just before power is lost.
        fs::write(&file, b"").unwrap();
        assert_eq!(repair_branch(&repo), Some(newest.clone()));
        assert_eq!(git(d, &["rev-parse", "HEAD"]), newest);
    }

    #[test]
    fn a_bare_history_without_a_log_goes_back_to_its_newest_commit() {
        // EditR's history is bare; one whose log is missing or was lost in the crash too.
        let dir = tempfile::tempdir().unwrap();
        let (work, repo) = (dir.path().join("work"), dir.path().join("shadow.git"));
        fs::create_dir(&work).unwrap();
        git(
            dir.path(),
            &[
                "init",
                "--quiet",
                "--bare",
                "--initial-branch=main",
                "shadow.git",
            ],
        );
        let bare = |args: &[&str]| {
            let mut all = vec![
                "--git-dir",
                repo.to_str().unwrap(),
                "--work-tree",
                work.to_str().unwrap(),
            ];
            all.extend_from_slice(args);
            git(dir.path(), &all)
        };
        for text in ["one", "two", "three"] {
            fs::write(work.join("note.md"), text).unwrap();
            bare(&["add", "note.md"]);
            bare(&["commit", "--quiet", "-m", text]);
        }
        let newest = bare(&["rev-parse", "HEAD"]);
        fs::remove_dir_all(repo.join("logs")).unwrap();
        fs::write(repo.join("refs/heads/main"), [0u8; 41]).unwrap();
        assert_eq!(repair_branch(&repo), Some(newest.clone()));
        assert_eq!(bare(&["rev-parse", "HEAD"]), newest);
        assert_eq!(bare(&["rev-list", "--count", "HEAD"]), "3");
    }
}
