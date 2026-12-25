//! Statements in a note as the file holds them, with line numbers and the section around
//! them. Shared by the index, the audit and provenance.
use crate::storage::{fenced, heading_line};

/// A statement's trailing tag, such as `chatgpt · learned 2025-12 · effective 2026-06`.
///
/// `learned` is when the source learned the fact; `effective` is when it happened or took
/// effect. The older format, `chatgpt · 2025-12`, has one bare date, which means learned.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize)]
pub struct Tag {
    pub source: Option<String>,
    pub learned: Option<String>,
    pub effective: Option<String>,
    /// personal or private; None is normal.
    pub sensitivity: Option<String>,
    /// The owner confirmed the statement.
    pub verified: bool,
    /// Parts EditR does not recognise, kept in order.
    pub other: Vec<String>,
}
fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    match b.len() {
        4 => digits(0..4),
        7 => digits(0..4) && b[4] == b'-' && digits(5..7),
        10 => digits(0..4) && b[4] == b'-' && digits(5..7) && b[7] == b'-' && digits(8..10),
        _ => false,
    }
}
/// Sensitivity levels, least restricted first.
pub const LEVELS: [&str; 3] = ["normal", "personal", "private"];
/// The rank of a sensitivity level: normal 0, personal 1, private 2.
pub fn level(name: Option<&str>) -> usize {
    name.and_then(|n| LEVELS.iter().position(|l| l.eq_ignore_ascii_case(n.trim())))
        .unwrap_or(0)
}
/// A note's own level from its `sensitivity` frontmatter. A value EditR doesn't know, such as
/// `confidential` or a typo, counts as private: the owner meant to restrict the note.
pub fn note_level(meta: &serde_yaml::Mapping) -> usize {
    match meta.get("sensitivity") {
        None | Some(serde_yaml::Value::Null) => 0,
        Some(v) => match v.as_str().map(str::trim) {
            Some("") => 0,
            Some(name) => LEVELS
                .iter()
                .position(|l| l.eq_ignore_ascii_case(name))
                .unwrap_or(2),
            None => 2,
        },
    }
}
impl Tag {
    pub fn parse(text: &str) -> Self {
        let mut tag = Tag::default();
        for (i, part) in text.split('·').map(str::trim).enumerate() {
            let lower = part.to_lowercase();
            if let Some(d) = lower.strip_prefix("learned ").filter(|d| is_date(d.trim())) {
                tag.learned = Some(d.trim().to_owned());
            } else if let Some(d) = lower
                .strip_prefix("effective ")
                .filter(|d| is_date(d.trim()))
            {
                tag.effective = Some(d.trim().to_owned());
            } else if is_date(part) && tag.learned.is_none() {
                tag.learned = Some(part.to_owned());
            } else if lower == "personal" || lower == "private" {
                tag.sensitivity = Some(lower);
            } else if lower == "normal" {
            } else if lower == "verified" {
                tag.verified = true;
            } else if i == 0 && !part.is_empty() {
                tag.source = Some(part.to_owned());
            } else if !part.is_empty() {
                tag.other.push(part.to_owned());
            }
        }
        tag
    }
    pub fn render(&self) -> String {
        let mut parts: Vec<String> = vec![];
        parts.extend(self.source.clone());
        parts.extend(self.learned.as_ref().map(|d| format!("learned {d}")));
        parts.extend(self.effective.as_ref().map(|d| format!("effective {d}")));
        parts.extend(self.sensitivity.clone().filter(|s| level(Some(s)) > 0));
        if self.verified {
            parts.push("verified".into());
        }
        parts.extend(self.other.iter().cloned());
        parts.join(" · ")
    }
    /// The line for a statement with this tag.
    pub fn line(&self, text: &str) -> String {
        let tag = self.render();
        if tag.is_empty() {
            format!("- {}", text.trim())
        } else {
            format!("- {} _({tag})_", text.trim())
        }
    }
}

/// One current statement: a bullet or paragraph line in a topic section.
#[derive(Debug, Clone, PartialEq)]
pub struct Bullet {
    /// 1-based line number in the whole file, frontmatter included.
    pub line: usize,
    /// The `## ` section it sits in, or "" before the first section.
    pub heading: String,
    /// The `### ` sub-branch it sits in, if any.
    pub sub: Option<String>,
    /// The line as written.
    pub raw: String,
    /// The statement without bullet marker or trailing ` _(…)_` tag.
    pub text: String,
    pub tag: Tag,
}

/// Statement text without a list marker or trailing ` _(…)_` tag.
pub fn bare(line: &str) -> String {
    let t = line.trim();
    let t = t
        .strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .unwrap_or(t)
        .trim();
    match t.rfind(" _(") {
        Some(i) if t.ends_with(")_") => t[..i].trim().to_owned(),
        _ => t.to_owned(),
    }
}
/// The tag inside a trailing ` _(…)_`, if any.
pub fn tag(line: &str) -> Option<&str> {
    let t = line.trim();
    let i = t.rfind(" _(")?;
    t.ends_with(")_").then(|| &t[i + 3..t.len() - 2])
}

/// Sections EditR maintains itself; they hold links and past statements.
pub fn is_special(heading: &str) -> bool {
    ["related", "history"].contains(&heading.trim().to_lowercase().as_str())
}

/// Every current statement in a note's full text, in order. `## Related` and `## History`,
/// headings, comments and fenced code are not statements.
pub fn bullets(text: &str) -> Vec<Bullet> {
    let mut out = vec![];
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = text.lines().collect();
    // Skip YAML frontmatter.
    let start = if lines.first().is_some_and(|l| l.trim_end() == "---") {
        lines[1..]
            .iter()
            .position(|l| matches!(l.trim_end(), "---" | "..."))
            .map_or(lines.len(), |i| i + 2)
    } else {
        0
    };
    let body = &lines[start..];
    let mut heading = String::new();
    let mut sub = None;
    let mut special = false;
    for ((i, line), code) in body.iter().enumerate().zip(fenced(body)) {
        if code {
            continue;
        }
        if let Some(h) = heading_line(line, &mut None) {
            let level = h.bytes().take_while(|&b| b == b'#').count();
            let name = h[level..].trim().to_owned();
            match level {
                2 => {
                    special = is_special(&name);
                    heading = name;
                    sub = None;
                }
                3 => sub = Some(name),
                _ => {}
            }
            continue;
        }
        let t = line.trim();
        if special || t.is_empty() || t.starts_with("<!--") {
            continue;
        }
        out.push(Bullet {
            line: start + i + 1,
            heading: heading.clone(),
            sub: sub.clone(),
            raw: (*line).to_owned(),
            text: bare(line),
            tag: Tag::parse(tag(line).unwrap_or("")),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn statements_with_lines_and_sections() {
        let text = "---\nid: x\n---\n# Core\n\n- Loose. _(user)_\n\n## Academics\n\n### MSc\n\n- Thesis.\n\n```\n- code\n```\n\n## Related\n\n- [[x]]\n\n## History\n\n- Until 2026: old\n";
        let b = bullets(text);
        assert_eq!(b.len(), 2, "{b:?}");
        assert_eq!(
            (b[0].line, b[0].heading.as_str(), b[0].text.as_str()),
            (6, "", "Loose.")
        );
        assert_eq!((b[1].line, b[1].heading.as_str()), (12, "Academics"));
        assert_eq!(b[1].sub.as_deref(), Some("MSc"));
        assert_eq!(tag("- a _(chatgpt · 2026)_"), Some("chatgpt · 2026"));
    }
    #[test]
    fn tags_hold_two_dates_and_read_the_old_format() {
        let new = Tag::parse("chatgpt · learned 2025-12 · effective 2026-06");
        assert_eq!(new.source.as_deref(), Some("chatgpt"));
        assert_eq!(new.learned.as_deref(), Some("2025-12"));
        assert_eq!(new.effective.as_deref(), Some("2026-06"));
        assert_eq!(
            new.render(),
            "chatgpt · learned 2025-12 · effective 2026-06"
        );
        let old = Tag::parse("gemini · 2025-12");
        assert_eq!(
            (old.learned.as_deref(), old.effective.as_deref()),
            (Some("2025-12"), None)
        );
        assert_eq!(old.render(), "gemini · learned 2025-12");
        let full = Tag::parse("user · learned 2026-11-26 · private · verified · note");
        assert_eq!(full.sensitivity.as_deref(), Some("private"));
        assert!(full.verified);
        assert_eq!(
            full.render(),
            "user · learned 2026-11-26 · private · verified · note"
        );
        assert_eq!(Tag::parse("").line("Plain."), "- Plain.");
        assert_eq!(level(Some("Personal")), 1);
        assert_eq!(level(None), 0);
    }
}
