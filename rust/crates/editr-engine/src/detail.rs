//! How much detail each connected AI is given when it reads a note.
//!
//! Notes are always saved in full, so the full version stays as the backup. A detail level
//! only changes what a client reads:
//! - `brief`: the note's statements under their headings, without source tags, History or
//!   frontmatter. The fewest tokens.
//! - `standard`: the note as it is saved. The default.
//! - `full`: the note as saved, plus the source passages behind each statement, from
//!   `_provenance/`. The most tokens.
use editr_core::statement::{bare, is_special};
use editr_core::storage::{Config, heading_line, parse};

pub const LEVELS: [&str; 3] = ["brief", "standard", "full"];

/// The level for a client, or standard for the owner.
pub fn level<'a>(config: &'a Config, client: Option<&str>) -> &'a str {
    let Some(client) = client else {
        return "standard";
    };
    let key = crate::access::client_key(client);
    let wanted = config
        .detail
        .get(&key)
        .unwrap_or(&config.default_detail)
        .as_str();
    if LEVELS.contains(&wanted) {
        wanted
    } else {
        "standard"
    }
}

/// A note reduced to its statements under their headings.
pub fn brief(raw: &str) -> String {
    let (meta, body) = parse(raw).unwrap_or_default();
    let mut out = String::new();
    if let Some(title) = meta.get("title").and_then(|v| v.as_str())
        && !body.lines().any(|l| l.starts_with("# "))
    {
        out.push_str(&format!("# {title}\n"));
    }
    let mut fence = None;
    let mut skipping = false;
    for line in body.lines() {
        if let Some(h) = heading_line(line, &mut fence) {
            let level = h.bytes().take_while(|&b| b == b'#').count();
            let name = h[level..].trim();
            if level <= 2 {
                skipping = level == 2 && is_special(name);
            }
            if !skipping {
                if !out.is_empty() && level > 1 {
                    out.push('\n');
                }
                out.push_str(&format!("{} {name}\n", "#".repeat(level)));
            }
            continue;
        }
        let t = line.trim();
        if skipping || t.is_empty() || t.starts_with("<!--") {
            continue;
        }
        out.push_str(&format!("- {}\n", bare(t)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brief_keeps_statements_and_headings_only() {
        let raw = "---\ntitle: Core profile\nsources:\n- chatgpt\n---\n# Core profile\n\n## Academics\n\n### MSc\n\n- Studies marine biology. _(chatgpt · learned 2026-03)_\n\n## Related\n\n- [[projects/x|X]]\n\n## History\n\n- Until 2025: Studied chemistry. _(gemini)_\n";
        assert_eq!(
            brief(raw),
            "# Core profile\n\n## Academics\n\n### MSc\n- Studies marine biology.\n"
        );
        let mut config = Config::default();
        assert_eq!(level(&config, None), "standard");
        config.detail.insert("claude-ai".into(), "brief".into());
        assert_eq!(level(&config, Some("Claude-AI")), "brief");
        config.default_detail = "full".into();
        assert_eq!(level(&config, Some("codex")), "full");
    }
}
