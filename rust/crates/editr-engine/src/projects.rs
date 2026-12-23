//! On-demand owner-selected project indexes. No worker and no files in the project.
use anyhow::{Context, Result, ensure};
use editr_core::{
    platform::canonicalize,
    storage::{Store, hash},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind::{NotFound, PermissionDenied},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

fn eligible(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "txt"
            | "md"
            | "markdown"
            | "csv"
            | "tsv"
            | "rst"
            | "rs"
            | "swift"
            | "kt"
            | "py"
            | "html"
            | "js"
            | "ts"
    )
}
pub fn index(s: &Store, root: &Path, query: &str) -> Result<Value> {
    let actual = canonicalize(root)?;
    ensure!(
        root == actual && root.is_dir() && root.parent().is_some(),
        "Select a project folder"
    );
    let intersects = |path: &Path| root.starts_with(path) || path.starts_with(root);
    for vault in &s.config.vaults {
        ensure!(
            !intersects(&vault.path),
            "Choose a project outside your vaults"
        );
    }
    let home = crate::home_directory().context("Missing home")?;
    ensure!(
        root != home && !intersects(&canonicalize(&s.home)?),
        "Private folder"
    );
    for private in [
        "Library", ".ssh", ".aws", ".claude", ".codex", ".gemini", ".agents", ".gnupg",
    ] {
        ensure!(!intersects(&home.join(private)), "Private folder");
    }
    let base = s.data()?.join("projects");
    fs::create_dir_all(&base)?;
    let dbpath = base.join(format!(
        "{}.sqlite",
        hash(root.as_os_str().as_encoded_bytes())
    ));
    let mut db = Connection::open(dbpath)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS state(path TEXT PRIMARY KEY,size INTEGER,mtime INTEGER);
 CREATE VIRTUAL TABLE IF NOT EXISTS documents USING fts5(path,body);",
    )?;
    let tx = db.transaction()?;
    let mut gone = tx
        .prepare("SELECT path FROM state")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<BTreeSet<_>>>()?;
    let mut stack = vec![PathBuf::from(root)];
    let (mut changed, mut visited) = (0usize, 0usize);
    while let Some(dir) = stack.pop() {
        // One locked or just-removed subfolder doesn't stop the rest from being read.
        let entries = match fs::read_dir(&dir) {
            Err(e) if dir != root && matches!(e.kind(), PermissionDenied | NotFound) => continue,
            other => other?,
        };
        ensure!(canonicalize(&dir)? == dir, "The project folder changed");
        for entry in entries {
            let entry = entry?;
            visited += 1;
            ensure!(visited <= 50000, "Choose a smaller project folder");
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if name.starts_with('.')
                || ["node_modules", "target", "build", "Library", "vendor"].contains(&name.as_str())
                || name.ends_with(".app")
            {
                continue;
            }
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                stack.push(path);
                continue;
            }
            if !kind.is_file() || !eligible(&path) {
                continue;
            }
            let info = entry.metadata()?;
            if info.len() > 512 * 1024 {
                continue;
            }
            let rel = path
                .strip_prefix(root)?
                .to_str()
                .context("Invalid project path")?;
            let mtime = i64::try_from(info.modified()?.duration_since(UNIX_EPOCH)?.as_nanos())?;
            let previous: Option<(u64, i64)> = tx
                .query_row("SELECT size,mtime FROM state WHERE path=?", [rel], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?;
            if previous == Some((info.len(), mtime)) {
                gone.remove(rel);
                continue;
            }
            ensure!(canonicalize(&path)? == path, "The project file changed");
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            if text.contains('\0') {
                continue;
            }
            gone.remove(rel);
            tx.execute("DELETE FROM documents WHERE path=?", [rel])?;
            tx.execute(
                "INSERT INTO documents(path,body) VALUES(?,?)",
                params![rel, text],
            )?;
            tx.execute(
                "INSERT OR REPLACE INTO state VALUES(?,?,?)",
                params![rel, info.len(), mtime],
            )?;
            changed += 1;
        }
    }
    for rel in &gone {
        tx.execute("DELETE FROM documents WHERE path=?", [rel])?;
        tx.execute("DELETE FROM state WHERE path=?", [rel])?;
    }
    tx.commit()?;
    let words = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.chars().count() > 2)
        .take(8)
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>()
        .join(" OR ");
    let hits = if words.is_empty() {
        vec![]
    } else {
        db.prepare("SELECT path,snippet(documents,1,'','','…',25) FROM documents WHERE documents MATCH ? ORDER BY rank LIMIT 5")?
  .query_map([words],|r|Ok(json!({"path":r.get::<_,String>(0)?,"text":r.get::<_,String>(1)?})))?.collect::<rusqlite::Result<Vec<_>>>()?
    };
    Ok(json!({"changed":changed,"removed":gone.len(),"hits":hits}))
}
