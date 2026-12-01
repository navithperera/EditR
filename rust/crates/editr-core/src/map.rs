//! The memory map: one tree of categories and branches over profile sections and notes.
//!
//! `INDEX.md` renders it for AIs and the Memory Atlas draws it for the owner, so both always
//! show the same structure. Everything comes from the Markdown: profile sections and their
//! `### ` sub-branches, and each other note's `branch:` frontmatter.
use anyhow::Result;
use rusqlite::Connection;
use serde::Serialize;

/// Statements in one section, or one sub-branch of a section, of a profile note.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Statements {
    pub path: String,
    pub section: String,
    pub sub: Option<String>,
    pub count: i64,
}
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct NoteRef {
    pub path: String,
    pub title: String,
    pub kind: String,
    pub summary: String,
    /// True when the note names its branch; false when it sits on its type's default branch.
    pub placed: bool,
}
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub name: String,
    pub statements: Vec<Statements>,
    pub notes: Vec<NoteRef>,
    pub children: Vec<Node>,
}
impl Node {
    fn child(&mut self, name: &str) -> &mut Node {
        let i = match self
            .children
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(name))
        {
            Some(i) => i,
            None => {
                self.children.push(Node {
                    name: name.to_owned(),
                    ..Default::default()
                });
                self.children.len() - 1
            }
        };
        &mut self.children[i]
    }
    fn at(&mut self, path: &[String]) -> &mut Node {
        path.iter().fold(self, |node, name| node.child(name))
    }
    pub fn total(&self) -> i64 {
        self.statements.iter().map(|s| s.count).sum::<i64>()
            + self.notes.len() as i64
            + self.children.iter().map(Node::total).sum::<i64>()
    }
}

const PROFILE: &str = "profile/core.md";
const PREFERENCES: &str = "profile/preferences.md";

/// Where a note without a `branch:` sits.
fn default_branch(path: &str, kind: &str) -> Vec<String> {
    let parts: &[&str] = if path.starts_with("knowledge/people/") {
        &["Relationships", "People"]
    } else if path.starts_with("profile/") {
        &["Identity"]
    } else {
        match kind {
            "project" => &["Projects"],
            "journal" => &["Journal"],
            _ => &["Knowledge"],
        }
    };
    parts.iter().map(|p| (*p).to_owned()).collect()
}
pub fn split_branch(raw: &str) -> Vec<String> {
    raw.split(['/', '>', '›'])
        .map(str::trim)
        .filter(|p| !p.is_empty() && !is_date_like(p))
        .take(3)
        .map(str::to_owned)
        .collect()
}

/// A name that is only a date or a period, such as 2026, 2026-03, 2026-03-14, March 2026,
/// 14 Mar 2026, Q1 2026, Week 12 or Summer 2026. Dates belong in statement tags, never as a
/// category, branch, heading or note of their own.
pub fn is_date_like(name: &str) -> bool {
    const WORDS: &[&str] = &[
        "jan",
        "january",
        "feb",
        "february",
        "mar",
        "march",
        "apr",
        "april",
        "may",
        "jun",
        "june",
        "jul",
        "july",
        "aug",
        "august",
        "sep",
        "sept",
        "september",
        "oct",
        "october",
        "nov",
        "november",
        "dec",
        "december",
        "q1",
        "q2",
        "q3",
        "q4",
        "h1",
        "h2",
        "week",
        "wk",
        "spring",
        "summer",
        "autumn",
        "fall",
        "winter",
        "of",
        "the",
        "st",
        "nd",
        "rd",
        "th",
        "mon",
        "monday",
        "tue",
        "tuesday",
        "wed",
        "wednesday",
        "thu",
        "thursday",
        "fri",
        "friday",
        "sat",
        "saturday",
        "sun",
        "sunday",
        "fy",
        "ay",
    ];
    let lower = name.trim().to_lowercase();
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    let ordinal = |t: &str| {
        let digits = t.trim_end_matches(|c: char| c.is_alphabetic());
        !digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit())
            && ["", "st", "nd", "rd", "th"].contains(&&t[digits.len()..])
    };
    !tokens.is_empty()
        && tokens.iter().any(|t| t.chars().any(|c| c.is_ascii_digit()))
        && tokens.iter().all(|t| {
            (t.len() <= 4 && t.chars().all(|c| c.is_ascii_digit()))
                || ordinal(t)
                || WORDS.contains(t)
                || (t.len() <= 4
                    && t.starts_with(['q', 'h', 'w'])
                    && t[1..].chars().all(|c| c.is_ascii_digit()))
                || (t.starts_with("fy") && t[2..].chars().all(|c| c.is_ascii_digit()))
        })
}

/// Build the map. Profile sections come first in note order, then other branches as found.
pub fn build(db: &Connection) -> Result<Vec<Node>> {
    let mut root = Node::default();
    // Profile and preference sections, with the statements directly under each heading and
    // under each `### ` sub-branch.
    let mut q = db.prepare(
        "SELECT path, heading, statements FROM note_sections
         WHERE path IN (?1, ?2) AND heading != '' ORDER BY path = ?2, ord",
    )?;
    let sections = q
        .query_map([PROFILE, PREFERENCES], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut sub_query = db.prepare(
        "SELECT heading, statements FROM note_subsections WHERE path = ? AND section = ? ORDER BY ord",
    )?;
    for (path, section, total) in sections {
        let mut subs = sub_query
            .query_map([&path, &section], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        // A date is never a branch: its statements show under the category itself.
        subs.retain(|(sub, _)| !is_date_like(sub));
        // Nor a category: a dated section shows under Other until Tidy Up re-files it.
        let category = if is_date_like(&section) {
            "Other".to_owned()
        } else {
            section.clone()
        };
        let place: Vec<String> = if path == PREFERENCES {
            vec!["Preferences".into(), category]
        } else {
            vec![category]
        };
        let node = root.at(&place);
        let direct = total - subs.iter().map(|(_, n)| n).sum::<i64>();
        if direct > 0 {
            node.statements.push(Statements {
                path: path.clone(),
                section: section.clone(),
                sub: None,
                count: direct,
            });
        }
        for (sub, count) in subs {
            node.child(&sub).statements.push(Statements {
                path: path.clone(),
                section: section.clone(),
                sub: Some(sub),
                count,
            });
        }
    }
    // Statements before a note's first section: not yet sorted into a category. They stay
    // visible as "Unsorted" so nothing in the profile or preferences disappears from the map.
    for (path, place) in [
        (PROFILE, vec!["Unsorted".to_owned()]),
        (PREFERENCES, vec!["Preferences".to_owned()]),
    ] {
        let opening: Option<i64> = db
            .query_row(
                "SELECT statements FROM note_sections WHERE path = ? AND heading = ''",
                [path],
                |r| r.get(0),
            )
            .ok();
        if let Some(count) = opening.filter(|n| *n > 0) {
            root.at(&place).statements.insert(
                0,
                Statements {
                    path: path.into(),
                    section: String::new(),
                    sub: None,
                    count,
                },
            );
        }
    }
    // Every other note, placed by its branch.
    let mut q = db.prepare(
        "SELECT notes.path, notes.title, notes.note_type, note_branch.branch, notes.summary FROM notes
         LEFT JOIN note_branch ON note_branch.path = notes.path
         WHERE notes.path NOT IN (?1, ?2) ORDER BY notes.path",
    )?;
    let notes = q
        .query_map([PROFILE, PREFERENCES], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (path, title, kind, branch, summary) in notes {
        let named = branch.map(|b| split_branch(&b)).filter(|b| !b.is_empty());
        let placed = named.as_ref().is_some_and(|levels| levels.len() > 1);
        let place = named.unwrap_or_else(|| default_branch(&path, &kind));
        root.at(&place).notes.push(NoteRef {
            path,
            title,
            kind,
            summary,
            placed,
        });
    }
    Ok(root.children)
}

/// The map as compact Markdown for `INDEX.md`: each branch names the notes and sections to read.
pub fn render(nodes: &[Node]) -> String {
    fn walk(out: &mut String, node: &Node, depth: usize) {
        let mut parts: Vec<String> = node
            .statements
            .iter()
            .map(|s| {
                let place = match (&s.sub, s.section.is_empty()) {
                    (Some(sub), _) => format!(" § {} › {sub}", s.section),
                    (None, false) => format!(" § {}", s.section),
                    (None, true) => String::new(),
                };
                format!("`{}`{place} ({})", s.path, s.count)
            })
            .collect();
        parts.extend(node.notes.iter().map(|n| format!("`{}`", n.path)));
        out.push_str(&"  ".repeat(depth));
        out.push_str(&format!("- {}", node.name));
        if !parts.is_empty() {
            out.push_str(&format!(": {}", parts.join("; ")));
        }
        out.push('\n');
        for child in &node.children {
            walk(out, child, depth + 1);
        }
    }
    let mut out = String::new();
    for node in nodes {
        walk(&mut out, node, 0);
    }
    out
}

#[cfg(test)]
mod date_tests {
    use super::is_date_like;
    #[test]
    fn dates_are_not_categories() {
        for d in [
            "2026",
            "2026-03",
            "2026-03-14",
            "March 2026",
            "14 Mar 2026",
            "Mar 14th, 2026",
            "Q1 2026",
            "Week 12",
            "Summer 2026",
            "2026/11/28",
            "FY26",
            "28 November",
        ] {
            assert!(is_date_like(d), "{d}");
        }
        for d in [
            "MSc",
            "Academics",
            "May",
            "Plans & goals",
            "Web 3",
            "Thesis 2",
            "Projects",
            "B2B",
        ] {
            assert!(!is_date_like(d), "{d}");
        }
    }
}
