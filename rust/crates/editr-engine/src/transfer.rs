//! Bringing memories over from another Mac: adding what this Mac doesn't have, or replacing
//! every memory here with the other Mac's.
//!
//! The app reads the other Mac's notes over the phone connection and sends them here as
//! `{source, notes: [{path, raw}]}`. Nothing is written until the owner has seen a preview:
//!
//! - `transfer preview-import` / `transfer import`: notes this Mac lacks are added whole; for
//!   notes both have, only statements this Mac lacks are added, under the same heading (and
//!   `###` branch) and with their source tags. With `review` the changes wait in the Review
//!   Queue; without it they are written at once, with a backup kept for a week.
//! - `transfer preview-replace` / `transfer replace`: every memory note here becomes the other
//!   Mac's; notes only here are removed. A backup of everything replaced is kept for a month,
//!   and `reorganize revert` puts it all back.
use anyhow::{Context, Result, ensure};
use editr_core::statement::{bare, bullets, is_special};
use editr_core::storage::{Store, fenced, hash, is_memory_path};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Incoming {
    path: String,
    raw: String,
}
#[derive(Deserialize)]
struct Input {
    source: String,
    notes: Vec<Incoming>,
}

fn key(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// `local` with every statement of `incoming` it lacks, placed under the same `## ` heading
/// and `### ` branch (created at the end, before Related and History, when missing). Returns
/// the new text and how many statements were added.
pub fn merge(local: &str, incoming: &str) -> (String, usize) {
    let have: BTreeSet<String> = bullets(local).iter().map(|b| key(&b.text)).collect();
    let mut wanted: Vec<(String, Option<String>, String)> = vec![];
    for b in bullets(incoming) {
        let k = key(&b.text);
        if k.is_empty()
            || have.contains(&k)
            || wanted.iter().any(|(_, _, raw)| key(&bare(raw)) == k)
        {
            continue;
        }
        wanted.push((
            b.heading.clone(),
            b.sub.clone(),
            b.raw.trim_end().to_owned(),
        ));
    }
    if wanted.is_empty() {
        return (local.to_owned(), 0);
    }
    let mut lines: Vec<String> = local.lines().map(str::to_owned).collect();
    let added = wanted.len();
    for (heading, sub, raw) in wanted {
        // Where the section (and branch) is, and its last statement line. Headings in a code
        // block are code.
        let code = fenced(&lines);
        let start = lines.iter().zip(&code).position(|(l, code)| {
            !code
                && l.trim_start()
                    .strip_prefix("## ")
                    .is_some_and(|h| h.trim() == heading)
        });
        let end_of = |from: usize, lines: &[String], level: &str| {
            lines
                .iter()
                .enumerate()
                .skip(from + 1)
                .find(|(i, l)| {
                    if code[*i] {
                        return false;
                    }
                    let t = l.trim_start();
                    t.starts_with("## ") || (level == "###" && t.starts_with("### "))
                })
                .map(|(i, _)| i)
                .unwrap_or(lines.len())
        };
        let insert_at = |from: usize, to: usize, lines: &[String]| {
            // After the last non-blank line of the block.
            (from..to)
                .rev()
                .find(|&i| !lines[i].trim().is_empty())
                .map(|i| i + 1)
                .unwrap_or(from + 1)
        };
        let at = match (start, heading.is_empty()) {
            (Some(s), false) => {
                let section_end = end_of(s, &lines, "##");
                match &sub {
                    Some(branch) => match (s + 1..section_end).find(|&i| {
                        !code[i]
                            && lines[i]
                                .trim_start()
                                .strip_prefix("### ")
                                .is_some_and(|h| h.trim() == branch)
                    }) {
                        Some(b) => insert_at(b, end_of(b, &lines, "###").min(section_end), &lines),
                        None => {
                            let at = insert_at(s, section_end, &lines);
                            lines.splice(
                                at..at,
                                [String::new(), format!("### {branch}"), String::new()],
                            );
                            at + 3
                        }
                    },
                    None => insert_at(s, section_end, &lines),
                }
            }
            _ => {
                // A new section at the end, before EditR's own Related and History.
                let at = lines
                    .iter()
                    .zip(&code)
                    .position(|(l, code)| {
                        !code && l.trim_start().strip_prefix("## ").is_some_and(is_special)
                    })
                    .unwrap_or(lines.len());
                let mut block = vec![];
                if at > 0 && !lines[at - 1].trim().is_empty() {
                    block.push(String::new());
                }
                if !heading.is_empty() {
                    block.push(format!("## {heading}"));
                    block.push(String::new());
                }
                if let Some(branch) = &sub {
                    block.push(format!("### {branch}"));
                    block.push(String::new());
                }
                let n = block.len();
                lines.splice(at..at, block);
                if at + n < lines.len() {
                    lines.insert(at + n, String::new());
                }
                at + n
            }
        };
        lines.insert(at, raw);
    }
    let mut text = lines.join("\n");
    if local.ends_with('\n') || !text.ends_with('\n') {
        text.push('\n');
    }
    (text, added)
}

fn input(a: &Value) -> Result<Input> {
    let text = a["content"].as_str().context("Missing notes")?;
    let input: Input = serde_json::from_str(text).context("Transfer input must be JSON")?;
    ensure!(
        !input.source.trim().is_empty(),
        "Name the {} the memories come from",
        crate::OTHER_KIND
    );
    let mut seen = BTreeSet::new();
    for n in &input.notes {
        ensure!(is_memory_path(&n.path), "{} isn't a memory note", n.path);
        ensure!(seen.insert(n.path.clone()), "{} is sent twice", n.path);
    }
    Ok(input)
}

/// For each incoming note: the note here, and what it would become.
struct Plan {
    changes: Vec<(String, Option<String>, Option<String>)>,
    new_notes: Vec<String>,
    merged: BTreeMap<String, usize>,
    removed: Vec<String>,
}

fn plan_import(s: &Store, input: &Input) -> Result<Plan> {
    let mut plan = Plan {
        changes: vec![],
        new_notes: vec![],
        merged: BTreeMap::new(),
        removed: vec![],
    };
    for n in &input.notes {
        s.note_path(&n.path)?;
        match s.raw(&n.path)? {
            None => {
                plan.new_notes.push(n.path.clone());
                plan.changes
                    .push((n.path.clone(), None, Some(n.raw.clone())));
            }
            Some(local) => {
                let (text, added) = merge(&local, &n.raw);
                if added > 0 {
                    plan.merged.insert(n.path.clone(), added);
                    plan.changes.push((n.path.clone(), Some(local), Some(text)));
                }
            }
        }
    }
    Ok(plan)
}

fn plan_replace(s: &Store, input: &Input) -> Result<Plan> {
    let mut plan = Plan {
        changes: vec![],
        new_notes: vec![],
        merged: BTreeMap::new(),
        removed: vec![],
    };
    let incoming: BTreeSet<&str> = input.notes.iter().map(|n| n.path.as_str()).collect();
    for n in &input.notes {
        s.note_path(&n.path)?;
        let before = s.raw(&n.path)?;
        if before.is_none() {
            plan.new_notes.push(n.path.clone());
        }
        if before.as_deref() != Some(n.raw.as_str()) {
            plan.changes
                .push((n.path.clone(), before, Some(n.raw.clone())));
        }
    }
    for (rel, _) in s.files()? {
        if is_memory_path(&rel) && !incoming.contains(rel.as_str()) {
            plan.removed.push(rel.clone());
            plan.changes.push((rel.clone(), s.raw(&rel)?, None));
        }
    }
    Ok(plan)
}

fn summary(plan: &Plan, kept: usize) -> Value {
    json!({
        "new_notes": plan.new_notes,
        "merged": plan.merged.iter().map(|(p, n)| json!({"path": p, "statements": n})).collect::<Vec<_>>(),
        "statements": plan.merged.values().sum::<usize>(),
        "removed": plan.removed,
        "changed": plan.changes.len(),
        "unchanged": kept,
        // What the owner confirms against: a preview older than the notes is refused.
        "fingerprint": hash(
            plan.changes
                .iter()
                .map(|(p, b, a)| format!("{p}\u{0}{}\u{0}{}", b.as_deref().map(|t| hash(t.as_bytes())).unwrap_or_default(), a.as_deref().map(|t| hash(t.as_bytes())).unwrap_or_default()))
                .collect::<Vec<_>>()
                .join("\n")
                .as_bytes(),
        ),
    })
}

pub fn run(s: &Store, cmd: &str, a: &Value) -> Result<Value> {
    let input = input(a)?;
    let source = input.source.trim().to_owned();
    // The preview's fingerprint must match what would be written now, so a confirmation
    // can't apply to changes the owner didn't see.
    let confirmed = |plan: &Plan| -> Result<()> {
        let expected = a["confirm"].as_str().context("Confirm the preview first")?;
        ensure!(
            summary(plan, 0)["fingerprint"] == expected,
            "The memories changed since the preview. Look at the preview again."
        );
        Ok(())
    };
    match cmd {
        "transfer preview-import" => {
            let plan = plan_import(s, &input)?;
            Ok(summary(&plan, input.notes.len() - plan.changes.len()))
        }
        "transfer import" => {
            let plan = plan_import(s, &input)?;
            confirmed(&plan)?;
            ensure!(
                !plan.changes.is_empty(),
                "This {} already has all of these memories",
                crate::THIS_KIND
            );
            if a["review"] == true || a["review"].as_str() == Some("true") {
                let mut proposals = vec![];
                for (path, before, after) in &plan.changes {
                    let reason = match before {
                        None => format!("New memory from {source}"),
                        Some(_) => format!(
                            "{} memories from {source}",
                            plan.merged.get(path).copied().unwrap_or(0)
                        ),
                    };
                    let base = before.as_deref().map(|t| hash(t.as_bytes()));
                    let r = s.propose(
                        path,
                        after.as_deref(),
                        &format!("mac: {source}"),
                        &reason,
                        base.as_deref(),
                    )?;
                    proposals.push(r);
                }
                Ok(
                    json!({"review": true, "proposals": proposals.len(), "summary": summary(&plan, 0)}),
                )
            } else {
                let applied = crate::reorganize::record_and_apply(
                    s,
                    "import",
                    &format!("Added memories from {source}"),
                    &source,
                    plan.changes.clone(),
                )?;
                Ok(json!({"review": false, "backup": applied, "summary": summary(&plan, 0)}))
            }
        }
        "transfer preview-replace" => {
            let plan = plan_replace(s, &input)?;
            Ok(summary(
                &plan,
                input
                    .notes
                    .len()
                    .saturating_sub(plan.changes.len() - plan.removed.len()),
            ))
        }
        "transfer replace" => {
            let plan = plan_replace(s, &input)?;
            confirmed(&plan)?;
            ensure!(
                !plan.changes.is_empty(),
                "This {}'s memories already match",
                crate::THIS_KIND
            );
            let applied = crate::reorganize::record_and_apply(
                s,
                "replace",
                &format!("Replaced every memory with {source}'s"),
                &source,
                plan.changes.clone(),
            )?;
            Ok(json!({"backup": applied, "summary": summary(&plan, 0)}))
        }
        _ => anyhow::bail!("Unknown command: {cmd}"),
    }
}
