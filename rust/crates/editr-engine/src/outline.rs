//! Structured editing for the Atlas: a note as sections of statements.
//!
//! The Atlas edits statements and sections; the note stays plain Markdown that AIs read through
//! MCP. Edits follow the write mode, and in Approval Queue mode they build on the note's pending
//! proposal so one proposal per note collects every change.
use crate::note::{
    Doc, Effective, Group, bare, blocks, effective, is_topic, literal, pending, provenance, stage,
    sub_heading, sub_headings,
};
use anyhow::{Context, Result, bail, ensure};
use editr_core::storage::{Store, hash, today};
use serde::Deserialize;
use serde_json::{Value, json};

/// One structured change. `section` names a topic section; none means the note's opening list.
#[derive(Deserialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    Add {
        section: Option<String>,
        #[serde(default)]
        subsection: Option<String>,
        text: String,
    },
    Edit {
        section: Option<String>,
        index: usize,
        text: String,
    },
    Remove {
        section: Option<String>,
        index: usize,
    },
    Move {
        section: Option<String>,
        index: usize,
        to_section: Option<String>,
        #[serde(default)]
        to_subsection: Option<String>,
    },
    RenameSubsection {
        section: String,
        subsection: String,
        heading: String,
    },
    /// Remove a sub-branch heading. Its statements stay in the section, above the sub-branches.
    RemoveSubsection {
        section: String,
        subsection: String,
    },
    /// Place the note in the memory map, such as "Academics / MSc". None removes the branch.
    SetBranch {
        branch: Option<String>,
    },
    AddSection {
        heading: String,
    },
    RenameSection {
        section: String,
        heading: String,
    },
    /// Remove a section heading. Its statements move to the note's opening list.
    RemoveSection {
        section: String,
    },
    /// Move a section up (negative) or down among the topic sections.
    MoveSection {
        section: String,
        offset: i64,
    },
}

fn open(s: &Store, path: &str) -> Result<(Effective, Doc)> {
    s.note_path(path)?;
    let before = effective(s, path, &pending(s)?)?;
    let doc = Doc::read(before.text.as_deref().context("Memory not found")?)?;
    Ok((before, doc))
}
/// The version a client edits against: the text it was shown, including pending changes.
fn version(before: &Effective) -> String {
    before
        .text
        .as_ref()
        .map_or("absent".into(), |t| hash(t.as_bytes()))
}
fn group(doc: &Doc, section: Option<&str>) -> Result<Group> {
    match section.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(name) => {
            Ok(Some(doc.find(name).with_context(|| {
                format!("Section {name} no longer exists")
            })?))
        }
    }
}
fn statement(doc: &Doc, g: Group, index: usize) -> Result<usize> {
    doc.statement_lines(g)
        .get(index)
        .copied()
        .context("That memory changed. Reload the note.")
}
fn section_name(name: &str) -> Result<String> {
    let name = literal(name);
    ensure!(
        !name.is_empty() && !name.contains(['\r', '\n']) && is_topic(&name),
        "Enter a single section name other than Related or History"
    );
    Ok(name)
}

fn destination(doc: &mut Doc, section: Option<&str>) -> Result<Group> {
    section
        .filter(|s| !s.trim().is_empty())
        .map(|name| section_name(name).map(|name| doc.topic(&name)))
        .transpose()
}

fn line(text: &str, provenance: Option<String>) -> Result<String> {
    let text = text.trim();
    ensure!(
        !text.is_empty() && !text.contains(['\r', '\n']),
        "Enter the memory as one line"
    );
    ensure!(
        !text.starts_with('#'),
        "Start the memory with a word, not #"
    );
    Ok(match provenance {
        Some(p) => format!("- {text} _({p})_"),
        None => format!("- {text} _(user · learned {})_", today()),
    })
}

/// The note as the Atlas shows it: statements grouped by section, with links and history.
pub fn read(s: &Store, path: &str) -> Result<Value> {
    let (before, doc) = open(s, path)?;
    // Where each statement came from, newest first, for the provenance view.
    let mut records = s.records(&editr_core::provenance::note_key(
        path,
        before.text.as_deref(),
    ))?;
    records.reverse();
    let evidence = |text: &str| -> Vec<&editr_core::provenance::Record> {
        let key = editr_core::provenance::key(text);
        records.iter().filter(|r| r.key == key).collect()
    };
    let groups: Vec<Value> = doc
        .groups()
        .into_iter()
        .map(|g| {
            let lines = doc.lines(g);
            json!({
                "heading": g.map(|i| doc.sections[i].0.clone()),
                "subsections": doc.subs(g),
                "statements": doc.statement_lines(g).into_iter().map(|i| {
                    let tag = editr_core::statement::Tag::parse(
                        provenance(&lines[i]).as_deref().unwrap_or(""),
                    );
                    json!({
                        "text": bare(&lines[i]),
                        "source": provenance(&lines[i]),
                        "sub": doc.sub_of(g, i),
                        "tag": tag,
                        "evidence": evidence(&lines[i]),
                    })
                }).collect::<Vec<_>>(),
            })
        })
        .collect();
    let section = |name: &str| -> Vec<String> {
        doc.sections
            .iter()
            .filter(|(h, _)| h.eq_ignore_ascii_case(name))
            .flat_map(|(_, l)| l)
            .filter(|l| !l.trim().is_empty())
            .map(|l| bare(l))
            .collect()
    };
    Ok(json!({
        "path": path,
        "title": doc.meta.get("title").and_then(|v| v.as_str()).unwrap_or(path),
        "version": version(&before),
        "pending": !before.merged.is_empty(),
        "branch": doc.branch(),
        "groups": groups,
        "related": section("Related"),
        "history": section("History"),
    }))
}

fn apply_op(doc: &mut Doc, op: Op) -> Result<()> {
    match op {
        Op::Add {
            section,
            subsection,
            text,
        } => {
            let g = destination(doc, section.as_deref())?;
            let line = line(&text, None)?;
            doc.append_in(g, g.and(subsection.as_deref()), line);
        }
        Op::Edit {
            section,
            index,
            text,
        } => {
            let g = group(doc, section.as_deref())?;
            let i = statement(doc, g, index)?;
            let old = doc.lines(g)[i].clone();
            doc.lines_mut(g)[i] = line(&text, provenance(&old))?;
        }
        Op::Remove { section, index } => {
            let g = group(doc, section.as_deref())?;
            let i = statement(doc, g, index)?;
            doc.lines_mut(g).remove(i);
        }
        Op::Move {
            section,
            index,
            to_section,
            to_subsection,
        } => {
            let g = group(doc, section.as_deref())?;
            let i = statement(doc, g, index)?;
            let moved = doc.lines_mut(g).remove(i);
            let to = destination(doc, to_section.as_deref())?;
            doc.append_in(to, to.and(to_subsection.as_deref()), moved);
        }
        Op::RenameSubsection {
            section,
            subsection,
            heading,
        } => {
            let g = group(doc, Some(&section))?;
            let new = section_name(&heading)?;
            let lines = doc.lines_mut(g);
            let heads = sub_headings(lines);
            ensure!(
                !heads
                    .iter()
                    .any(|&i| sub_heading(&lines[i])
                        .is_some_and(|h| h.eq_ignore_ascii_case(&new)
                            && !h.eq_ignore_ascii_case(&subsection))),
                "That sub-branch already exists"
            );
            let at = heads
                .into_iter()
                .find(|&i| {
                    sub_heading(&lines[i]).is_some_and(|h| h.eq_ignore_ascii_case(&subsection))
                })
                .with_context(|| format!("Sub-branch {subsection} no longer exists"))?;
            lines[at] = format!("### {new}");
        }
        Op::RemoveSubsection {
            section,
            subsection,
        } => {
            let g = group(doc, Some(&section))?;
            let lines = doc.lines_mut(g);
            let heads = sub_headings(lines);
            let k = heads
                .iter()
                .position(|&i| {
                    sub_heading(&lines[i]).is_some_and(|h| h.eq_ignore_ascii_case(&subsection))
                })
                .with_context(|| format!("Sub-branch {subsection} no longer exists"))?;
            let end = heads.get(k + 1).copied().unwrap_or(lines.len());
            let moved: Vec<String> = lines.drain(heads[k]..end).skip(1).collect();
            for block in blocks(moved) {
                doc.append_block_in(g, None, block);
            }
        }
        Op::SetBranch { branch } => doc.set_branch(branch.as_deref()),
        Op::AddSection { heading: name } => {
            let name = section_name(&name)?;
            ensure!(doc.find(&name).is_none(), "That section already exists");
            doc.topic(&name);
        }
        Op::RenameSection {
            section,
            heading: name,
        } => {
            let i = group(doc, Some(&section))?.context("Choose a section")?;
            let new = section_name(&name)?;
            ensure!(
                doc.find(&new).is_none_or(|j| j == i),
                "That section already exists"
            );
            doc.sections[i].0 = new;
        }
        Op::RemoveSection { section } => {
            let i = group(doc, Some(&section))?.context("Choose a section")?;
            let (_, lines) = doc.sections.remove(i);
            for block in blocks(lines) {
                let mut block = block.into_iter();
                if let Some(first) = block.next() {
                    doc.append(None, first);
                }
                doc.main.extend(block);
            }
        }
        Op::MoveSection { section, offset } => {
            let i = group(doc, Some(&section))?.context("Choose a section")?;
            let topics: Vec<usize> = doc.groups().into_iter().flatten().collect();
            let at = topics.iter().position(|t| *t == i).unwrap() as i64;
            let to = at.saturating_add(offset).clamp(0, topics.len() as i64 - 1) as usize;
            if topics[to] != i {
                let item = doc.sections.remove(i);
                doc.sections.insert(topics[to], item);
            }
        }
    }
    Ok(())
}

/// Apply Atlas edits to one note against the version the client was shown.
pub fn edit(s: &Store, path: &str, input: &Value) -> Result<Value> {
    let ops: Vec<Op> = serde_json::from_value(input["ops"].clone()).context("Missing ops")?;
    ensure!(!ops.is_empty(), "Nothing to change");
    let (before, mut doc) = open(s, path)?;
    ensure!(
        input["version"].as_str() == Some(version(&before).as_str()),
        "This memory changed since it was opened. Reload it and try again."
    );
    let count = ops.len();
    for mut op in ops {
        // A new profile or preference statement without a section goes under its category.
        if let (Some(preference), Op::Add { section, text, .. }) =
            (crate::sections::scheme(path), &mut op)
            && section.as_deref().is_none_or(|s| s.trim().is_empty())
        {
            *section = Some(crate::sections::classify(text, preference).to_owned());
        }
        apply_op(&mut doc, op)?;
    }
    let text = doc.render()?;
    if before.text.as_deref() == Some(text.as_str()) {
        bail!("Nothing changed");
    }
    let reason = format!(
        "Edit {} in Atlas",
        if count == 1 { "a memory" } else { "memories" }
    );
    let outcome = stage(s, path, &before, &text, "user", &reason)?;
    Ok(json!({"path": path, "proposal_id": outcome.get("proposal_id")}))
}

/// Move one statement to a section of another note.
pub fn transfer(s: &Store, path: &str, input: &Value) -> Result<Value> {
    let to_path = input["to_path"]
        .as_str()
        .context("Choose a memory to move to")?;
    ensure!(to_path != path, "Choose a different memory");
    let index = input["index"].as_u64().context("Missing index")? as usize;
    let section = input["section"].as_str();
    let (before, mut doc) = open(s, path)?;
    ensure!(
        input["version"].as_str() == Some(version(&before).as_str()),
        "This memory changed since it was opened. Reload it and try again."
    );
    let (target_before, mut target) = open(s, to_path)?;
    let g = group(&doc, section)?;
    let i = statement(&doc, g, index)?;
    let moved = doc.lines_mut(g).remove(i);
    let to = destination(&mut target, input["to_section"].as_str())?;
    target.append(to, moved);
    let title = target
        .meta
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or(to_path)
        .to_owned();
    let into = stage(
        s,
        to_path,
        &target_before,
        &target.render()?,
        "user",
        "Move a memory here in Atlas",
    )?;
    let from = stage(
        s,
        path,
        &before,
        &doc.render()?,
        "user",
        &format!("Move a memory to {title} in Atlas"),
    )?;
    Ok(json!({"proposal_id": from.get("proposal_id").or(into.get("proposal_id"))}))
}

/// The memory map for the Atlas: categories, branches, notes and statement counts.
pub fn map_read(s: &Store) -> Result<Value> {
    Ok(json!(editr_core::map::build(&s.db()?)?))
}

/// Every note placed under a map node, with its current place in the map.
fn notes_under(s: &Store, path: &[String]) -> Result<Vec<(String, Vec<String>)>> {
    fn walk(node: &editr_core::map::Node, at: Vec<String>, out: &mut Vec<(String, Vec<String>)>) {
        for n in &node.notes {
            out.push((n.path.clone(), at.clone()));
        }
        for c in &node.children {
            let mut next = at.clone();
            next.push(c.name.clone());
            walk(c, next, out);
        }
    }
    let mut level = editr_core::map::build(&s.db()?)?;
    let mut node = None;
    for name in path {
        let found = level
            .into_iter()
            .find(|n| n.name.eq_ignore_ascii_case(name))
            .with_context(|| format!("Branch {name} no longer exists"))?;
        level = found.children.clone();
        node = Some(found);
    }
    let mut out = vec![];
    if let Some(node) = node {
        walk(&node, path.to_vec(), &mut out);
    }
    Ok(out)
}

/// Rename a category or branch everywhere it appears: profile section and sub-branch headings,
/// and the `branch:` of every note under it. Each changed note is staged once.
pub fn map_rename(s: &Store, input: &Value) -> Result<Value> {
    let path: Vec<String> =
        serde_json::from_value(input["path"].clone()).context("Choose a branch")?;
    ensure!(!path.is_empty() && path.len() <= 3, "Choose a branch");
    let to = section_name(input["to"].as_str().context("Enter a new name")?)?;
    ensure!(
        !path[0].eq_ignore_ascii_case("Preferences") || path.len() > 1,
        "Preferences is kept by EditR. Rename its sections instead."
    );
    let mut changed = vec![];
    // Headings inside the profile or preferences note.
    let (note, rest): (&str, &[String]) = if path[0].eq_ignore_ascii_case("Preferences") {
        ("profile/preferences.md", &path[1..])
    } else {
        ("profile/core.md", &path[..])
    };
    let op = match rest {
        [section] => Some(Op::RenameSection {
            section: section.clone(),
            heading: to.clone(),
        }),
        [section, sub] => Some(Op::RenameSubsection {
            section: section.clone(),
            subsection: sub.clone(),
            heading: to.clone(),
        }),
        _ => None,
    };
    if let (Some(op), Ok((before, mut doc))) = (op, open(s, note)) {
        let has = match &op {
            Op::RenameSection { section, .. } => doc.find(section).is_some(),
            Op::RenameSubsection {
                section,
                subsection,
                ..
            } => doc.find(section).is_some_and(|g| {
                doc.subs(Some(g))
                    .iter()
                    .any(|h| h.eq_ignore_ascii_case(subsection))
            }),
            _ => false,
        };
        if has {
            apply_op(&mut doc, op)?;
            stage(
                s,
                note,
                &before,
                &doc.render()?,
                "user",
                "Rename a branch in Atlas",
            )?;
            changed.push(note.to_owned());
        }
    }
    // Notes under the branch keep their place below the renamed level.
    for (note, place) in notes_under(s, &path)? {
        let mut place = place;
        place[path.len() - 1] = to.clone();
        let (before, mut doc) = open(s, &note)?;
        doc.set_branch(Some(&place.join(" / ")));
        stage(
            s,
            &note,
            &before,
            &doc.render()?,
            "user",
            "Rename a branch in Atlas",
        )?;
        changed.push(note);
    }
    ensure!(!changed.is_empty(), "Nothing to rename");
    Ok(json!({"changed": changed}))
}

/// Apply an organization: place notes on branches and move profile statements into
/// sub-branches. Each note is checked against the version it was read at and staged once.
pub fn map_apply(s: &Store, input: &Value) -> Result<Value> {
    #[derive(Deserialize)]
    struct Placement {
        path: String,
        branch: String,
    }
    #[derive(Deserialize)]
    struct Statement {
        path: String,
        section: Option<String>,
        index: usize,
        sub: Option<String>,
        /// Move into another category of the same note, such as academics or family.
        #[serde(default)]
        to_section: Option<String>,
    }
    let notes: Vec<Placement> = serde_json::from_value(input["notes"].clone()).unwrap_or_default();
    let statements: Vec<Statement> =
        serde_json::from_value(input["statements"].clone()).unwrap_or_default();
    let versions = input["versions"].as_object();
    let mut paths: Vec<String> = notes.iter().map(|n| n.path.clone()).collect();
    paths.extend(statements.iter().map(|m| m.path.clone()));
    paths.sort();
    paths.dedup();
    let mut changed = vec![];
    let mut skipped = vec![];
    for path in paths {
        let (before, mut doc) = open(s, &path)?;
        if let Some(v) = versions.and_then(|v| v.get(&path)).and_then(Value::as_str)
            && v != version(&before)
        {
            skipped.push(json!({"path": path, "error": "Changed since it was read"}));
            continue;
        }
        for n in notes.iter().filter(|n| n.path == path) {
            doc.set_branch(Some(&n.branch));
        }
        // Take every moved statement out first, then file them, so indexes stay valid.
        let mut moves: Vec<(Group, usize, Option<String>, Option<String>)> = vec![];
        for m in statements.iter().filter(|m| m.path == path) {
            let g = group(&doc, m.section.as_deref())?;
            moves.push((
                g,
                statement(&doc, g, m.index)?,
                m.sub.clone(),
                m.to_section.clone(),
            ));
        }
        moves.sort_by_key(|m| std::cmp::Reverse((m.0, m.1)));
        let mut lines = vec![];
        for (g, i, sub, to) in moves {
            lines.push((g, doc.lines_mut(g).remove(i), sub, to));
        }
        // Sections are created after every line is taken out, so group indexes stay valid.
        for (g, line, sub, to) in lines.into_iter().rev() {
            let target = match to.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                Some(name) => Some(doc.topic(&section_name(name)?)),
                None => g,
            };
            doc.append_in(target, target.and(sub.as_deref()), line);
        }
        let text = doc.render()?;
        if before.text.as_deref() != Some(text.as_str()) {
            stage(
                s,
                &path,
                &before,
                &text,
                "apple-fm",
                "Organize memory branches",
            )?;
            changed.push(path);
        }
    }
    Ok(json!({"changed": changed, "skipped": skipped}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operations_keep_the_note_readable() {
        let mut doc = Doc::read(
            "# Core profile\n\n- Loose fact _(chatgpt)_\n\n## Identity\n\n- Lives in Porto. _(gemini · 2026)_\n\n## History\n\n- Until 2025: Lived in Lisbon.\n",
        )
        .unwrap();
        for op in [
            json!({"op": "add", "section": "family", "text": "Has a brother."}),
            json!({"op": "move", "section": null, "index": 0, "to_section": "Identity"}),
            json!({"op": "edit", "section": "Identity", "index": 0, "text": "Lives in Porto, Portugal."}),
            json!({"op": "rename_section", "section": "Family & relationships", "heading": "Family"}),
            json!({"op": "move_section", "section": "Family", "offset": -1}),
        ] {
            apply_op(&mut doc, serde_json::from_value(op).unwrap()).unwrap();
        }
        let text = doc.render().unwrap();
        assert!(
            text.contains("## Family\n\n- Has a brother. _(user · "),
            "{text}"
        );
        assert!(
            text.contains(
                "- Lives in Porto, Portugal. _(gemini · 2026)_\n- Loose fact _(chatgpt)_"
            ),
            "{text}"
        );
        assert!(
            text.find("## Family").unwrap() < text.find("## Identity").unwrap(),
            "{text}"
        );
        assert!(
            text.trim_end().ends_with("- Until 2025: Lived in Lisbon."),
            "{text}"
        );
        apply_op(
            &mut doc,
            serde_json::from_value(json!({"op": "remove_section", "section": "Family"})).unwrap(),
        )
        .unwrap();
        assert!(
            doc.render()
                .unwrap()
                .contains("# Core profile\n\n- Has a brother.")
        );
        assert!(
            apply_op(
                &mut doc,
                serde_json::from_value(json!({"op": "add_section", "heading": "History"})).unwrap()
            )
            .is_err()
        );
    }
}
