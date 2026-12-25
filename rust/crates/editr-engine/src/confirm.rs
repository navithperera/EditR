//! The owner confirms a memory through an agent: the statement is marked verified, any
//! details they add become statements beside it, and the owner is recorded as the source.
use crate::access::Access;
use crate::note::{Doc, bare, effective, pending, provenance, stage};
use anyhow::{Context, Result, ensure};
use editr_core::provenance::{Record, excerpt, key, note_key};
use editr_core::statement::{Tag, level};
use editr_core::storage::{Store, today};
use serde_json::{Value, json};

pub struct Confirmation<'a> {
    pub path: &'a str,
    /// The statement as the agent read it.
    pub statement: &'a str,
    /// The owner's corrected wording, if they changed it.
    pub text: Option<&'a str>,
    /// Further facts the owner gave, each filed as its own verified statement.
    pub details: Vec<String>,
    /// The agent relaying the confirmation.
    pub via: &'a str,
}

pub fn confirm(s: &Store, access: &Access, c: Confirmation) -> Result<Value> {
    s.note_path(c.path)?;
    let via = crate::organize::slug(c.via);
    ensure!(!via.is_empty(), "Name the AI relaying the confirmation");
    let before = effective(s, c.path, &pending(s)?)?;
    let text = before.text.as_deref().context("Note missing")?;
    // A client never learns of, or changes, a note above its access level.
    access.filter(c.path, text).context("Note missing")?;
    let mut doc = Doc::read(text)?;
    let wanted = c.statement.trim();
    let found = doc
        .statements()
        .into_iter()
        .find(|(g, i, text)| {
            let line = &doc.lines(*g)[*i];
            let visible = level(
                Tag::parse(provenance(line).as_deref().unwrap_or(""))
                    .sensitivity
                    .as_deref(),
            ) <= access.level;
            visible && (key(text) == key(wanted) || crate::near::near(text, wanted))
        })
        .with_context(|| format!("No statement like that in {}", c.path))?;
    let (group, index, old_text) = found;
    let old_line = doc.lines(group)[index].clone();
    let old = Tag::parse(provenance(&old_line).as_deref().unwrap_or(""));
    let tag = Tag {
        source: Some("user".into()),
        learned: Some(today()),
        effective: old.effective.clone(),
        sensitivity: old.sensitivity.clone(),
        verified: true,
        other: vec![],
    };
    let text = c
        .text
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or(&old_text)
        .to_owned();
    // As for every other way an AI saves something: no passwords, keys or card numbers. A
    // secret the owner had already written stays theirs to keep. Checked before anything is
    // written, evidence included.
    let added: Vec<&str> = (text != old_text)
        .then_some(text.as_str())
        .into_iter()
        .chain(c.details.iter().map(String::as_str))
        .collect();
    let kinds = crate::secrets::find(&added.join("\n"));
    ensure!(
        kinds.is_empty(),
        "{via} tried to save what looks like {}. EditR doesn't keep secrets where connected AIs can read them; leave it out of the memory.",
        kinds.join(" and ")
    );
    let mut lines = vec![tag.line(&text)];
    let known: Vec<String> = doc.statements().into_iter().map(|(_, _, t)| t).collect();
    for d in c.details.iter().map(|d| d.trim()).filter(|d| !d.is_empty()) {
        if !known.iter().any(|k| crate::near::near(k, d)) {
            lines.push(tag.line(d));
        }
    }
    doc.lines_mut(group).splice(index..=index, lines.clone());
    // Keep where the statement came from before the owner confirmed it.
    let mut records = vec![];
    if let Some(source) = old.source.filter(|s| s != "user") {
        records.push(Record {
            key: key(&text),
            statement: old_text.clone(),
            source,
            captured: today(),
            learned: old.learned,
            effective: old.effective.clone(),
            excerpt: Some("Recorded before the owner confirmed it.".into()),
            ..Default::default()
        });
    }
    for line in &lines {
        records.push(Record {
            key: key(line),
            statement: bare(line),
            source: "user".into(),
            captured: today(),
            learned: Some(today()),
            effective: old.effective.clone(),
            excerpt: excerpt(&format!("Confirmed by the owner through {via}.")),
            via: Some(via.clone()),
            ..Default::default()
        });
    }
    // A note whose statements are all from or confirmed by the owner is verified.
    let all_verified = doc.statements().iter().all(|(g, i, _)| {
        let t = Tag::parse(provenance(&doc.lines(*g)[*i]).as_deref().unwrap_or(""));
        t.verified || t.source.as_deref() == Some("user")
    });
    if all_verified {
        doc.meta.insert("confidence".into(), "verified".into());
    }
    if let Some(sources) = doc
        .meta
        .get_mut("sources")
        .and_then(|v| v.as_sequence_mut())
        && !sources.iter().any(|v| v.as_str() == Some("user"))
    {
        sources.push("user".into());
    }
    let new = doc.render()?;
    s.record(&note_key(c.path, Some(&new)), &records)?;
    let reason = format!("Owner confirmed: {}", excerpt(&text).unwrap_or_default());
    let outcome = stage(s, c.path, &before, &new, &via, &reason)?;
    s.sync(&format!("memory({via}): confirm a memory"))?;
    Ok(json!({"path": c.path, "statement": text, "verified": true,
        "added": lines.len() - 1, "confidence": if all_verified { "verified" } else { "inferred" },
        "staged": s.config.write_mode == "approval", "proposal_id": outcome.get("proposal_id")}))
}
