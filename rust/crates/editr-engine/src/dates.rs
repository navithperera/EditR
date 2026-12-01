//! Dates written in statements: ISO forms and "August 2026" style month names.
use chrono::NaiveDate;

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// A usable date label: YYYY, YYYY-MM or YYYY-MM-DD.
pub fn stamp(date: Option<&str>) -> Option<String> {
    let d = date?.trim();
    let ok = match d.len() {
        10 => NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok(),
        7 => NaiveDate::parse_from_str(&format!("{d}-01"), "%Y-%m-%d").is_ok(),
        4 => d.bytes().all(|b| b.is_ascii_digit()),
        _ => false,
    };
    ok.then(|| d.to_owned())
}

fn month(word: &str) -> Option<usize> {
    let w = word.to_lowercase();
    MONTHS.iter().position(|m| {
        *m == w || (w.len() == 3 && m.starts_with(&w)) || (w == "sept" && *m == "september")
    })
}

/// Every date a text mentions, in order: `2026-06-04`, `2026-06`, `June 2026`,
/// `June-September 2026` (both months), or a bare year from 1900 to 2099.
pub fn mentioned(text: &str) -> Vec<String> {
    let tokens: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | ';' | '.' | '–' | '—'))
        .filter(|t| !t.is_empty())
        .collect();
    let mut out = vec![];
    let mut pending: Vec<usize> = vec![];
    for t in &tokens {
        if let Some(d) = stamp(Some(t)).filter(|d| d.len() > 4) {
            out.push(d);
            pending.clear();
            continue;
        }
        let parts: Vec<&str> = t.split(['-', '/']).collect();
        let months: Vec<usize> = parts.iter().filter_map(|p| month(p)).collect();
        if !months.is_empty() && months.len() == parts.len() {
            pending.extend(months);
            continue;
        }
        if !pending.is_empty()
            && matches!(
                t.to_lowercase().as_str(),
                "and" | "to" | "&" | "or" | "through"
            )
        {
            continue;
        }
        if t.len() == 4
            && t.bytes().all(|b| b.is_ascii_digit())
            && (t.starts_with("19") || t.starts_with("20"))
        {
            if pending.is_empty() {
                out.push((*t).to_owned());
            } else {
                for m in pending.drain(..) {
                    out.push(format!("{t}-{:02}", m + 1));
                }
            }
            continue;
        }
        pending.clear();
    }
    out
}

/// Compare two date labels of any precision by their shared prefix. `2026` equals `2026-06`.
pub fn cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let n = a.len().min(b.len());
    a[..n].cmp(&b[..n])
}

/// The local calendar date as a label.
pub fn today() -> String {
    editr_core::storage::today()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_iso_and_written_dates() {
        assert_eq!(
            mentioned("Completed August-September 2026."),
            ["2026-08", "2026-09"]
        );
        assert_eq!(
            mentioned("Held webinars in June and September 2026"),
            ["2026-06", "2026-09"]
        );
        assert_eq!(
            mentioned("Started 2025-02-03, ended 2026"),
            ["2025-02-03", "2026"]
        );
        assert_eq!(mentioned("Joined in Sept 2024"), ["2024-09"]);
        assert!(mentioned("Team 7 scored 1500 points").is_empty());
        assert_eq!(cmp("2026", "2026-06"), std::cmp::Ordering::Equal);
        assert_eq!(cmp("2026-06", "2025-12"), std::cmp::Ordering::Greater);
        assert_eq!(stamp(Some("2026-13")), None);
    }
}
