//! Read topology from the existing index; store relationship changes as Markdown.
use anyhow::{Context, Result, ensure};
use editr_core::storage::{Store, hash, new_note, parse};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub(crate) struct Targets {
    pub(crate) paths: BTreeSet<String>,
    stems: BTreeMap<String, Option<String>>,
}
impl Targets {
    pub(crate) fn load(store: &Store) -> Result<Self> {
        let db = store.db()?;
        let mut q = db.prepare("SELECT path FROM notes")?;
        let paths: BTreeSet<String> = q
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut stems = BTreeMap::new();
        for path in &paths {
            let stem = Path::new(path)
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            stems
                .entry(stem)
                .and_modify(|p| *p = None)
                .or_insert_with(|| Some(path.clone()));
        }
        Ok(Self { paths, stems })
    }
    fn resolve(&self, reference: &str) -> Option<&String> {
        let reference = reference.trim();
        let key = reference.strip_suffix(".md").unwrap_or(reference);
        self.paths
            .get(&format!("{key}.md"))
            .or_else(|| self.stems.get(key)?.as_ref())
    }
    pub(crate) fn retarget(&self, raw: &str, from: &str, target: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        let mut rest = raw;
        while let Some((before, after)) = rest.split_once("[[") {
            let Some((inside, tail)) = after.split_once("]]") else {
                break;
            };
            let key = inside.split(['|', '#']).next().unwrap_or("");
            out.push_str(before);
            out.push_str("[[");
            if self.resolve(key).is_some_and(|path| path == from) {
                out.push_str(target);
                out.push_str(&inside[key.len()..]);
            } else {
                out.push_str(inside);
            }
            out.push_str("]]");
            rest = tail;
        }
        out.push_str(rest);
        out
    }
}
pub fn links(store: &Store) -> Result<Value> {
    let targets = Targets::load(store)?;
    let db = store.db()?;
    let mut query = db.prepare("SELECT source,target FROM note_links")?;
    let mut links = BTreeSet::new();
    for row in query.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (source, reference) = row?;
        if let Some(target) = targets.resolve(&reference)
            && target != &source
        {
            links.insert((source, target.clone()));
        }
    }
    Ok(json!(links))
}
/// Topic sections of every visible note, for section branches in the Atlas.
pub fn sections(store: &Store) -> Result<Value> {
    let db = store.db()?;
    let mut q =
        db.prepare("SELECT path, heading, statements FROM note_sections WHERE heading != '' ORDER BY path, ord")?;
    let rows = q
        .query_map([], |r| {
            Ok(
                json!({"path": r.get::<_, String>(0)?, "heading": r.get::<_, String>(1)?,
                "count": r.get::<_, i64>(2)?}),
            )
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!(rows))
}
pub(crate) fn link_key(path: &str) -> Result<&str> {
    ensure!(
        !path.contains(['[', ']', '#', '|', '\n', '\r']),
        "This filename contains a reserved wikilink character"
    );
    path.strip_suffix(".md").context("Expected a Markdown path")
}
pub fn create(
    s: &Store,
    path: &str,
    title: &str,
    body: &str,
    parent: Option<&str>,
) -> Result<Value> {
    ensure!(
        !title.trim().is_empty() && !title.contains(['\n', '\r']),
        "Enter a single-line title"
    );
    let mut text = format!("# {title}\n\n{body}\n");
    if let Some(parent) = parent {
        s.note_path(parent)?;
        ensure!(s.raw(parent)?.is_some(), "Parent memory no longer exists");
        text.push_str(&format!("\n[[{}]]\n", link_key(parent)?));
    }
    s.mutate(
        path,
        Some(&new_note(path, title, &text)?),
        "user",
        "Create memory in Atlas",
        Some("absent"),
    )
}
pub fn change_link(s: &Store, source: &str, old: Option<&str>, new: Option<&str>) -> Result<Value> {
    ensure!(old != new, "Choose a different connection");
    s.note_path(source)?;
    let targets = Targets::load(s)?;
    let raw = s.raw(source)?.context("Source memory missing")?;
    let (_, body) = parse(&raw)?;
    let mut text = raw[..raw.len() - body.len()].to_owned();
    let mut rest = body;
    let mut found = false;
    if let Some(target) = new {
        ensure!(
            source != target && targets.paths.contains(target),
            "Choose another visible memory"
        );
        link_key(target)?;
    }
    while let Some((before, after)) = rest.split_once("[[") {
        let Some((inside, tail)) = after.split_once("]]") else {
            break;
        };
        let key = inside.split(['|', '#']).next().unwrap_or("");
        let resolved = targets.resolve(key).map(String::as_str);
        ensure!(
            new.is_none() || resolved != new,
            "Connection already exists"
        );
        text.push_str(before);
        if old.is_some() && resolved == old {
            found = true;
            if let Some(target) = new {
                text.push_str(&format!(
                    "[[{}{}]]",
                    link_key(target)?,
                    &inside[key.len()..]
                ));
            } else {
                text.push_str(
                    inside
                        .split_once('|')
                        .map(|(_, label)| label)
                        .unwrap_or(inside),
                );
            }
        } else {
            text.push_str(&format!("[[{inside}]]"));
        }
        rest = tail;
    }
    text.push_str(rest);
    ensure!(
        old.is_none() || found,
        "Connection changed or belongs to metadata. Open the note to edit it."
    );
    if old.is_none()
        && let Some(target) = new
    {
        text.push_str(&format!("\n\n[[{}]]\n", link_key(target)?));
    }
    s.mutate(
        source,
        Some(&text),
        "user",
        "Edit Atlas connection",
        Some(&hash(raw.as_bytes())),
    )
}
