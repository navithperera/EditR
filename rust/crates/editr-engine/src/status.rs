//! A project's status from what its note says: completion language and end dates.
use crate::dates::{cmp, mentioned};
use editr_core::statement::Bullet;
use serde_yaml::Mapping;
use std::cmp::Ordering;

const DONE: [&str; 14] = [
    "completed",
    "complete",
    "finished",
    "concluded",
    "wrapped up",
    "ended",
    "graduated",
    "defended",
    "shipped",
    "delivered",
    "handed in",
    "was held",
    "were held",
    "took place",
];
const FUTURE: [&str; 12] = [
    "will",
    "plans",
    "planned",
    "planning",
    "upcoming",
    "expected",
    "expects",
    "scheduled",
    "aims",
    "going to",
    "intends",
    "next",
];
const ONGOING: [&str; 8] = [
    "currently",
    "still",
    "ongoing",
    "in progress",
    "is building",
    "is working",
    "continues",
    "is developing",
];

fn has(text: &str, phrases: &[&str]) -> bool {
    let t = format!(
        " {} ",
        text.to_lowercase()
            .replace(|c: char| !c.is_alphanumeric(), " ")
    );
    phrases.iter().any(|p| t.contains(&format!(" {p} ")))
}

/// What a project's statements say about its status.
#[derive(Debug, PartialEq)]
pub struct Evidence {
    /// The status the content implies: completed or active.
    pub status: &'static str,
    /// The statement or field that shows it, with its line when it is a statement.
    pub because: String,
    pub line: Option<usize>,
}

/// The status a project note's content implies, if it is clear. `today` is YYYY-MM-DD.
pub fn infer(meta: &Mapping, bullets: &[Bullet], today: &str) -> Option<Evidence> {
    let ongoing = bullets.iter().find(|b| has(&b.text, &ONGOING));
    if let Some(b) = ongoing {
        return Some(Evidence {
            status: "active",
            because: b.text.clone(),
            line: Some(b.line),
        });
    }
    if let Some(ended) = meta.get("ended").and_then(|v| v.as_str())
        && cmp(ended, today) != Ordering::Greater
    {
        return Some(Evidence {
            status: "completed",
            because: format!("ended: {ended}"),
            line: None,
        });
    }
    bullets
        .iter()
        .find(|b| {
            has(&b.text, &DONE)
                && !has(&b.text, &FUTURE)
                && mentioned(&b.text)
                    .iter()
                    .all(|d| cmp(d, today) != Ordering::Greater)
        })
        .map(|b| Evidence {
            status: "completed",
            because: b.text.clone(),
            line: Some(b.line),
        })
}

/// True when a statement says something finished, with no plan in it.
pub fn finished(text: &str) -> bool {
    has(text, &DONE) && !has(text, &FUTURE)
}

/// The status a note records, defaulting to active.
pub fn recorded(meta: &Mapping) -> String {
    meta.get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("active")
        .to_owned()
}

/// True when a recorded status disagrees with the content: active but finished, or completed
/// or archived while the note says work continues.
pub fn contradicts(recorded: &str, inferred: &str) -> bool {
    match recorded {
        "active" => inferred == "completed",
        "completed" | "archived" => inferred == "active",
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use editr_core::statement::bullets;
    fn status(body: &str, today: &str) -> Option<&'static str> {
        let text = format!("# P\n\n{body}\n");
        infer(&Mapping::new(), &bullets(&text), today).map(|e| e.status)
    }
    #[test]
    fn infers_completion_from_language_and_dates() {
        let today = "2026-11-26";
        assert_eq!(
            status("- Completed August-September 2026.", today),
            Some("completed")
        );
        assert_eq!(
            status("- Webinars were held in June and September 2026.", today),
            Some("completed")
        );
        assert_eq!(status("- Will be completed in 2027.", today), None);
        assert_eq!(
            status("- Completed August 2027.", today),
            None,
            "a future date"
        );
        assert_eq!(status("- Builds a pricing model.", today), None);
        assert_eq!(
            status(
                "- Completed the first phase.\n- Currently writing the paper.",
                today
            ),
            Some("active")
        );
        let mut meta = Mapping::new();
        meta.insert("ended".into(), "2026-03".into());
        assert_eq!(
            infer(&meta, &[], today).map(|e| e.status),
            Some("completed")
        );
        assert!(contradicts("active", "completed") && !contradicts("superseded", "active"));
    }
}
