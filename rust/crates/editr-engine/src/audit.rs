//! Specific problems in the vault, each with its note, line and a short explanation, and
//! optionally a staged fix for the ones a rule can fix safely.
//!
//! | kind | what it means | fix |
//! | --- | --- | --- |
//! | status_contradiction | a project's status disagrees with what it says | set the status |
//! | near_duplicate | the same fact twice, in one note or two | drop the repeat, or link the notes |
//! | combined_statement | one bullet joins unrelated facts | split it in place |
//! | outside_heading | a profile statement sits above every category heading | file it |
//! | missing_related | a note names another note without linking it | add a Related link |
//! | date_anomaly | an event dated after it was learned, or learned in the future | none |
//! | ambiguous_person | an unnamed relative when a named one exists | none |
use crate::dates::{cmp, mentioned};
use crate::note::{Doc, effective, pending, stage_as};
use anyhow::Result;
use editr_core::statement::{Bullet, bullets};
use editr_core::storage::{Store, parse, today};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

pub const SOURCE: &str = "editr-audit";

const RELATIVES: [&str; 18] = [
    "brother",
    "sister",
    "mother",
    "father",
    "mum",
    "mom",
    "dad",
    "cousin",
    "aunt",
    "uncle",
    "wife",
    "husband",
    "partner",
    "son",
    "daughter",
    "grandmother",
    "grandfather",
    "niece",
];
const FUTURE: [&str; 10] = [
    "will",
    "plans",
    "planned",
    "planning",
    "upcoming",
    "expects",
    "scheduled",
    "intends",
    "aims",
    "hopes",
];
/// Capitalised words that are not names.
const NOT_NAMES: [&str; 12] = [
    "The", "A", "An", "He", "She", "They", "His", "Her", "Their", "Who", "In", "At",
];

#[derive(Clone)]
struct Note {
    path: String,
    title: String,
    text: String,
    bullets: Vec<Bullet>,
}

fn finding(kind: &str, path: &str, line: Option<usize>, message: String) -> Value {
    json!({"kind": kind, "path": path, "line": line, "message": message})
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The name given with a relation word, as in "a brother, Owen," or "her cousin Theo".
fn named_relative(text: &str, relation: &str) -> Option<Option<String>> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let at = tokens.iter().position(|t| {
        t.trim_matches(|c: char| !c.is_alphanumeric())
            .eq_ignore_ascii_case(relation)
    })?;
    let name = tokens[at + 1..]
        .iter()
        .take(3)
        .map(|t| t.trim_matches(|c: char| !c.is_alphanumeric()))
        .find(|t| {
            t.chars().next().is_some_and(char::is_uppercase)
                && t.len() > 1
                && !NOT_NAMES.contains(t)
        })
        .map(str::to_owned);
    Some(name)
}

/// The notes as they are on disk, so line numbers match the files.
fn load(s: &Store) -> Result<Vec<Note>> {
    let db = s.db()?;
    let rows: Vec<(String, String)> = db
        .prepare("SELECT path, title FROM notes ORDER BY path")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut notes = vec![];
    for (path, title) in rows {
        let Some(text) = s.raw(&path)? else { continue };
        notes.push(Note {
            bullets: bullets(&text),
            path,
            title,
            text,
        });
    }
    Ok(notes)
}

/// Every finding, in note order.
pub fn findings(s: &Store) -> Result<Vec<Value>> {
    let notes = load(s)?;
    let today = today();
    let mut out = vec![];
    let links = |note: &Note, target: &str| {
        let key = target.trim_end_matches(".md");
        let stem = std::path::Path::new(key)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(key);
        note.text.contains(&format!("[[{key}")) || note.text.contains(&format!("[[{stem}"))
    };
    // Content words of every statement, for duplicates across the vault.
    let all: Vec<(usize, &Bullet)> = notes
        .iter()
        .enumerate()
        .flat_map(|(i, n)| n.bullets.iter().map(move |b| (i, b)))
        .collect();
    let prepared: Vec<crate::near::Words> = all
        .iter()
        .map(|(_, b)| crate::near::Words::new(&b.text))
        .collect();
    let mut reported = BTreeSet::new();
    for (a, (i, x)) in all.iter().enumerate() {
        for (k, (j, y)) in all.iter().enumerate().skip(a + 1) {
            if !prepared[a].repeated_by(&prepared[k]) && !prepared[k].repeated_by(&prepared[a]) {
                continue;
            }
            let (n, m) = (&notes[*i], &notes[*j]);
            if i == j {
                out.push(
                    json!({"kind": "near_duplicate", "path": n.path, "line": y.line,
                    "statement": y.text, "duplicate_of_line": x.line,
                    "message": format!("Repeats line {}: {}", x.line, x.text),
                    "fixable": true}),
                );
            } else if reported.insert((n.path.clone(), m.path.clone())) {
                let linked = links(n, &m.path) || links(m, &n.path);
                out.push(json!({"kind": "near_duplicate", "path": m.path, "line": y.line,
                    "statement": y.text, "existing_path": n.path, "existing_line": x.line,
                    "message": format!("Also in {} line {}{}", n.path, x.line,
                        if linked { "" } else { ", and the notes do not link each other" }),
                    "fixable": !linked && !n.path.starts_with("profile/") && !m.path.starts_with("profile/")}));
            }
        }
    }
    // Relatives the vault names, by relation.
    let mut named: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for n in &notes {
        for b in &n.bullets {
            for r in RELATIVES {
                if let Some(Some(name)) = named_relative(&b.text, r) {
                    named.entry(r).or_default().insert(name);
                }
            }
        }
        if n.path.starts_with("knowledge/people/") {
            let body = words(&n.text);
            for r in RELATIVES {
                if body.iter().any(|w| w == r) {
                    named.entry(r).or_default().insert(n.title.clone());
                }
            }
        }
    }
    for n in &notes {
        let (meta, _) = parse(&n.text).unwrap_or_default();
        if n.path.starts_with("projects/") {
            let recorded = crate::status::recorded(&meta);
            if let Some(e) = crate::status::infer(&meta, &n.bullets, &today)
                && crate::status::contradicts(&recorded, e.status)
            {
                out.push(
                    json!({"kind": "status_contradiction", "path": n.path, "line": e.line,
                    "status": recorded, "inferred": e.status, "because": e.because,
                    "message": format!("status is {recorded}, but the note says: {}", e.because),
                    "fixable": true}),
                );
            }
        }
        if let Some(_preference) = crate::sections::scheme(&n.path) {
            for b in n.bullets.iter().filter(|b| b.heading.is_empty()) {
                out.push(
                    json!({"kind": "outside_heading", "path": n.path, "line": b.line,
                    "statement": b.text,
                    "message": "Sits above every category heading".to_owned(), "fixable": true}),
                );
            }
        }
        let subject = if n.path.starts_with("profile/") {
            "Profile"
        } else {
            n.title.as_str()
        };
        for b in &n.bullets {
            let pieces = crate::split::split(&b.text, subject);
            if pieces.len() > 1 {
                let elsewhere: Vec<_> = pieces.iter().filter_map(|p| p.about.clone()).collect();
                out.push(json!({"kind": "combined_statement", "path": n.path, "line": b.line,
                    "statement": b.text,
                    "pieces": pieces.iter().map(|p| &p.claim).collect::<Vec<_>>(),
                    "message": if elsewhere.is_empty() {
                        format!("Joins {} facts", pieces.len())
                    } else {
                        format!("Joins {} facts; part is about {}", pieces.len(), elsewhere.join(", "))
                    },
                    "fixable": elsewhere.is_empty()}));
            }
            let events: Vec<String> = b
                .tag
                .effective
                .iter()
                .cloned()
                .chain(mentioned(&b.text))
                .collect();
            let future = words(&b.text).iter().any(|w| FUTURE.contains(&w.as_str()));
            if let Some(learned) = &b.tag.learned {
                if cmp(learned, &today) == Ordering::Greater {
                    out.push(finding(
                        "date_anomaly",
                        &n.path,
                        Some(b.line),
                        format!("Learned {learned}, which is after today"),
                    ));
                } else if !future
                    && let Some(later) =
                        events.iter().find(|d| cmp(d, learned) == Ordering::Greater)
                {
                    out.push(finding("date_anomaly", &n.path, Some(b.line), format!(
                        "Describes {later} but was learned {learned}: record when it happened as effective, or check the date")));
                }
            }
            for r in RELATIVES {
                if let Some(None) = named_relative(&b.text, r)
                    && let Some(names) = named.get(r)
                {
                    out.push(finding(
                        "ambiguous_person",
                        &n.path,
                        Some(b.line),
                        format!(
                            "Mentions a {r} without a name; the vault names {} as a {r}",
                            names.iter().cloned().collect::<Vec<_>>().join(" and ")
                        ),
                    ));
                }
            }
        }
        // Another note named in this one's statements but not linked.
        let said = format!(
            " {} ",
            words(
                &n.bullets
                    .iter()
                    .map(|b| b.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            )
            .join(" ")
        );
        for m in &notes {
            let title = words(&m.title);
            if m.path == n.path
                || m.path.starts_with("profile/")
                || m.path.starts_with("journal/")
                || title.iter().map(String::len).sum::<usize>() < 5
                || links(n, &m.path)
            {
                continue;
            }
            if said.contains(&format!(" {} ", title.join(" "))) {
                out.push(
                    json!({"kind": "missing_related", "path": n.path, "line": null,
                    "related_path": m.path, "related_title": m.title,
                    "message": format!("Mentions {} without a Related link", m.title),
                    "fixable": true}),
                );
            }
        }
    }
    for f in &mut out {
        if f.get("fixable").is_none() {
            f["fixable"] = json!(false);
        }
    }
    Ok(out)
}

/// Stage one proposal per note with the fixes rules can make safely, for the owner to review.
pub fn stage_fixes(s: &Store, findings: &[Value]) -> Result<Vec<Value>> {
    let waiting = pending(s)?;
    let mut by_note: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for f in findings.iter().filter(|f| f["fixable"] == true) {
        by_note
            .entry(f["path"].as_str().unwrap_or_default().to_owned())
            .or_default()
            .push(f);
    }
    let mut staged = vec![];
    for (path, fixes) in by_note {
        let before = effective(s, &path, &waiting)?;
        let Some(text) = before.current.clone() else {
            continue;
        };
        // Fixes refer to the file's lines; build on the file, not a pending proposal.
        let mut doc = Doc::read(&text)?;
        let mut done = vec![];
        for f in &fixes {
            let statement = f["statement"].as_str().unwrap_or_default();
            match f["kind"].as_str().unwrap_or_default() {
                "status_contradiction" => {
                    doc.meta.insert(
                        "status".into(),
                        f["inferred"].as_str().unwrap_or("active").into(),
                    );
                    done.push(format!(
                        "set status to {}",
                        f["inferred"].as_str().unwrap_or("")
                    ));
                }
                "near_duplicate" if f.get("existing_path").is_none() => {
                    if remove(&mut doc, statement) {
                        done.push(format!("drop repeat of line {}", f["duplicate_of_line"]));
                    }
                }
                "near_duplicate" | "missing_related" => {
                    let target = f["existing_path"]
                        .as_str()
                        .or(f["related_path"].as_str())
                        .unwrap_or_default();
                    let title = s
                        .db()?
                        .query_row("SELECT title FROM notes WHERE path = ?", [target], |r| {
                            r.get::<_, String>(0)
                        })
                        .unwrap_or_else(|_| target.to_owned());
                    let link = format!("- [[{}|{title}]]", target.trim_end_matches(".md"));
                    let related = doc.special("Related");
                    if !related.contains(&link) {
                        related.push(link);
                        done.push(format!("link {target}"));
                    }
                }
                "combined_statement" => {
                    let pieces: Vec<String> = f["pieces"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|p| p.as_str().map(str::to_owned))
                        .collect();
                    if replace_split(&mut doc, statement, &pieces) {
                        done.push(format!("split line {}", f["line"]));
                    }
                }
                _ => {}
            }
        }
        if fixes.iter().any(|f| f["kind"] == "outside_heading") {
            let moved = crate::sections::file_loose(&mut doc, &path);
            if moved > 0 {
                done.push(format!("file {moved} statements under headings"));
            }
        }
        if done.is_empty() {
            continue;
        }
        let new = doc.render()?;
        if new == text {
            continue;
        }
        let reason = format!("Audit fixes: {}", done.join("; "));
        let outcome = stage_as(s, &path, &before, &new, SOURCE, &reason, true)?;
        staged
            .push(json!({"path": path, "fixes": done, "proposal_id": outcome.get("proposal_id")}));
    }
    s.sync(&format!("memory({SOURCE}): stage audit fixes"))?;
    Ok(staged)
}

/// Remove the last statement line whose text is `statement`.
fn remove(doc: &mut Doc, statement: &str) -> bool {
    for g in doc.groups().into_iter().rev() {
        if let Some(&i) = doc
            .statement_lines(g)
            .iter()
            .rev()
            .find(|&&i| crate::note::bare(&doc.lines(g)[i]) == statement)
        {
            doc.lines_mut(g).remove(i);
            return true;
        }
    }
    false
}

/// Replace a statement with its pieces, each keeping the original tag.
fn replace_split(doc: &mut Doc, statement: &str, pieces: &[String]) -> bool {
    for g in doc.groups() {
        if let Some(i) = doc
            .statement_lines(g)
            .into_iter()
            .find(|&i| crate::note::bare(&doc.lines(g)[i]) == statement)
        {
            let tag = crate::note::provenance(&doc.lines(g)[i]);
            let lines: Vec<String> = pieces
                .iter()
                .map(|p| match &tag {
                    Some(t) => format!("- {p} _({t})_"),
                    None => format!("- {p}"),
                })
                .collect();
            doc.lines_mut(g).splice(i..=i, lines);
            return true;
        }
    }
    false
}
