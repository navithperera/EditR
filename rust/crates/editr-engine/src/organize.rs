//! File imported facts into the memory structure with one change per note.
//!
//! Apple Intelligence (or a connected AI) decides what each fact means. This module decides
//! where it lives and writes it deterministically: it routes facts to notes, keeps provenance,
//! moves replaced facts under `## History`, links related notes, and stages one proposal per note.
use crate::dates::stamp;
use crate::note::{Doc, PREFERENCE_SECTIONS, PROFILE_SECTIONS, effective, heading, pending};
use anyhow::{Result, ensure};
use editr_core::provenance::{self, Record};
use editr_core::storage::{Store, today};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Deserialize, Clone, Default, Debug)]
pub struct Fact {
    /// profile, preference, project, person, knowledge or journal.
    #[serde(alias = "category", default)]
    pub kind: Option<String>,
    /// The note's subject: a project, person or topic name.
    #[serde(alias = "topic", default)]
    pub subject: Option<String>,
    pub claim: String,
    pub source_item: Option<String>,
    pub source_section: Option<String>,
    /// Older name for `effective`, kept for existing clients.
    #[serde(default)]
    pub date: Option<String>,
    /// When the source learned the fact, such as the date of the conversation.
    #[serde(default)]
    pub learned: Option<String>,
    /// When the fact happened or took effect.
    #[serde(default)]
    pub effective: Option<String>,
    #[serde(default)]
    pub related: Option<Vec<String>>,
    /// new, duplicate, update or conflict. Empty means decide deterministically.
    #[serde(default)]
    pub decision: Option<String>,
    /// The existing statement an update replaces or a conflict contradicts.
    #[serde(default)]
    pub replaces: Option<String>,
    /// The topic section inside the note, such as identity, family or writing.
    #[serde(default)]
    pub section: Option<String>,
    /// A sub-branch inside that section, such as BSc, MSc, Family or Friends.
    #[serde(default)]
    pub subsection: Option<String>,
    /// For project, person and knowledge notes: where the note sits in the memory map,
    /// such as "Academics / MSc" or "Relationships / Family".
    #[serde(default)]
    pub branch: Option<String>,
    /// A short passage from the source that supports the claim. Defaults to `source_item`.
    #[serde(default)]
    pub excerpt: Option<String>,
    /// The conversation ID or title the fact came from.
    #[serde(default)]
    pub conversation: Option<String>,
    /// For project facts: which project field the claim fills, one of role, work, outcome,
    /// people, started or ended.
    #[serde(default)]
    pub field: Option<String>,
    /// personal or private, for facts only some connected AIs may see.
    #[serde(default)]
    pub sensitivity: Option<String>,
}

impl Fact {
    /// When the fact happened or took effect, if known.
    pub fn effective(&self) -> Option<String> {
        stamp(self.effective.as_deref()).or_else(|| stamp(self.date.as_deref()))
    }
    pub fn learned(&self) -> Option<String> {
        stamp(self.learned.as_deref())
    }
    /// The best date for the fact: when it happened, else when it was learned.
    pub fn when(&self) -> Option<String> {
        self.effective().or_else(|| self.learned())
    }
}

/// Project fields: (key, label). Role, work, outcome and people are labelled bullets under
/// `## Overview`; started and ended are frontmatter dates.
pub const PROJECT_FIELDS: [(&str, &str); 6] = [
    ("role", "Role"),
    ("work", "Work"),
    ("outcome", "Outcome"),
    ("people", "People"),
    ("started", "Started"),
    ("ended", "Ended"),
];
fn project_field(name: &str) -> Option<(&'static str, &'static str)> {
    let key = match name.trim().to_lowercase().as_str() {
        "role" | "position" => "role",
        "work" | "built" | "done" | "what" | "description" | "summary" => "work",
        "outcome" | "result" | "results" | "impact" => "outcome",
        "people" | "team" | "teammates" | "collaborators" | "members" => "people",
        "started" | "start" | "start_date" | "began" => "started",
        "ended" | "end" | "end_date" | "finished" | "completed" => "ended",
        _ => return None,
    };
    PROJECT_FIELDS.iter().find(|(k, _)| *k == key).copied()
}
/// The `## Overview` section of a project note, created first.
fn overview(doc: &mut Doc) -> usize {
    if let Some(i) = doc.find("Overview") {
        return i;
    }
    doc.sections.insert(0, ("Overview".into(), vec![]));
    0
}

const GENERIC: [&str; 22] = [
    "",
    "profile",
    "preferences",
    "preference",
    "project",
    "projects",
    "knowledge",
    "person",
    "people",
    "journal",
    "general",
    "misc",
    "miscellaneous",
    "notes",
    "note",
    "memory",
    "memories",
    "user",
    "owner",
    "me",
    "topic",
    "fact",
];

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}
fn norm(s: &str) -> String {
    words(s).join(" ")
}
pub fn slug(s: &str) -> String {
    let mut out = words(s).join("-");
    out.truncate(60);
    out.trim_end_matches('-').to_owned()
}
fn kind(f: &Fact) -> &'static str {
    match f
        .kind
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_lowercase()
        .as_str()
    {
        "profile" => "profile",
        "preference" | "preferences" | "instruction" | "instructions" => "preference",
        "project" | "projects" => "project",
        "person" | "people" | "relationship" => "person",
        "journal" | "event" | "events" => "journal",
        _ => "knowledge",
    }
}
/// Normalize tentative classifications from the on-device extractor before planning or applying.
pub fn classify_extracted(f: &mut Fact) {
    // A model can paraphrase a prohibition as a description ("Does not use …").
    // Keep a short, explicit rule from an instructions section in its original wording.
    if let Some(item) = f.source_item.as_deref()
        && f.source_section.as_deref().is_some_and(|heading| {
            words(heading)
                .iter()
                .any(|w| matches!(w.as_str(), "preferences" | "instructions" | "rules"))
        })
        && item.to_ascii_lowercase().starts_with("no ")
        && item.split_whitespace().count() <= 8
    {
        f.kind = Some("preference".into());
        f.claim = item.to_owned();
    }
    if f.source_section
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case("identity"))
        && (kind(f) == "knowledge"
            || (kind(f) == "journal" && !f.when().is_some_and(|date| date.len() == 10)))
    {
        f.kind = Some("profile".into());
        f.subject = Some("Profile".into());
    }
    let section = f.section.as_deref().unwrap_or("other");
    let subject = f.subject.as_deref().unwrap_or("").to_ascii_lowercase();
    if kind(f) != "preference"
        && !matches!(
            subject.as_str(),
            "instructions" | "instruction" | "preferences" | "rules"
        )
    {
        return;
    }
    let claim = words(&f.claim);
    let preference = claim.iter().any(|w| {
        matches!(
            w.as_str(),
            "always"
                | "never"
                | "prefer"
                | "prefers"
                | "preferred"
                | "preference"
                | "like"
                | "likes"
                | "love"
                | "loves"
                | "want"
                | "wants"
                | "avoid"
                | "avoids"
                | "dislike"
                | "dislikes"
                | "favor"
                | "favors"
                | "favour"
                | "favours"
                | "should"
                | "please"
                | "don"
                | "rather"
                | "instead"
                | "style"
                | "tone"
        )
    }) || claim.first().is_some_and(|w| {
        matches!(
            w.as_str(),
            "no" | "use"
                | "answer"
                | "respond"
                | "reply"
                | "write"
                | "keep"
                | "give"
                | "explain"
                | "show"
                | "be"
                | "sound"
                | "think"
                | "include"
                | "format"
                | "call"
                | "address"
                | "ask"
                | "do"
        )
    });
    let section = if preference {
        f.kind = Some("preference".into());
        match section {
            "devices" => "tools",
            "interests" => "focus",
            s if PREFERENCE_SECTIONS.contains(&s) => s,
            _ => "assistant",
        }
    } else {
        f.kind = Some("profile".into());
        f.subject = Some("Profile".into());
        match section {
            "communication" => "identity",
            "tools" => "devices",
            "writing" => "skills",
            "focus" => "interests",
            "formatting" | "assistant" => "other",
            s => s,
        }
    };
    f.section = Some(section.to_owned());
}
fn stem(path: &str) -> &str {
    Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
}

/// Existing notes as (path, title).
fn titles(s: &Store) -> Result<Vec<(String, String)>> {
    let db = s.db()?;
    let mut q = db.prepare("SELECT path, title FROM notes ORDER BY path")?;
    Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

const OWNER: [&str; 9] = [
    "owner",
    "the owner",
    "user",
    "the user",
    "me",
    "myself",
    "i",
    "self",
    "profile",
];
/// Subjects that describe the owner rather than a project or topic of their own.
const ABOUT_OWNER: [&str; 22] = [
    "instructions",
    "instruction",
    "rules",
    "preferences",
    "about",
    "about me",
    "background",
    "biography",
    "career",
    "education",
    "experience",
    "hobbies",
    "identity",
    "interests",
    "life",
    "personal",
    "personality",
    "skills",
    "values",
    "work",
    "travel",
    "general",
];

/// Where a fact belongs: (path, title, kind).
fn route(f: &Fact, known: &[(String, String)]) -> (String, String, &'static str) {
    let mut k = kind(f);
    let subject = f.subject.as_deref().unwrap_or("").trim().to_lowercase();
    // A date is never a note or category: a dated event is filed by what it is about, and its
    // statement's tag keeps the date. About nothing in particular, it belongs to the owner.
    let subject = if crate::note::is_date_like(&subject) {
        String::new()
    } else {
        subject
    };
    if k == "journal" {
        if subject.is_empty()
            && let Some(topic) = f.related.as_ref().and_then(|r| r.first())
        {
            let mut g = f.clone();
            g.subject = Some(topic.clone());
            return route(&g, known);
        }
        // An event about something that already has a note joins that note.
        let key = slug(&subject);
        if !key.is_empty()
            && let Some((p, t)) = known
                .iter()
                .find(|(p, t)| t.eq_ignore_ascii_case(&subject) || stem(p) == key)
        {
            let k = if p.starts_with("projects/") {
                "project"
            } else if p.starts_with("knowledge/people/") {
                "person"
            } else {
                "knowledge"
            };
            if !p.starts_with("journal/") && !p.starts_with("profile/") {
                return (p.clone(), t.clone(), k);
            }
        }
        k = if OWNER.contains(&subject.as_str()) || subject.is_empty() {
            "profile"
        } else {
            "knowledge"
        };
    }
    if matches!(k, "person" | "knowledge" | "project")
        && (OWNER.contains(&subject.as_str()) || ABOUT_OWNER.contains(&subject.as_str()))
    {
        // Facts about the owner belong in the profile, not in a note named "Owner" or "Career".
        k = "profile";
    }
    if matches!(
        subject.as_str(),
        "instructions" | "instruction" | "preferences" | "rules"
    ) && norm(&f.claim).starts_with("no ")
    {
        k = "preference";
    }
    match k {
        "profile" => ("profile/core.md".into(), "Core profile".into(), k),
        "preference" => ("profile/preferences.md".into(), "Preferences".into(), k),
        _ => {
            let mut subject = f.subject.as_deref().unwrap_or("").trim().to_owned();
            if GENERIC.contains(&subject.to_lowercase().as_str()) || slug(&subject).is_empty() {
                // Never file under a category word. Name the note after the fact instead.
                subject = f
                    .claim
                    .split_whitespace()
                    .take(4)
                    .collect::<Vec<_>>()
                    .join(" ");
                subject = subject.trim_end_matches(['.', ',', ';', ':']).to_owned();
            }
            let (folder, scope) = match k {
                "project" => ("projects", "projects/"),
                "person" => ("knowledge/people", "knowledge/"),
                _ => ("knowledge", "knowledge/"),
            };
            let key = slug(&subject);
            if let Some((p, t)) = known.iter().find(|(p, t)| {
                p.starts_with(scope) && (t.eq_ignore_ascii_case(&subject) || stem(p) == key)
            }) {
                return (p.clone(), t.clone(), k);
            }
            // "Tide-gauge project" and "Tide-gauge data viewer" name one project: the shorter
            // name's distinctive words, at least two, all appear in the longer one. A unique
            // match only, and never a single word, so "EditR website" stays apart from EditR.
            let core = |t: &str| -> std::collections::BTreeSet<String> {
                words(t)
                    .into_iter()
                    .filter(|w| {
                        !GENERIC.contains(&w.as_str())
                            && !matches!(w.as_str(), "tool" | "tools" | "app" | "the" | "a" | "an")
                    })
                    .collect()
            };
            let mine = core(&subject);
            let similar: Vec<_> = known
                .iter()
                .filter(|(p, t)| {
                    let theirs = core(t);
                    let (small, large) = if mine.len() <= theirs.len() {
                        (&mine, &theirs)
                    } else {
                        (&theirs, &mine)
                    };
                    p.starts_with(folder) && small.len() >= 2 && small.is_subset(large)
                })
                .collect();
            if let [(p, t)] = similar.as_slice() {
                return (p.clone(), t.clone(), k);
            }
            (
                format!(
                    "{folder}/{}.md",
                    if key.is_empty() { "memory".into() } else { key }
                ),
                subject,
                k,
            )
        }
    }
}

fn same(a: &str, b: &str) -> bool {
    let (a, b) = (norm(a), norm(b));
    let status = |text: &str| {
        words(text)
            .into_iter()
            .filter(|w| {
                matches!(
                    w.as_str(),
                    "not" | "no" | "never" | "former" | "left" | "joined" | "without" | "stopped"
                )
            })
            .collect::<std::collections::BTreeSet<_>>()
    };
    !a.is_empty() && (a == b || (a.len() >= 12 && b.contains(&a) && status(&a) == status(&b)))
}

/// The topic section a new statement goes under. Profile and preference notes are always
/// sectioned; other notes use a section only when the fact names one.
fn section_for(f: &Fact, kind: &str) -> Option<String> {
    let wanted = f
        .section
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !crate::note::is_date_like(s));
    // A profile fact without a section goes where its words say, not under Other.
    let inferred = (kind == "profile" || kind == "preference") && wanted.is_none();
    if inferred {
        return Some(heading(crate::sections::classify(
            &f.claim,
            kind == "preference",
        )));
    }
    let allowed: &[&str] = match kind {
        "profile" => &PROFILE_SECTIONS,
        "preference" => &PREFERENCE_SECTIONS,
        _ => return wanted.map(heading),
    };
    let key = wanted.map(str::to_lowercase).unwrap_or_default();
    let known = crate::note::SECTIONS
        .iter()
        .find(|(k, h)| *k == key || h.to_lowercase() == key);
    Some(match known {
        Some((k, h)) if allowed.contains(k) => (*h).to_owned(),
        // A known section of the other note type, or none: file under Other.
        Some(_) | None if wanted.is_none() || known.is_some() => heading("other"),
        // A connected AI may name its own section.
        _ => heading(wanted.unwrap()),
    })
}

/// Split a statement that joins unrelated facts. A piece about another project or topic is
/// filed under that subject. Updates and conflicts name one statement, so they stay whole.
pub fn single_facts(f: Fact) -> Vec<Fact> {
    if f.replaces.as_deref().is_some_and(|r| !r.trim().is_empty())
        || matches!(f.decision.as_deref(), Some("update" | "conflict"))
    {
        return vec![f];
    }
    let subject = f.subject.clone().unwrap_or_default();
    let pieces = crate::split::split(&f.claim, &subject);
    if pieces.len() < 2 {
        return vec![f];
    }
    let movable = matches!(kind(&f), "project" | "knowledge");
    pieces
        .into_iter()
        .map(|piece| {
            let mut g = f.clone();
            // Each piece keeps only the related names it mentions itself, and no project field:
            // one label rarely fits every piece of a combined statement.
            let own = format!(" {} ", norm(&piece.claim));
            if let Some(related) = &mut g.related {
                related.retain(|name| own.contains(&format!(" {} ", norm(name))));
            }
            g.field = None;
            g.claim = piece.claim;
            if movable && let Some(about) = piece.about {
                g.subject = Some(about);
                g.branch = None;
                g.related = None;
            }
            g
        })
        .collect()
}

/// File what an agent learned in a session, through the same path as other facts: each item
/// goes into the note for the topic it is about (or the owner's profile, under the category its
/// words suggest), dated by the session in its statement's tag. A date is never a note.
pub fn save_session(
    s: &Store,
    source: &str,
    summary: &[String],
    topics: &[String],
    date: Option<&str>,
    conversation: Option<&str>,
) -> Result<Value> {
    let day = match date {
        Some(d) => stamp(Some(d))
            .filter(|d| d.len() == 10)
            .ok_or_else(|| anyhow::anyhow!("Give the session date as YYYY-MM-DD"))?,
        None => today(),
    };
    let lines: Vec<String> = summary
        .iter()
        .flat_map(|s| s.lines())
        .map(|l| {
            l.trim()
                .trim_start_matches(['-', '*', '•'])
                .trim()
                .to_owned()
        })
        .filter(|l| !l.is_empty())
        .collect();
    ensure!(
        !lines.is_empty(),
        "Write at least one thing the session established"
    );
    let kinds = crate::secrets::find(&lines.join("\n"));
    ensure!(
        kinds.is_empty(),
        "The summary holds what looks like {}. EditR doesn't keep secrets where connected AIs can read them; leave it out.",
        kinds.join(" and ")
    );
    let facts = lines
        .into_iter()
        .map(|claim| {
            // The topic this item names, else the session's only topic, else the owner.
            let own = format!(" {} ", norm(&claim));
            let about = topics
                .iter()
                .find(|t| !norm(t).is_empty() && own.contains(&format!(" {} ", norm(t))))
                .or(if topics.len() == 1 {
                    topics.first()
                } else {
                    None
                })
                .cloned();
            Fact {
                kind: Some("journal".into()),
                claim,
                effective: Some(day.clone()),
                learned: Some(day.clone()),
                related: Some(about.into_iter().chain(topics.iter().cloned()).collect()),
                conversation: conversation.map(str::to_owned),
                ..Default::default()
            }
        })
        .collect();
    apply(s, source, facts)
}

/// Give facts without their own conversation the import's conversation ID or title.
pub fn conversation(facts: &mut [Fact], conversation: Option<&str>) {
    let Some(c) = conversation.map(str::trim).filter(|c| !c.is_empty()) else {
        return;
    };
    for f in facts.iter_mut().filter(|f| f.conversation.is_none()) {
        f.conversation = Some(c.to_owned());
    }
}

/// Route facts and show what each target note already says, for the comparison step.
pub fn plan(s: &Store, facts: &[Fact]) -> Result<Value> {
    let known = titles(s)?;
    let waiting = pending(s)?;
    let mut routes = vec![];
    let mut targets = serde_json::Map::new();
    for f in facts {
        let (path, title, _) = route(f, &known);
        if !targets.contains_key(&path) {
            let doc = effective(s, &path, &waiting)
                .ok()
                .and_then(|e| e.text)
                .and_then(|t| Doc::read(&t).ok());
            let lines: Vec<String> = doc
                .as_ref()
                .map(|d| d.statements().into_iter().map(|(_, _, l)| l).collect())
                .unwrap_or_default();
            let past = doc.as_ref().map(Doc::past).unwrap_or_default();
            targets.insert(
                path.clone(),
                json!({"title": title, "lines": lines, "past": past}),
            );
        }
        routes.push(path);
    }
    Ok(json!({"routes": routes, "targets": targets}))
}

/// Write facts into their notes. Each note changes once; Approval Queue stages one proposal.
pub fn apply(s: &Store, source: &str, facts: Vec<Fact>) -> Result<Value> {
    apply_with(s, source, facts, false)
}
/// Like [`apply`], but always staged for the owner's review, whatever the write mode.
pub fn apply_for_review(s: &Store, source: &str, facts: Vec<Fact>) -> Result<Value> {
    apply_with(s, source, facts, true)
}
fn apply_with(s: &Store, source: &str, mut facts: Vec<Fact>, review: bool) -> Result<Value> {
    let source = slug(source);
    ensure!(!source.is_empty(), "Name the AI the memories came from");
    // A password, key or card number is never filed, from an import or an AI.
    let before = facts.len();
    facts.retain(|f| !has_secret(f));
    let held = before - facts.len();
    let mut result = apply_checked(s, &source, facts, review)?;
    if held > 0 {
        result["held_secrets"] = json!(held);
    }
    Ok(result)
}
/// Whether a fact's claim, or the passage it came from, holds a secret.
pub fn has_secret(f: &Fact) -> bool {
    !crate::secrets::find(&f.claim).is_empty()
        || f.source_item
            .as_deref()
            .is_some_and(|t| !crate::secrets::find(t).is_empty())
        || f.excerpt
            .as_deref()
            .is_some_and(|t| !crate::secrets::find(t).is_empty())
}
fn apply_checked(s: &Store, source: &str, facts: Vec<Fact>, review: bool) -> Result<Value> {
    let source = source.to_owned();
    let known = titles(s)?;
    let waiting = pending(s)?;
    let approval = review || s.config.write_mode == "approval";
    let mut groups: BTreeMap<String, (String, &'static str, Vec<Fact>)> = BTreeMap::new();
    let mut order = vec![];
    // Notes this import creates count as known, so later facts about them join them.
    let mut routed = known.clone();
    for f in facts.into_iter().flat_map(single_facts) {
        if f.claim.trim().is_empty() {
            continue;
        }
        let (path, title, k) = route(&f, &routed);
        if !routed.iter().any(|(p, _)| *p == path) {
            routed.push((path.clone(), title.clone()));
        }
        if !groups.contains_key(&path) {
            order.push(path.clone());
        }
        groups.entry(path).or_insert((title, k, vec![])).2.push(f);
    }
    // Related names resolve to existing notes or to notes created by this import.
    let mut names: Vec<(String, String)> = known.clone();
    for (path, (title, _, _)) in &groups {
        names.push((path.clone(), title.clone()));
    }
    let resolve = |name: &str| -> Option<(String, String)> {
        let key = slug(name);
        names
            .iter()
            .find(|(p, t)| {
                p == name
                    || t.eq_ignore_ascii_case(name.trim())
                    || (!key.is_empty() && stem(p) == key)
            })
            .cloned()
    };
    // Every current statement in the vault, to catch the same fact filed elsewhere.
    let mut vault: Vec<(String, String)> = vec![];
    for (path, _) in &known {
        if let Some(doc) = crate::note::effective_with(s, path, &waiting, approval)
            .ok()
            .and_then(|e| e.text)
            .and_then(|t| Doc::read(&t).ok())
        {
            vault.extend(
                doc.statements()
                    .into_iter()
                    .map(|(_, _, l)| (path.clone(), l)),
            );
        }
    }
    let mut near_duplicates = vec![];
    let mut counts = BTreeMap::from([
        ("new", 0),
        ("updated", 0),
        ("duplicate", 0),
        ("conflict", 0),
    ]);
    let mut notes = vec![];
    let mut skipped = vec![];
    let mut conflicts = vec![];
    let total: usize = groups.values().map(|g| g.2.len()).sum();
    for path in order {
        let (title, k, facts) = &groups[&path];
        let result = (|| -> Result<Option<Value>> {
            let before = crate::note::effective_with(s, &path, &waiting, approval)?;
            let mut doc = match &before.text {
                Some(t) => Doc::read(t)?,
                None => Doc::fresh(&path, title, k)?,
            };
            let mut links = vec![];
            let mut local = BTreeMap::from([
                ("new", 0),
                ("updated", 0),
                ("duplicate", 0),
                ("conflict", 0),
            ]);
            let mut records = vec![];
            for f in facts {
                let when = f.effective();
                let learned = f.learned();
                let tag = editr_core::statement::Tag {
                    source: Some(source.clone()),
                    learned: learned.clone(),
                    effective: when.clone(),
                    sensitivity: f
                        .sensitivity
                        .as_deref()
                        .map(|l| l.trim().to_lowercase())
                        .filter(|l| editr_core::statement::level(Some(l)) > 0),
                    ..Default::default()
                };
                let field = (*k == "project")
                    .then(|| f.field.as_deref().and_then(project_field))
                    .flatten();
                let record = |statement: &str| Record {
                    key: provenance::key(statement),
                    statement: crate::note::bare(statement),
                    source: source.clone(),
                    conversation: f
                        .conversation
                        .as_deref()
                        .map(str::trim)
                        .filter(|c| !c.is_empty())
                        .map(str::to_owned),
                    excerpt: f
                        .excerpt
                        .as_deref()
                        .or(f.source_item.as_deref())
                        .and_then(provenance::excerpt),
                    captured: today(),
                    learned: learned.clone(),
                    effective: when.clone(),
                    via: None,
                };
                // Project start and end dates are frontmatter, which status inference reads.
                // The statement itself is kept too. Completion language marks an end date,
                // whichever field the extractor chose.
                let field = match field {
                    Some(("started", _)) if crate::status::finished(&f.claim) => {
                        project_field("ended")
                    }
                    other => other,
                };
                if let Some((key @ ("started" | "ended"), _)) = field {
                    let found = crate::dates::mentioned(&f.claim);
                    let date = when.clone().or_else(|| {
                        if key == "started" {
                            found.first().cloned()
                        } else {
                            found.last().cloned()
                        }
                    });
                    if let Some(date) = date {
                        doc.meta.insert(key.into(), date.into());
                    }
                }
                let field = field.filter(|(key, _)| !matches!(*key, "started" | "ended"));
                let labelled;
                let claim = match field {
                    Some((_, label))
                        if !f
                            .claim
                            .trim()
                            .to_lowercase()
                            .starts_with(&format!("{}:", label.to_lowercase())) =>
                    {
                        labelled = format!("{label}: {}", f.claim.trim());
                        labelled.as_str()
                    }
                    _ => f.claim.trim(),
                };
                let line = tag.line(claim);
                let statements = doc.statements();
                // Already current, or already recorded as past: nothing to add. A repeat from
                // another source still counts as evidence for the statement it repeats.
                let repeated = statements
                    .iter()
                    .map(|(_, _, l)| l)
                    .chain(doc.past().iter())
                    .find(|l| same(claim, l) || crate::near::near(l, claim))
                    .cloned();
                let decision = if let Some(existing) = &repeated {
                    records.push(record(existing));
                    "duplicate"
                } else {
                    f.decision.as_deref().unwrap_or("new")
                };
                let target = f
                    .replaces
                    .as_deref()
                    .filter(|r| !r.trim().is_empty())
                    .and_then(|r| statements.iter().find(|(_, _, l)| same(r, l) || same(l, r)));
                match (decision, target) {
                    ("duplicate", _) => *local.get_mut("duplicate").unwrap() += 1,
                    ("conflict", _) => {
                        conflicts.push((path.clone(), claim.to_owned()));
                        *local.get_mut("conflict").unwrap() += 1;
                        continue;
                    }
                    ("update", Some((group, i, _))) => {
                        // The new statement takes the old one's place, in the same section.
                        let old = std::mem::replace(&mut doc.lines_mut(*group)[*i], line.clone());
                        doc.retire(&old, &f.when().unwrap_or_else(today));
                        *local.get_mut("updated").unwrap() += 1;
                    }
                    _ => {
                        let group = if field.is_some() {
                            Some(overview(&mut doc))
                        } else {
                            section_for(f, k).map(|h| doc.topic(&h))
                        };
                        let sub = group.and(f.subsection.as_deref());
                        doc.append_in(group, sub, line.clone());
                        *local.get_mut("new").unwrap() += 1;
                    }
                }
                if decision != "duplicate" {
                    records.push(record(&line));
                    // The same fact in another note: link the notes so each finds the other.
                    for (other, existing) in vault
                        .iter()
                        .filter(|(p, l)| *p != path && crate::near::near(l, claim))
                    {
                        near_duplicates.push(json!({
                            "path": path, "statement": claim,
                            "existing_path": other, "existing": existing,
                        }));
                        if !path.starts_with("profile/") && !other.starts_with("profile/") {
                            links.push(other.clone());
                        }
                    }
                    vault.push((path.clone(), claim.to_owned()));
                }
                // A note keeps the first branch it is given; the owner can move it in the Atlas.
                if matches!(*k, "project" | "person" | "knowledge") && doc.branch().is_none() {
                    let branch = f.branch.as_deref().or_else(|| {
                        // An explicit relationship identifies a more precise branch than a
                        // person's incidental work or project mentioned in the same sentence.
                        if *k != "person" {
                            return None;
                        }
                        let original = f.source_item.as_deref().filter(|item| {
                            f.subject.as_ref().is_some_and(|subject| {
                                norm(item).starts_with(&format!("{} ", norm(subject)))
                            })
                        });
                        let tokens = words(original.unwrap_or(claim));
                        if tokens.iter().any(|w| w == "mentor" || w == "mentee") {
                            Some("Relationships / Mentors")
                        } else {
                            None
                        }
                    });
                    if let Some(branch) = branch {
                        doc.set_branch(Some(branch));
                    }
                }
                links.extend(f.related.iter().flatten().cloned());
                if *k == "person" && f.source_item.is_some() {
                    // Extraction can omit related names even when a person's claim explicitly
                    // names a project. Resolve whole titles only when they identify one note.
                    let sentence = format!(" {} ", norm(claim));
                    for (target, title) in &names {
                        if target.starts_with("projects/")
                            && sentence.contains(&format!(" {} ", norm(title)))
                            && !names
                                .iter()
                                .any(|(p, t)| p != target && t.eq_ignore_ascii_case(title))
                        {
                            links.push(title.clone());
                        }
                    }
                }
                if *k == "journal"
                    && let Some(subject) = &f.subject
                {
                    links.push(subject.clone());
                }
            }
            // A project whose note now says it finished is completed. A status the owner
            // chose, such as archived, stays.
            let mut status = None;
            if *k == "project" && crate::status::recorded(&doc.meta) == "active" {
                let bullets = editr_core::statement::bullets(&doc.render()?);
                if let Some(e) = crate::status::infer(&doc.meta, &bullets, &today())
                    && e.status == "completed"
                {
                    doc.meta.insert("status".into(), "completed".into());
                    status = Some(e.status);
                }
            }
            let existing = doc.text();
            for name in links {
                let Some((target, label)) = resolve(&name) else {
                    continue;
                };
                let key = target.trim_end_matches(".md");
                if target == path
                    || existing.contains(&format!("[[{key}"))
                    || existing.contains(&format!("[[{}", stem(&target)))
                {
                    continue;
                }
                let related = doc.special("Related");
                let link = format!("- [[{key}|{label}]]");
                if !related.contains(&link) {
                    related.push(link);
                }
            }
            for (key, n) in local {
                *counts.get_mut(key).unwrap() += n;
            }
            let text = doc.render()?;
            s.record(&provenance::note_key(&path, Some(&text)), &records)?;
            if before.text.as_deref() == Some(text.as_str()) {
                return Ok(None);
            }
            let reason = format!(
                "Organize {} {} from {source}",
                facts.len(),
                if facts.len() == 1 {
                    "memory"
                } else {
                    "memories"
                }
            );
            let outcome =
                crate::note::stage_as(s, &path, &before, &text, &source, &reason, review)?;
            let current = &before.current;
            Ok(Some(json!({
                "path": path, "title": title,
                "action": if current.is_some() { "update" } else { "create" },
                "staged": approval, "proposal_id": outcome.get("proposal_id"),
                "status": status,
            })))
        })();
        match result {
            Ok(Some(change)) => notes.push(change),
            Ok(None) => {}
            Err(e) => skipped.push(json!({"path": path, "error": format!("{e:#}")})),
        }
    }
    let mut conflict_ids = vec![];
    for (path, claim) in conflicts {
        conflict_ids.push(s.add_conflict(&path, &claim, &source)?);
    }
    s.sync(&format!("memory({source}): organize memories"))?;
    Ok(json!({
        "facts": total, "new": counts["new"], "updated": counts["updated"],
        "duplicate": counts["duplicate"], "conflict": counts["conflict"],
        "notes": notes, "skipped": skipped, "conflicts": conflict_ids,
        "near_duplicates": near_duplicates,
    }))
}

/// Raw dumps waiting in the inbox, oldest first.
pub fn dumps(s: &Store) -> Result<Value> {
    let root = s.root()?.to_owned();
    let db = s.db()?;
    let mut q = db.prepare(
        "SELECT path, size_bytes FROM file_state WHERE path GLOB '_inbox/dumps/*.md' ORDER BY path",
    )?;
    let rows = q
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!(
        rows.into_iter()
            .filter(|(p, _)| p.matches('/').count() == 2 && root.join(p).is_file())
            .map(|(p, b)| json!({"path": p, "bytes": b}))
            .collect::<Vec<_>>()
    ))
}
fn dump_path(path: &str) -> Result<()> {
    ensure!(
        path.starts_with("_inbox/dumps/")
            && path.matches('/').count() == 2
            && path.ends_with(".md"),
        "Choose a dump in _inbox/dumps/"
    );
    Ok(())
}
pub fn read_dump(s: &Store, path: &str) -> Result<Value> {
    dump_path(path)?;
    Ok(json!({"raw": s.raw(path)?}))
}
/// Keep an organized dump under `_inbox/dumps/organized/` instead of deleting it.
pub fn archive_dump(s: &Store, path: &str) -> Result<Value> {
    dump_path(path)?;
    let from = s.resolve(path, false)?;
    ensure!(from.is_file(), "Dump missing");
    let to = s.resolve(
        &path.replacen("_inbox/dumps/", "_inbox/dumps/organized/", 1),
        false,
    )?;
    ensure!(
        !to.exists(),
        "An organized dump with this name already exists"
    );
    fs::create_dir_all(to.parent().unwrap())?;
    fs::rename(from, &to)?;
    s.sync("user: archive organized dump")?;
    Ok(json!({"archived": path}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note::bare;
    #[test]
    fn bare_strips_marker_and_provenance() {
        assert_eq!(bare("- Likes tea _(chatgpt · 2026-01)_"), "Likes tea");
        assert_eq!(bare("Plain line"), "Plain line");
        assert!(same("likes tea", "- Likes tea!"));
        assert_eq!(slug("Ada (mentor)"), "ada-mentor");
    }
    #[test]
    fn routes_by_kind_and_avoids_category_names() {
        let fact = |k: &str, s: &str, c: &str| Fact {
            kind: Some(k.into()),
            subject: Some(s.into()),
            claim: c.into(),
            ..Default::default()
        };
        let known = vec![("projects/editr.md".to_owned(), "EditR".to_owned())];
        assert_eq!(
            route(&fact("project", "editr", "x"), &known).0,
            "projects/editr.md"
        );
        assert_eq!(
            route(&fact("person", "Priya", "x"), &known).0,
            "knowledge/people/priya.md"
        );
        assert_eq!(
            route(&fact("preferences", "", "x"), &known).0,
            "profile/preferences.md"
        );
        assert_eq!(
            route(
                &fact("knowledge", "knowledge", "Spaced repetition helps recall."),
                &known
            )
            .0,
            "knowledge/spaced-repetition-helps-recall.md"
        );
        let mut gauge = known.clone();
        gauge.push((
            "projects/tide-gauge-data-viewer.md".to_owned(),
            "Tide-gauge data viewer".to_owned(),
        ));
        assert_eq!(
            route(&fact("project", "Tide-gauge project", "x"), &gauge).0,
            "projects/tide-gauge-data-viewer.md"
        );
        assert_eq!(
            route(&fact("project", "EditR website", "x"), &known).0,
            "projects/editr-website.md"
        );
        let mut j = fact("journal", "EditR", "Shipped");
        j.date = Some("2026-11-18".into());
        // A dated event joins the note it is about; the date stays in its tag, never a note.
        assert_eq!(route(&j, &known).0, "projects/editr.md");
        j.date = Some("2026-11".into());
        assert_eq!(route(&j, &known).0, "projects/editr.md");
        let mut day = fact("journal", "2026-11-18", "Went hiking.");
        day.date = Some("2026-11-18".into());
        assert_eq!(route(&day, &known).0, "profile/core.md");
        let mut about = fact("journal", "", "Fixed the release script.");
        about.related = Some(vec!["EditR".into()]);
        assert_eq!(route(&about, &known).0, "projects/editr.md");
        assert_eq!(
            route(&fact("person", "The owner", "x"), &known).0,
            "profile/core.md"
        );
        let mut undated = fact("journal", "Identity", "x");
        undated.date = Some("2026-11".into());
        assert_eq!(route(&undated, &known).0, "profile/core.md");
        for (kind, subject) in [
            ("knowledge", "Career"),
            ("project", "Identity"),
            ("project", "Instructions"),
        ] {
            assert_eq!(
                route(&fact(kind, subject, "x"), &known).0,
                "profile/core.md"
            );
        }
    }
}
