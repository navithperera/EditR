//! A memory note as statements grouped under topic sections, plus staging that keeps one
//! pending proposal per note. Shared by the organizer and the Atlas outline editor.
use anyhow::Result;
use editr_core::storage::{Store, fenced, hash, new_note, parse, render};
use serde_yaml::Mapping;
use std::{fs, path::Path};
use uuid::Uuid;

/// Topic sections for profile and preference notes, in display order: (key, heading).
pub const SECTIONS: [(&str, &str); 16] = [
    ("identity", "Identity"),
    ("education", "Academics"),
    ("work", "Work & career"),
    ("skills", "Skills"),
    ("family", "Relationships"),
    ("places", "Places & travel"),
    ("interests", "Hobbies & interests"),
    ("devices", "Devices & setup"),
    ("plans", "Plans & goals"),
    ("communication", "Communication"),
    ("writing", "Writing style"),
    ("formatting", "Formatting"),
    ("tools", "Tools & software"),
    ("focus", "Topics & focus"),
    ("assistant", "Assistant behaviour"),
    ("other", "Other"),
];
pub const PROFILE_SECTIONS: [&str; 10] = [
    "identity",
    "education",
    "work",
    "skills",
    "family",
    "places",
    "interests",
    "devices",
    "plans",
    "other",
];
pub const PREFERENCE_SECTIONS: [&str; 7] = [
    "communication",
    "writing",
    "formatting",
    "tools",
    "focus",
    "assistant",
    "other",
];
/// Earlier names of renamed sections, still recognised in existing notes: (key, old heading).
const LEGACY: [(&str, &str); 3] = [
    ("education", "Education"),
    ("family", "Family & relationships"),
    ("interests", "Interests & hobbies"),
];
/// Sections EditR maintains itself. They hold links and past statements, not current memories.
const SPECIAL: [&str; 2] = ["Related", "History"];

pub fn is_topic(heading: &str) -> bool {
    !SPECIAL
        .iter()
        .any(|s| s.eq_ignore_ascii_case(heading.trim()))
}
/// A heading typed by the owner, kept as written apart from a leading capital.
pub fn literal(name: &str) -> String {
    let name = name.trim().trim_start_matches('#').trim();
    let mut c = name.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}
/// The heading for a section key, a known heading, or free text from a connected AI.
pub fn heading(name: &str) -> String {
    let name = name.trim().trim_start_matches('#').trim();
    let key = LEGACY
        .iter()
        .find(|(_, h)| h.eq_ignore_ascii_case(name))
        .map_or(name, |(k, _)| k);
    SECTIONS
        .iter()
        .find(|(k, h)| k.eq_ignore_ascii_case(key) || h.eq_ignore_ascii_case(key))
        .map_or_else(
            || {
                let mut c = name.chars();
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            },
            |(_, h)| (*h).to_owned(),
        )
}
fn rank(name: &str) -> usize {
    let canonical = heading(name);
    SECTIONS
        .iter()
        .position(|(_, h)| h.eq_ignore_ascii_case(&canonical))
        .unwrap_or(SECTIONS.len())
}
/// A branch path such as "Academics / MSc": up to three trimmed, capitalised levels.
pub fn branch_path(raw: &str) -> String {
    raw.split(['/', '>', '›'])
        .map(literal)
        .filter(|p| !p.is_empty() && !is_date_like(p))
        .take(3)
        .collect::<Vec<_>>()
        .join(" / ")
}
pub use editr_core::map::is_date_like;
/// The `### ` sub-branch name of a line, if it is one.
pub fn sub_heading(line: &str) -> Option<&str> {
    line.strip_prefix("### ").map(str::trim)
}
/// Line indexes of the `### ` sub-branch headings, leaving out look-alikes in code blocks.
pub fn sub_headings(lines: &[String]) -> Vec<usize> {
    let code = fenced(lines);
    (0..lines.len())
        .filter(|&i| !code[i] && sub_heading(&lines[i]).is_some())
        .collect()
}
/// The line index of the `# Title`, if the passage has one.
fn title_line(lines: &[String]) -> Option<usize> {
    let code = fenced(lines);
    (0..lines.len()).find(|&i| !code[i] && lines[i].starts_with("# "))
}
/// Lines as units to move: each code block whole, blank lines included, and every other line
/// that isn't blank on its own.
pub fn blocks(lines: Vec<String>) -> Vec<Vec<String>> {
    let code = fenced(&lines);
    let mut out: Vec<Vec<String>> = vec![];
    for (i, line) in lines.into_iter().enumerate() {
        if code[i] && i > 0 && code[i - 1] {
            out.last_mut().unwrap().push(line);
        } else if !line.trim().is_empty() {
            out.push(vec![line]);
        }
    }
    out
}

/// Where a statement lives: `None` is the passage before the first section.
pub type Group = Option<usize>;

pub use editr_core::statement::bare;
/// The provenance inside ` _(…)_`, if any.
pub fn provenance(line: &str) -> Option<String> {
    editr_core::statement::tag(line).map(str::to_owned)
}
fn is_statement(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty() && !t.starts_with('#') && !t.starts_with("<!--")
}

/// A note split into its main passage and `## ` sections, preserving every line.
pub struct Doc {
    pub meta: Mapping,
    pub main: Vec<String>,
    pub sections: Vec<(String, Vec<String>)>,
}
impl Doc {
    pub fn read(text: &str) -> Result<Self> {
        let (meta, body) = parse(text)?;
        let mut doc = Doc {
            meta,
            main: vec![],
            sections: vec![],
        };
        let lines: Vec<&str> = body.lines().collect();
        for (line, code) in lines.iter().zip(fenced(&lines)) {
            if let Some(h) = line.strip_prefix("## ").filter(|_| !code) {
                doc.sections.push((h.trim().to_owned(), vec![]));
            } else if let Some((_, lines)) = doc.sections.last_mut() {
                lines.push((*line).to_owned());
            } else {
                doc.main.push((*line).to_owned());
            }
        }
        Ok(doc)
    }
    pub fn fresh(path: &str, title: &str, kind: &str) -> Result<Self> {
        let mut doc = Doc::read(&new_note(path, title, &format!("# {title}\n"))?)?;
        doc.meta.insert("confidence".into(), "inferred".into());
        doc.meta
            .insert("sources".into(), serde_yaml::Value::Sequence(vec![]));
        if kind == "person" {
            doc.meta.insert(
                "tags".into(),
                serde_yaml::Value::Sequence(vec!["person".into()]),
            );
        }
        Ok(doc)
    }
    pub fn render(&self) -> Result<String> {
        let trim = |lines: &[String]| {
            let start = lines
                .iter()
                .position(|l| !l.trim().is_empty())
                .unwrap_or(lines.len());
            let end = lines
                .iter()
                .rposition(|l| !l.trim().is_empty())
                .map_or(start, |i| i + 1);
            lines[start..end].join("\n")
        };
        let mut body = trim(&self.main);
        for (heading, lines) in &self.sections {
            let inner = trim(lines);
            body.push_str(&format!("\n\n## {heading}"));
            if !inner.is_empty() {
                body.push_str(&format!("\n\n{inner}"));
            }
        }
        if !body.ends_with('\n') {
            body.push('\n');
        }
        if self.meta.is_empty() {
            Ok(body)
        } else {
            render(&self.meta, &body)
        }
    }
    pub fn lines(&self, group: Group) -> &Vec<String> {
        group.map_or(&self.main, |i| &self.sections[i].1)
    }
    pub fn lines_mut(&mut self, group: Group) -> &mut Vec<String> {
        match group {
            Some(i) => &mut self.sections[i].1,
            None => &mut self.main,
        }
    }
    /// Line indexes of the statements in a group. Lines of a code block are not statements.
    pub fn statement_lines(&self, group: Group) -> Vec<usize> {
        let lines = self.lines(group);
        lines
            .iter()
            .enumerate()
            .zip(fenced(lines))
            .filter(|((_, l), code)| !code && is_statement(l))
            .map(|(line, _)| line)
            .map(|(i, _)| i)
            .collect()
    }
    /// The main passage, then each topic section.
    pub fn groups(&self) -> Vec<Group> {
        std::iter::once(None)
            .chain(
                self.sections
                    .iter()
                    .enumerate()
                    .filter(|(_, (h, _))| is_topic(h))
                    .map(|(i, _)| Some(i)),
            )
            .collect()
    }
    /// Every current statement: (group, line index, text without bullet or provenance).
    pub fn statements(&self) -> Vec<(Group, usize, String)> {
        self.groups()
            .into_iter()
            .flat_map(|g| {
                self.statement_lines(g)
                    .into_iter()
                    .map(move |i| (g, i, bare(&self.lines(g)[i])))
            })
            .collect()
    }
    /// Statements that are no longer current, from `## History` (`- Until <date>: <text>`).
    pub fn past(&self) -> Vec<String> {
        self.sections
            .iter()
            .filter(|(h, _)| h.eq_ignore_ascii_case("History"))
            .flat_map(|(_, lines)| lines)
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let t = bare(l);
                match t.strip_prefix("Until ").and_then(|r| r.split_once(": ")) {
                    Some((_, rest)) => rest.to_owned(),
                    None => t,
                }
            })
            .collect()
    }
    /// The topic section with this heading, if present.
    pub fn find(&self, name: &str) -> Option<usize> {
        let name = name.trim();
        let mapped = heading(name);
        self.sections.iter().position(|(h, _)| {
            is_topic(h)
                && (h.eq_ignore_ascii_case(name)
                    || h.eq_ignore_ascii_case(&mapped)
                    || heading(h).eq_ignore_ascii_case(&mapped))
        })
    }
    /// The sub-branch a statement line sits under, if any.
    pub fn sub_of(&self, group: Group, line: usize) -> Option<String> {
        let lines = self.lines(group);
        let head = sub_headings(lines).into_iter().rfind(|&i| i < line)?;
        sub_heading(&lines[head]).map(str::to_owned)
    }
    /// Sub-branch headings in a group, in order.
    pub fn subs(&self, group: Group) -> Vec<String> {
        let lines = self.lines(group);
        sub_headings(lines)
            .into_iter()
            .filter_map(|i| sub_heading(&lines[i]).map(str::to_owned))
            .collect()
    }
    /// Append a statement to a group, inside a `### ` sub-branch when one is named. A missing
    /// sub-branch is created at the end of the group; statements without one stay above them.
    pub fn append_in(&mut self, group: Group, sub: Option<&str>, line: String) {
        self.append_block_in(group, sub, vec![line]);
    }
    /// [`append_in`](Self::append_in) for a block of lines that stays together.
    pub fn append_block_in(&mut self, group: Group, sub: Option<&str>, block: Vec<String>) {
        // A date is never a sub-branch; the statement's tag keeps its date.
        let sub = sub
            .map(literal)
            .filter(|s| !s.is_empty() && !is_date_like(s));
        let titled = group.is_none();
        let lines = self.lines_mut(group);
        // In the opening passage, statements go below the `# Title` line.
        let floor = if titled {
            title_line(lines).map_or(0, |i| i + 1)
        } else {
            0
        };
        let heads = sub_headings(lines);
        let (start, end) = match &sub {
            None => (0, heads.first().copied().unwrap_or(lines.len())),
            Some(name) => match heads
                .iter()
                .position(|&h| sub_heading(&lines[h]).is_some_and(|x| x.eq_ignore_ascii_case(name)))
            {
                Some(k) => (
                    heads[k] + 1,
                    heads.get(k + 1).copied().unwrap_or(lines.len()),
                ),
                None => {
                    while lines.last().is_some_and(|l| l.trim().is_empty()) {
                        lines.pop();
                    }
                    if !lines.is_empty() {
                        lines.push(String::new());
                    }
                    lines.push(format!("### {name}"));
                    (lines.len(), lines.len())
                }
            },
        };
        let start = start.max(floor).min(lines.len());
        let end = end.max(start);
        // After the last statement or code block, never inside one.
        let code = fenced(lines);
        let at = (start..end)
            .rev()
            .find(|&i| code[i] || is_statement(&lines[i]))
            .map_or(start, |i| i + 1);
        let mut next = at + block.len();
        lines.splice(at..at, block);
        if floor > 0 && at == floor {
            lines.insert(at, String::new());
            next += 1;
        }
        if lines.get(next).is_some_and(|l| sub_heading(l).is_some()) {
            lines.insert(next, String::new());
        }
        if at > 0 && sub_heading(&lines[at - 1]).is_some() {
            lines.insert(at, String::new());
        }
    }
    /// The note's branch in the memory map, from its `branch` frontmatter.
    pub fn branch(&self) -> Option<String> {
        self.meta
            .get("branch")
            .and_then(|v| v.as_str())
            .map(branch_path)
            .filter(|b| !b.is_empty())
    }
    pub fn set_branch(&mut self, branch: Option<&str>) {
        match branch.map(branch_path).filter(|b| !b.is_empty()) {
            Some(b) => {
                self.meta.insert("branch".into(), b.into());
            }
            None => {
                self.meta.remove("branch");
            }
        }
    }
    /// The topic section with this heading, created in display order before Related and History.
    pub fn topic(&mut self, name: &str) -> usize {
        if let Some(i) = self.find(name) {
            return i;
        }
        let wanted = heading(name);
        let r = rank(&wanted);
        let at = self
            .sections
            .iter()
            .position(|(h, _)| !is_topic(h) || (rank(h) > r && r < SECTIONS.len()))
            .unwrap_or(self.sections.len());
        self.sections.insert(at, (wanted, vec![]));
        at
    }
    /// Append a statement to a group, after its last statement.
    pub fn append(&mut self, group: Group, line: String) {
        let lines = self.lines_mut(group);
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        let after_bullet = lines
            .last()
            .is_some_and(|l| l.trim_start().starts_with("- ") || l.trim_start().starts_with("* "));
        if !lines.is_empty() && !after_bullet {
            lines.push(String::new());
        }
        lines.push(line);
    }
    /// The special section (Related or History), created at the end when missing.
    pub fn special(&mut self, name: &str) -> &mut Vec<String> {
        let at = match self
            .sections
            .iter()
            .position(|(h, _)| h.eq_ignore_ascii_case(name))
        {
            Some(i) => i,
            None => {
                let at = if name == "Related" {
                    self.sections
                        .iter()
                        .position(|(h, _)| h.eq_ignore_ascii_case("History"))
                        .unwrap_or(self.sections.len())
                } else {
                    self.sections.len()
                };
                self.sections.insert(at, (name.to_owned(), vec![]));
                at
            }
        };
        &mut self.sections[at].1
    }
    /// Move a replaced statement to `## History`, newest first.
    pub fn retire(&mut self, old: &str, until: &str) {
        let entry = format!("- Until {until}: {}", old.trim().trim_start_matches("- "));
        let history = self.special("History");
        let start = history
            .iter()
            .position(|l| !l.trim().is_empty())
            .unwrap_or(history.len());
        history.insert(start, entry);
    }
    pub fn text(&self) -> String {
        self.main
            .iter()
            .chain(self.sections.iter().flat_map(|(_, l)| l))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Move statements that sit above a note's `# Title` line below it, as earlier versions
/// wrote them. Returns how many moved.
pub fn title_first(doc: &mut Doc) -> usize {
    let Some(title) = title_line(&doc.main) else {
        return 0;
    };
    let above: Vec<usize> = doc
        .statement_lines(None)
        .into_iter()
        .filter(|&i| i < title)
        .collect();
    if above.is_empty() {
        return 0;
    }
    let moved: Vec<String> = above.iter().map(|&i| doc.main[i].clone()).collect();
    for &i in above.iter().rev() {
        doc.main.remove(i);
    }
    for line in moved.iter() {
        doc.append_in(None, None, line.clone());
    }
    moved.len()
}

/// A proposal waiting for review.
pub struct Pending {
    pub id: Uuid,
    pub target: String,
    pub base: Option<String>,
    pub text: String,
    pub created: String,
}

/// Proposals waiting for review, newest first.
pub fn pending(s: &Store) -> Result<Vec<Pending>> {
    let db = s.db()?;
    let mut q =
        db.prepare("SELECT path FROM file_state WHERE path GLOB '_inbox/proposals/*.md'")?;
    let paths = q
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = vec![];
    for path in paths {
        let Some(id) = Path::new(&path)
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.parse().ok())
        else {
            continue;
        };
        if let Ok((p, body)) = s.proposal(id)
            && p.action != "delete"
            && p.superseded_by.is_none()
        {
            out.push(Pending {
                id,
                target: p.target_path,
                base: p.base_sha256,
                text: body,
                created: p.created_at,
            });
        }
    }
    out.sort_by(|a, b| b.created.cmp(&a.created));
    Ok(out)
}

/// The version of a note new changes build on.
pub struct Effective {
    /// The note as it is on disk.
    pub current: Option<String>,
    /// The text to build on: the newest applicable pending proposal in Approval Queue mode,
    /// otherwise the file. One proposal per note then collects every change.
    pub text: Option<String>,
    /// Pending proposals the next change supersedes.
    pub merged: Vec<Uuid>,
}
pub fn effective(s: &Store, path: &str, waiting: &[Pending]) -> Result<Effective> {
    effective_with(s, path, waiting, s.config.write_mode == "approval")
}
/// Like [`effective`], building on pending proposals whenever `staging`, as changes that are
/// always reviewed do, whatever the write mode.
pub fn effective_with(
    s: &Store,
    path: &str,
    waiting: &[Pending],
    staging: bool,
) -> Result<Effective> {
    let current = s.raw(path)?;
    let base = current.as_ref().map(|c| hash(c.as_bytes()));
    if staging {
        let matching: Vec<_> = waiting
            .iter()
            .filter(|p| p.target == path && p.base == base)
            .collect();
        if let Some(newest) = matching.first() {
            return Ok(Effective {
                text: Some(newest.text.clone()),
                merged: matching.iter().map(|m| m.id).collect(),
                current,
            });
        }
    }
    Ok(Effective {
        text: current.clone(),
        current,
        merged: vec![],
    })
}
/// Write or stage a note's new text, replacing the pending proposals it supersedes.
pub fn stage(
    s: &Store,
    path: &str,
    before: &Effective,
    text: &str,
    source: &str,
    reason: &str,
) -> Result<serde_json::Value> {
    stage_as(s, path, before, text, source, reason, false)
}
/// Like [`stage`], but always as a proposal for review, whatever the write mode.
pub fn stage_as(
    s: &Store,
    path: &str,
    before: &Effective,
    text: &str,
    source: &str,
    reason: &str,
    review: bool,
) -> Result<serde_json::Value> {
    let base = before
        .current
        .as_ref()
        .map_or("absent".to_owned(), |c| hash(c.as_bytes()));
    let outcome = if review {
        s.propose(path, Some(text), source, reason, Some(&base))?
    } else {
        s.mutate(path, Some(text), source, reason, Some(&base))?
    };
    for id in &before.merged {
        fs::remove_file(s.resolve(&format!("_inbox/proposals/{id}.md"), false)?)?;
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sub_branches_and_legacy_names() {
        let mut doc = Doc::read("# Core profile\n\n## Education\n\n- Loose.\n").unwrap();
        let academics = doc.topic("education");
        assert_eq!(
            doc.sections[academics].0, "Education",
            "existing legacy heading is reused"
        );
        doc.append_in(Some(academics), Some("msc"), "- Master's.".into());
        doc.append_in(Some(academics), Some("BSc"), "- Bachelor's.".into());
        doc.append_in(Some(academics), Some("Msc"), "- Thesis.".into());
        doc.append_in(Some(academics), None, "- General.".into());
        let text = doc.render().unwrap();
        assert_eq!(
            text,
            "# Core profile\n\n## Education\n\n- Loose.\n- General.\n\n### Msc\n\n- Master's.\n- Thesis.\n\n### BSc\n\n- Bachelor's.\n"
        );
        let lines = doc.statement_lines(Some(academics));
        assert_eq!(
            doc.sub_of(Some(academics), lines[3]).as_deref(),
            Some("Msc")
        );
        assert_eq!(doc.sub_of(Some(academics), lines[0]), None);
        assert_eq!(
            branch_path(" academics/ msc  > thesis / x"),
            "Academics / Msc / Thesis"
        );
        doc.set_branch(Some("relationships / family"));
        assert_eq!(doc.branch().as_deref(), Some("Relationships / Family"));
    }
    #[test]
    fn code_blocks_stay_whole() {
        let code = "```python\n## Setup\n### Step\n# comment\n\n- x = 1\n```";
        let text = format!("# X\n\n- one\n\n{code}\n\n## Tools\n\n### Mine\n\n{code}\n");
        let mut doc = Doc::read(&text).unwrap();
        assert_eq!(doc.render().unwrap(), text);
        assert_eq!(doc.sections.len(), 1);
        assert_eq!(doc.subs(Some(0)), ["Mine"]);
        assert_eq!(doc.statements().len(), 1);
        doc.append_in(None, None, "- two".into());
        doc.append_in(Some(0), Some("Mine"), "- three".into());
        assert_eq!(
            doc.render().unwrap(),
            format!("# X\n\n- one\n\n{code}\n- two\n\n## Tools\n\n### Mine\n\n{code}\n- three\n")
        );
        assert_eq!(blocks(code.lines().map(str::to_owned).collect()).len(), 1);
        // Statements are never moved below a comment that only looks like a title.
        let mut untitled = Doc::read("- one\n\n```\n# comment\n```\n").unwrap();
        assert_eq!(title_first(&mut untitled), 0);
        // One stray fence doesn't hide the sections after it, nor does inline code.
        for stray in ["```", "```x```"] {
            let doc = Doc::read(&format!("# X\n\n{stray}\n\n## Tools\n\n- one\n")).unwrap();
            assert_eq!(doc.sections.len(), 1, "{stray}");
        }
    }
    #[test]
    fn opening_statements_go_below_the_title() {
        let mut doc = Doc::read("# Priya\n").unwrap();
        doc.append_in(None, None, "- Is a mentor.".into());
        doc.append_in(None, None, "- Reviews designs.".into());
        assert_eq!(
            doc.render().unwrap(),
            "# Priya\n\n- Is a mentor.\n- Reviews designs.\n"
        );
        assert_eq!(
            title_first(&mut Doc::read("- Stray.\n# Priya\n").unwrap()),
            1
        );
    }
    #[test]
    fn sections_are_created_in_display_order() {
        let mut doc = Doc::read("# Core profile\n\n## History\n\n- Until 2026: old\n").unwrap();
        let family = doc.topic("family");
        doc.append(Some(family), "- Has a brother.".into());
        let identity = doc.topic("Identity");
        doc.append(Some(identity), "- Lives in Porto.".into());
        let custom = doc.topic("music");
        doc.append(Some(custom), "- Plays piano.".into());
        let names: Vec<_> = doc.sections.iter().map(|(h, _)| h.as_str()).collect();
        assert_eq!(names, ["Identity", "Relationships", "Music", "History"]);
        assert_eq!(doc.statements().len(), 3);
        assert_eq!(doc.past(), ["old"]);
        assert_eq!(
            provenance("- x _(chatgpt · 2026)_").as_deref(),
            Some("chatgpt · 2026")
        );
    }
}
