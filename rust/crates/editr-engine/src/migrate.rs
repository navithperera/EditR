//! Bring an existing vault up to the current note format. It runs only when the owner asks,
//! and every change is staged as a proposal for review, in either write mode.
//!
//! Older notes still read as they are: one-date tags mean learned, and statements without a
//! tag simply have no provenance. What the migration changes is structure the protocol
//! requires but older imports did not keep:
//! - statements in a flat list at the top of `profile/core.md` or `profile/preferences.md`
//!   move under their category headings;
//! - an active project whose note says it finished is marked completed;
//! - statements written above a note's `# Title` line move below it;
//! - a date is never a category, branch or note: dated map places lose the date, dated
//!   headings in the profile hand their statements to the right categories, and notes named
//!   for a date (such as `journal/2026-11-28.md`) are re-filed into the notes their statements
//!   are about, each statement keeping its date in its tag, and then removed.
use crate::note::{Doc, pending, stage_as};
use anyhow::Result;
use editr_core::storage::{Store, today};
use serde_json::{Value, json};

pub const SOURCE: &str = "editr-migration";

/// Stage the migration's changes. Returns one entry per proposal.
pub fn run(s: &Store) -> Result<Value> {
    let waiting = pending(s)?;
    let paths: Vec<String> = {
        let db = s.db()?;
        let mut q = db.prepare("SELECT path FROM notes ORDER BY path")?;
        q.query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    let mut staged = vec![];
    let mut dated = vec![];
    for path in paths {
        let before = crate::note::effective_with(s, &path, &waiting, true)?;
        let Some(text) = &before.text else { continue };
        let mut doc = Doc::read(text)?;
        if dated_note(&path, &doc) {
            dated.push(path);
            continue;
        }
        let mut changes = vec![];
        if let Some(raw) = doc
            .meta
            .get("branch")
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            && raw.split(['/', '>', '›']).any(crate::note::is_date_like)
        {
            let clean = crate::note::branch_path(&raw);
            doc.set_branch(Some(&clean));
            changes.push("take the date out of its place on the map".to_owned());
        }
        if undate_headings(&mut doc, &path) > 0 {
            changes.push("move statements from date headings into their categories".to_owned());
        }
        let lifted = crate::note::title_first(&mut doc);
        if lifted > 0 {
            changes.push(format!("move {lifted} statements below the title"));
        }
        let moved = crate::sections::file_loose(&mut doc, &path);
        if moved > 0 {
            changes.push(format!("file {moved} statements under category headings"));
        }
        if path.starts_with("projects/") && crate::status::recorded(&doc.meta) == "active" {
            let bullets = editr_core::statement::bullets(text);
            if let Some(e) = crate::status::infer(&doc.meta, &bullets, &today())
                && e.status == "completed"
            {
                doc.meta.insert("status".into(), "completed".into());
                changes.push(format!("mark completed: {}", e.because));
            }
        }
        if changes.is_empty() {
            continue;
        }
        let reason = format!("Upgrade note format: {}", changes.join("; "));
        let outcome = stage_as(s, &path, &before, &doc.render()?, SOURCE, &reason, true)?;
        staged.push(json!({"path": path, "changes": changes,
            "proposal_id": outcome.get("proposal_id")}));
    }
    for path in dated {
        staged.extend(refile(s, &path)?);
    }
    s.sync(&format!("memory({SOURCE}): stage format upgrade"))?;
    Ok(json!({"staged": staged}))
}

/// A note named for a date: a journal day, or any note whose title is only a date.
fn dated_note(path: &str, doc: &Doc) -> bool {
    if path.starts_with("profile/") {
        return false;
    }
    let stem = std::path::Path::new(path)
        .file_stem()
        .and_then(|x| x.to_str())
        .unwrap_or("");
    let title = doc.meta.get("title").and_then(|v| v.as_str()).unwrap_or("");
    crate::note::is_date_like(stem) || (!title.is_empty() && crate::note::is_date_like(title))
}

/// In the profile and preferences, move statements out of dated headings: a `### 2026` branch
/// gives its statements to its category, and a `## March 2026` category gives each statement
/// to the category its words suggest. Returns how many statements moved.
fn undate_headings(doc: &mut Doc, path: &str) -> usize {
    let Some(preference) = crate::sections::scheme(path) else {
        return 0;
    };
    let mut moved = 0;
    // Dated `### ` branches: drop the heading, keep the statements in the category.
    for (_, lines) in doc.sections.iter_mut() {
        let before = lines.len();
        let heads: Vec<usize> = crate::note::sub_headings(lines)
            .into_iter()
            .filter(|&i| crate::note::sub_heading(&lines[i]).is_some_and(crate::note::is_date_like))
            .collect();
        for &i in heads.iter().rev() {
            lines.remove(i);
            // Keep one blank line where the heading was.
            while i < lines.len()
                && i > 0
                && lines[i].trim().is_empty()
                && lines[i - 1].trim().is_empty()
            {
                lines.remove(i);
            }
        }
        moved += before - lines.len();
    }
    // Dated `## ` categories: re-file each statement by its words.
    while let Some(i) = doc
        .sections
        .iter()
        .position(|(h, _)| crate::note::is_date_like(h))
    {
        let (_, lines) = doc.sections.remove(i);
        for line in lines
            .into_iter()
            .filter(|l| l.trim_start().starts_with("- "))
        {
            let topic = crate::note::heading(crate::sections::classify(
                &editr_core::statement::bare(&line),
                preference,
            ));
            let at = doc.topic(&topic);
            doc.append(Some(at), line);
            moved += 1;
        }
    }
    moved
}

/// Re-file a dated note: each statement joins the note it is about (a project, person or
/// topic linked from the note or named in it) or the owner's profile, keeping its source and
/// dates, with the note's date as its effective date when it had none. Then the dated note is
/// staged for removal; History keeps it.
fn refile(s: &Store, path: &str) -> Result<Vec<Value>> {
    let waiting = pending(s)?;
    let before = crate::note::effective_with(s, path, &waiting, true)?;
    let Some(text) = &before.text else {
        return Ok(vec![]);
    };
    let doc = Doc::read(text)?;
    let stem = std::path::Path::new(path)
        .file_stem()
        .and_then(|x| x.to_str())
        .unwrap_or("");
    let day = crate::dates::stamp(Some(stem));
    let related: Vec<String> = text
        .lines()
        .filter_map(|l| {
            let start = l.find("[[")? + 2;
            let end = l[start..].find("]]")? + start;
            let inner = &l[start..end];
            Some(
                inner
                    .split('|')
                    .next_back()
                    .unwrap_or(inner)
                    .trim()
                    .to_owned(),
            )
        })
        .filter(|n| !n.is_empty())
        .collect();
    let mut by_source: std::collections::BTreeMap<String, Vec<crate::organize::Fact>> =
        Default::default();
    for group in doc.groups() {
        for i in doc.statement_lines(group) {
            let line = &doc.lines(group)[i];
            if !line.trim_start().starts_with("- ") {
                continue;
            }
            let claim = editr_core::statement::bare(line);
            if claim.is_empty() {
                continue;
            }
            let (source, learned, effective_date, sensitivity) =
                parse_tag(editr_core::statement::tag(line));
            // A statement joins a linked note only when it names it; otherwise it is the owner's.
            let words = |t: &str| {
                format!(
                    " {} ",
                    t.to_lowercase()
                        .split(|c: char| !c.is_alphanumeric())
                        .filter(|w| !w.is_empty())
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            };
            let own = words(&claim);
            let about: Vec<String> = related
                .iter()
                .filter(|n| {
                    let key = words(n);
                    key.trim().len() > 1 && own.contains(&key)
                })
                .cloned()
                .collect();
            by_source
                .entry(source)
                .or_default()
                .push(crate::organize::Fact {
                    kind: Some("journal".into()),
                    claim,
                    learned,
                    effective: effective_date.or_else(|| day.clone()),
                    related: Some(about),
                    sensitivity,
                    ..Default::default()
                });
        }
    }
    let mut staged = vec![];
    for (source, facts) in by_source {
        let count = facts.len();
        crate::organize::apply_for_review(s, &source, facts)?;
        staged.push(json!({"path": path,
            "changes": [format!("re-file {count} {} from {source} into categories", if count == 1 { "statement" } else { "statements" })]}));
    }
    let base = before.current.as_ref().map_or("absent".to_owned(), |c| {
        editr_core::storage::hash(c.as_bytes())
    });
    let outcome = s.propose(
        path,
        None,
        SOURCE,
        "A date is not a memory: its statements are re-filed into categories",
        Some(&base),
    )?;
    staged.push(json!({"path": path, "changes": ["remove the dated note"], "proposal_id": outcome.get("proposal_id")}));
    Ok(staged)
}

/// The source, learned and effective dates and sensitivity in a statement's tag, such as
/// `chatgpt · learned 2026-03 · effective 2026-01 · personal`. A bare date is learned.
fn parse_tag(tag: Option<&str>) -> (String, Option<String>, Option<String>, Option<String>) {
    let mut source = "journal".to_owned();
    let (mut learned, mut effective, mut sensitivity) = (None, None, None);
    for (i, part) in tag.unwrap_or("").split('·').map(str::trim).enumerate() {
        if let Some(d) = part.strip_prefix("learned ") {
            learned = Some(d.trim().to_owned());
        } else if let Some(d) = part.strip_prefix("effective ") {
            effective = Some(d.trim().to_owned());
        } else if matches!(part, "personal" | "private") {
            sensitivity = Some(part.to_owned());
        } else if i == 0 && !part.is_empty() && !crate::note::is_date_like(part) {
            source = part.to_owned();
        } else if crate::note::is_date_like(part) && learned.is_none() {
            learned = Some(part.to_owned());
        }
    }
    (source, learned, effective, sensitivity)
}
