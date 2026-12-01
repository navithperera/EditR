//! Keep profile and preference statements under their category headings.
//!
//! `profile/core.md` groups statements under Identity, Academics, Work & career and the other
//! categories in AGENTS.md; `profile/preferences.md` under Communication, Writing style and so
//! on. A statement that arrives without a section, or sits in a flat list from an older import,
//! is placed by the keywords it contains, falling back to Other.
use crate::note::{Doc, heading};

/// Keywords for each profile section key, matched against lowercase words and phrases.
const PROFILE: [(&str, &[&str]); 9] = [
    (
        "family",
        &[
            "brother",
            "sister",
            "mother",
            "father",
            "mom",
            "mum",
            "dad",
            "parent",
            "parents",
            "wife",
            "husband",
            "partner",
            "girlfriend",
            "boyfriend",
            "son",
            "daughter",
            "cousin",
            "aunt",
            "uncle",
            "grandmother",
            "grandfather",
            "grandma",
            "grandpa",
            "friend",
            "friends",
            "family",
            "married",
            "sibling",
            "siblings",
            "niece",
            "nephew",
        ],
    ),
    (
        "education",
        &[
            "university",
            "college",
            "school",
            "degree",
            "msc",
            "bsc",
            "phd",
            "master",
            "masters",
            "bachelor",
            "gpa",
            "thesis",
            "course",
            "courses",
            "studies",
            "studying",
            "student",
            "semester",
            "exam",
            "exams",
            "grade",
            "grades",
            "module",
            "modules",
            "lecture",
            "dissertation",
            "graduated",
            "graduate",
            "undergraduate",
            "major",
        ],
    ),
    (
        "work",
        &[
            "works",
            "worked",
            "job",
            "employer",
            "intern",
            "internship",
            "company",
            "career",
            "salary",
            "hired",
            "scholarship",
            "startup",
            "employed",
            "freelance",
            "consultant",
            "manager",
            "colleague",
            "colleagues",
            "office",
            "position",
            "promotion",
            "client",
            "clients",
            "business",
        ],
    ),
    (
        "devices",
        &[
            "macbook",
            "iphone",
            "ipad",
            "laptop",
            "pc",
            "computer",
            "phone",
            "keyboard",
            "monitor",
            "setup",
            "mac",
            "windows",
            "linux",
            "android",
            "headphones",
            "airpods",
            "watch",
            "desktop",
        ],
    ),
    (
        "plans",
        &[
            "plans",
            "planning",
            "goal",
            "goals",
            "intends",
            "hopes",
            "aims",
            "applying",
            "upcoming",
            "will",
            "wants to",
            "next year",
            "aspires",
            "dream",
        ],
    ),
    (
        "skills",
        &[
            "skill",
            "skills",
            "proficient",
            "programming",
            "python",
            "rust",
            "swift",
            "javascript",
            "typescript",
            "excel",
            "certified",
            "certification",
            "expert",
            "experienced",
            "fluent",
            "sql",
        ],
    ),
    (
        "places",
        &[
            "visited",
            "travel",
            "travels",
            "travelled",
            "traveled",
            "trip",
            "trips",
            "moved",
            "holiday",
            "vacation",
            "flew",
            "abroad",
            "visit",
            "visiting",
        ],
    ),
    (
        "interests",
        &[
            "hobby", "hobbies", "enjoys", "plays", "game", "games", "gaming", "music", "reading",
            "cooking", "sport", "sports", "football", "cricket", "chess", "anime", "pokémon",
            "pokemon", "hiking", "likes", "fan", "loves", "watches", "guitar", "piano",
        ],
    ),
    (
        "identity",
        &[
            "name",
            "named",
            "born",
            "age",
            "aged",
            "old",
            "nationality",
            "citizen",
            "pronouns",
            "speaks",
            "language",
            "languages",
            "native",
            "identifies",
            "lives",
            "living",
            "religion",
            "birthday",
        ],
    ),
];
const PREFERENCE: [(&str, &[&str]); 6] = [
    (
        "writing",
        &[
            "spelling",
            "british",
            "american",
            "dash",
            "dashes",
            "punctuation",
            "comma",
            "oxford",
            "prose",
            "wording",
            "vocabulary",
            "jargon",
            "voice",
        ],
    ),
    (
        "formatting",
        &[
            "bullet",
            "bullets",
            "list",
            "lists",
            "table",
            "tables",
            "length",
            "concise",
            "short",
            "brief",
            "headings",
            "markdown",
            "format",
            "formatting",
            "emoji",
            "emojis",
            "units",
            "metric",
            "code blocks",
        ],
    ),
    (
        "communication",
        &[
            "tone",
            "formal",
            "casual",
            "friendly",
            "direct",
            "polite",
            "language",
            "reply",
            "replies",
            "respond",
            "responses",
            "honest",
            "blunt",
        ],
    ),
    (
        "tools",
        &[
            "app",
            "apps",
            "editor",
            "vim",
            "vscode",
            "xcode",
            "software",
            "tool",
            "tools",
            "library",
            "framework",
            "browser",
            "terminal",
        ],
    ),
    (
        "focus",
        &[
            "focus",
            "emphasise",
            "emphasize",
            "topics",
            "subjects",
            "interested",
            "priority",
        ],
    ),
    (
        "assistant",
        &[
            "assistant",
            "explain",
            "ask",
            "think",
            "always",
            "never",
            "should",
            "don't",
            "avoid",
            "check",
            "verify",
            "suggest",
            "remind",
        ],
    ),
];

/// The section key a statement belongs to in a profile or preference note.
pub fn classify(text: &str, preference: bool) -> &'static str {
    let lower = format!(
        " {} ",
        text.to_lowercase()
            .replace(|c: char| !c.is_alphanumeric() && c != '\'', " ")
    );
    let table: &[(&str, &[&str])] = if preference { &PREFERENCE } else { &PROFILE };
    table
        .iter()
        .map(|(key, words)| {
            let hits = words
                .iter()
                .filter(|w| lower.contains(&format!(" {w} ")))
                .count();
            (*key, hits)
        })
        .filter(|(_, hits)| *hits > 0)
        // The earliest entry wins a tie: relationships and studies are more specific than
        // the identity words that often accompany them.
        .max_by(|a, b| a.1.cmp(&b.1).then(std::cmp::Ordering::Greater))
        .map_or("other", |(key, _)| key)
}

/// Which category scheme a note uses, if any.
pub fn scheme(path: &str) -> Option<bool> {
    match path {
        "profile/core.md" => Some(false),
        "profile/preferences.md" => Some(true),
        _ => None,
    }
}

/// Move statements that sit before the first section of a profile or preference note under
/// their category headings. Returns how many moved.
pub fn file_loose(doc: &mut Doc, path: &str) -> usize {
    let Some(preference) = scheme(path) else {
        return 0;
    };
    let loose = doc.statement_lines(None);
    let mut moved = vec![];
    for &i in loose.iter().rev() {
        moved.push(doc.main.remove(i));
    }
    moved.reverse();
    for line in &moved {
        let text = editr_core::statement::bare(line);
        let section = doc.topic(&heading(classify(&text, preference)));
        let line = if line.trim_start().starts_with("- ") || line.trim_start().starts_with("* ") {
            line.trim().to_owned()
        } else {
            format!("- {}", line.trim())
        };
        doc.append(Some(section), line);
    }
    moved.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classifies_by_keywords() {
        for (text, key) in [
            ("Has a younger brother who studies law.", "family"),
            ("Accepted an MSc offer at Northgate.", "education"),
            ("Works as a data analyst at Lumen.", "work"),
            ("Uses a MacBook Pro with an external monitor.", "devices"),
            ("Plays Pokémon with his team.", "interests"),
            ("Lives in Porto.", "identity"),
            ("Plans to apply for a PhD next year.", "plans"),
            ("Owns a red bicycle.", "other"),
        ] {
            assert_eq!(classify(text, false), key, "{text}");
        }
        assert_eq!(classify("Wants British spelling.", true), "writing");
        assert_eq!(
            classify("Prefers concise answers with bullet points.", true),
            "formatting"
        );
    }
    #[test]
    fn files_a_flat_profile_under_headings() {
        let mut doc = Doc::read(
            "# Core profile\n\n- Lives in Porto. _(chatgpt)_\n- Has a sister, Mira. _(chatgpt)_\n\n## Identity\n\n- Speaks Sinhala.\n",
        )
        .unwrap();
        assert_eq!(file_loose(&mut doc, "profile/core.md"), 2);
        assert_eq!(
            doc.render().unwrap(),
            "# Core profile\n\n## Identity\n\n- Speaks Sinhala.\n- Lives in Porto. _(chatgpt)_\n\n## Relationships\n\n- Has a sister, Mira. _(chatgpt)_\n"
        );
        assert_eq!(file_loose(&mut doc, "projects/x.md"), 0);
    }
}
