//! Parse the complete plan before the first approval. Never interpret a model
//! reply as code, or turn an unknown verb into a click.
use super::guard::Action;
use regex::Regex;
use serde::Serialize;
use serde_json::json;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub(super) enum Step {
    Open(String),
    Click(String, String, u8),
    Type(String),
    Keys(Vec<String>),
    Scroll(i32, String),
    Until(i32, String),
    Wait(u64),
    WaitFor(String),
    Visit(String),
    Search(String),
    Close(String),
    Quit(String),
    Refresh,
    Back,
    Forward,
}
#[derive(Debug, Serialize)]
pub(crate) struct Plan {
    pub(super) steps: Vec<Step>,
    pub(super) done: String,
}
const BAD: &str = "Couldn’t safely interpret the task. Give one explicit action per line and put typed text in quotes.";
pub(super) const OUTSIDE: &str =
    "Only actions in the open Notepad editor are available. No steps were run.";
static MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\s*(?:(?:step\s*)?\d+\s*[.):]|[-*•–])\s*").unwrap());
static PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:(?:please|(?:can|could|would)\s+you|now|and|then)\s+)+").unwrap()
});
static VERB: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:click|double[- ]click|right[- ]click|type|write|enter|press|hit|scroll|open|launch|start|select|choose|tap|wait|go|visit|navigate|switch|search|refresh|reload|close|quit|undo|redo|copy|paste|please|do not|never|if|don't)\b").unwrap()
});
static CONDITIONAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:unless|if|otherwise|except|never|do not|don['’]t|or|instead|maybe)\b")
        .unwrap()
});
static WAIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d+(?:\.\d+)?)\s*(?:s|seconds?)?$").unwrap());

fn split(line: &str) -> Result<Vec<&str>, &'static str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut quote = None;
    for (i, c) in line.char_indices() {
        if i < start {
            continue;
        }
        let rest = &line[i + c.len_utf8()..];
        if let Some(end) = quote {
            if c == end && !(matches!(c, '\'' | '’') && rest.starts_with(char::is_alphabetic)) {
                quote = None
            }
            continue;
        }
        if !line[..i].ends_with(char::is_alphabetic) {
            quote = match c {
                '"' | '\'' => Some(c),
                '“' => Some('”'),
                '‘' => Some('’'),
                _ => None,
            };
            if quote.is_some() {
                continue;
            }
        }
        if !matches!(c, ';' | ',' | '.' | ' ' | '\t')
            || (c == '.' && !rest.starts_with(char::is_whitespace))
        {
            continue;
        }
        let mut tail = rest.trim_start();
        let lower = tail.to_ascii_lowercase();
        let conjunction = lower.starts_with("and ");
        if conjunction {
            tail = tail[4..].trim_start()
        }
        let lower = tail.to_ascii_lowercase();
        let transition = ["then", "after that", "next", "finally"].iter().find(|v| {
            lower
                .strip_prefix(**v)
                .is_some_and(|s| s.starts_with([' ', ',']))
        });
        if let Some(word) = transition {
            if !matches!(c, ',' | '.' | ';') && *word != "then" {
                continue;
            }
            tail = tail[word.len()..].trim_start_matches([',', ' ']);
        } else if c != ';' && (!(conjunction || matches!(c, ',' | '.')) || !VERB.is_match(tail)) {
            continue;
        }
        let part = line[start..i].trim();
        if part.is_empty() || tail.is_empty() {
            return Err(BAD);
        }
        parts.push(part);
        start = line.len() - tail.len();
    }
    if quote.is_some() {
        return Err(BAD);
    }
    parts.push(line[start..].trim());
    Ok(parts)
}
fn label(s: &str) -> String {
    s.trim()
        .trim_matches(['"', '“', '”', '‘', '’', '\''])
        .to_owned()
}
fn parse(line: &str, out: &mut Vec<Step>) -> Result<(), &'static str> {
    let line = PREFIX.replace(line, "");
    let lower = line.to_ascii_lowercase();
    for prefix in ["type ", "write ", "enter text ", "enter "] {
        if lower.starts_with(prefix) {
            let rest = line[prefix.len()..].trim_start();
            let mut text = rest;
            if let Some(c) = rest
                .chars()
                .next()
                .filter(|c| matches!(c, '"' | '“' | '‘' | '\''))
            {
                let end = match c {
                    '“' => '”',
                    '‘' => '’',
                    _ => c,
                };
                let (literal, after) = rest[c.len_utf8()..].rsplit_once(end).ok_or(BAD)?;
                if literal.contains(end) && end != '\'' {
                    return Err(BAD);
                }
                text = literal;
                let suffix = after.trim().trim_end_matches(['.', '?', '!']);
                if !suffix.is_empty() {
                    let field = suffix
                        .strip_prefix("in ")
                        .or_else(|| suffix.strip_prefix("into "))
                        .ok_or(BAD)?;
                    if CONDITIONAL.is_match(field) {
                        return Err(BAD);
                    }
                    out.push(Step::Click(label(field), "left".into(), 1));
                }
            } else if prefix == "enter "
                || CONDITIONAL.is_match(rest)
                || rest.contains(['"', '“', '”'])
            {
                return Err(BAD);
            }
            out.push(Step::Type(text.into()));
            return Ok(());
        }
    }
    if CONDITIONAL.is_match(&line) {
        return Err(BAD);
    }
    let line = line.trim_end_matches(['.', '?', '!']).trim_end();
    let line = if line.to_ascii_lowercase().ends_with(" please") {
        line[..line.len() - 7].trim_end_matches(',')
    } else {
        line
    };
    let lower = line.to_ascii_lowercase();
    let after = |prefix: &str| {
        lower
            .starts_with(prefix)
            .then(|| line[prefix.len()..].trim())
            .filter(|s| !s.is_empty())
    };
    let app = |name: &str| {
        let t = name.trim();
        let t = t.strip_prefix("the ").unwrap_or(t);
        label(t.strip_suffix(" app").unwrap_or(t))
    };
    for (verb, button, count) in [
        ("double-click ", "left", 2),
        ("double click ", "left", 2),
        ("right-click ", "right", 1),
        ("right click ", "right", 1),
        ("click ", "left", 1),
        ("tap ", "left", 1),
        ("choose ", "left", 1),
    ] {
        if let Some(t) = after(verb) {
            let t = label(t.strip_prefix("on ").unwrap_or(t));
            if t.is_empty() {
                return Err(BAD);
            }
            out.push(Step::Click(t, button.into(), count));
            return Ok(());
        }
    }
    let step = if let Some(name) = ["open ", "launch ", "start ", "switch to "]
        .iter()
        .find_map(|s| after(s))
    {
        if name.contains('.') && !name.contains(' ') {
            Step::Visit(name.into())
        } else {
            Step::Open(app(name))
        }
    } else if let Some(url) = ["visit ", "navigate to ", "go to "]
        .iter()
        .find_map(|s| after(s))
    {
        Step::Visit(url.into())
    } else if let Some(query) = after("search for ").or_else(|| after("search ")) {
        Step::Search(label(query))
    } else if let Some(target) = after("wait until ").or_else(|| after("wait for ")) {
        Step::WaitFor(label(target))
    } else if let Some(rest) = after("wait ") {
        let cap = WAIT.captures(rest).ok_or(BAD)?;
        let n = cap[1].parse::<f64>().map_err(|_| BAD)?;
        if n > 30. {
            return Err(BAD);
        }
        Step::Wait((n.max(0.2) * 1000.) as u64)
    } else if lower == "scroll" || lower.starts_with("scroll ") {
        let s = lower[6..].trim();
        let (direction, s) = if s == "up" || s.starts_with("up ") {
            (-3, s[2..].trim())
        } else {
            (3, s.strip_prefix("down").unwrap_or(s).trim())
        };
        match s {
            "to top" | "to the top" | "top" => Step::Keys(vec!["ctrl".into(), "home".into()]),
            "to bottom" | "to the bottom" | "bottom" => {
                Step::Keys(vec!["ctrl".into(), "end".into()])
            }
            "" => Step::Scroll(direction, String::new()),
            _ if s.starts_with("until ") => Step::Until(direction, label(&s[6..])),
            _ if s.starts_with("in ") => Step::Scroll(direction, label(&s[3..])),
            _ => return Err(BAD),
        }
    } else if let Some(keys) = after("press ").or_else(|| after("hit ")) {
        Step::Keys(
            keys.to_ascii_lowercase()
                .split('+')
                .map(|s| s.trim().to_owned())
                .collect(),
        )
    } else if let Some(name) = after("close ") {
        Step::Close(app(name))
    } else if let Some(name) = after("quit ") {
        Step::Quit(app(name))
    } else {
        match lower.as_str() {
            "wait" => Step::Wait(1000),
            "select all" | "copy" | "paste" | "undo" | "redo" => Step::Keys(vec![
                "ctrl".into(),
                match lower.as_str() {
                    "select all" => "a",
                    "copy" => "c",
                    "paste" => "v",
                    "undo" => "z",
                    _ => "y",
                }
                .into(),
            ]),
            "return" | "enter" | "backspace" | "delete" | "escape" => Step::Keys(vec![lower]),
            "refresh" | "reload" => Step::Refresh,
            "back" | "go back" => Step::Back,
            "forward" | "go forward" => Step::Forward,
            "close" => Step::Close(String::new()),
            "quit" => Step::Quit(String::new()),
            _ => return Err(BAD),
        }
    };
    out.push(step);
    Ok(())
}
impl Plan {
    pub(super) fn read(task: &str) -> Result<Self, &'static str> {
        if task.len() > 8000 {
            return Err(BAD);
        }
        let mut steps = vec![];
        let mut done = String::new();
        for line in task.lines().map(str::trim).filter(|s| !s.is_empty()) {
            let line = MARKER.replace(line, "");
            let key = line.to_ascii_lowercase();
            if [
                "goal:",
                "task:",
                "avoid:",
                "notes:",
                "context:",
                "expected:",
                "result:",
                "constraints:",
            ]
            .iter()
            .any(|s| key.starts_with(s))
            {
                continue;
            }
            if key.starts_with("done when:") || key.starts_with("done when ") {
                done = line[9..].trim_start_matches([' ', ':']).into();
                continue;
            }
            for part in split(&line)? {
                parse(part, &mut steps)?
            }
        }
        if steps.is_empty()
            || steps.len() > 50
            || steps.windows(3).any(|w| {
                w[0] == w[1]
                    && w[1] == w[2]
                    && !matches!(w[0], Step::Scroll(..) | Step::WaitFor(_) | Step::Until(..))
            })
        {
            return Err(BAD);
        }
        Ok(Self { steps, done })
    }
    pub(super) fn validate(&self) -> Result<(), &'static str> {
        for step in &self.steps {
            match step {
                Step::Open(name) if name.eq_ignore_ascii_case("notepad") => (),
                Step::Click(..)
                | Step::Wait(_)
                | Step::WaitFor(_)
                | Step::Scroll(..)
                | Step::Until(..) => (),
                Step::Keys(keys) => {
                    Action::parse("key", &json!({"keys":keys}), 1, 1).map_err(|_| OUTSIDE)?;
                }
                Step::Type(text) => {
                    Action::parse("type_text", &json!({"text":text}), 1, 1).map_err(|_| BAD)?;
                }
                _ => return Err(OUTSIDE),
            }
        }
        Ok(())
    }
}
#[tauri::command]
pub(crate) fn local_plan(task: String) -> Result<Plan, &'static str> {
    let plan = Plan::read(&task)?;
    plan.validate()?;
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_tasks_are_preserved() {
        let p=local_plan("Goal: test\n1. Open the Notepad app.\nStep 2: Type “Hello, then click. And press!” and press Return.\nDone when: two lines".into()).unwrap();
        assert_eq!(
            p.steps,
            vec![
                Step::Open("Notepad".into()),
                Step::Type("Hello, then click. And press!".into()),
                Step::Keys(vec!["return".into()])
            ]
        );
        assert_eq!(p.done, "two lines");
        assert_eq!(
            Plan::read("Please open the Notes app. Then visit x.com, scroll up")
                .unwrap()
                .steps,
            vec![
                Step::Open("Notes".into()),
                Step::Visit("x.com".into()),
                Step::Scroll(-3, String::new())
            ]
        );
        assert_eq!(
            Plan::read("Can you scroll down please?").unwrap().steps,
            vec![Step::Scroll(3, String::new())]
        );
        assert_eq!(
            Plan::read("Type a@b.com, then type 'don't stop!'")
                .unwrap()
                .steps,
            vec![
                Step::Type("a@b.com".into()),
                Step::Type("don't stop!".into())
            ]
        );
        assert_eq!(
            Plan::read("Enter “Click” in the Name field")
                .unwrap()
                .steps
                .len(),
            2
        );
    }
    #[test]
    fn fail_before_any_input() {
        for task in [
            "click A or B",
            "do not click A",
            "type hello and then quit Notepad",
            "type ok, then press Win+r",
            "wait 31 seconds",
            "type \"unclosed",
            "click A if available",
            "type x; type x; type x",
            "launch cmd",
            "paste",
            "click A; delete; unknown",
            "type ok; open Settings",
            "press alt+f4",
        ] {
            assert!(local_plan(task.into()).is_err(), "{task}");
        }
        assert!(local_plan("scroll\n".repeat(51)).is_err());
        assert!(local_plan("scroll\n".repeat(50)).is_ok());
    }
}
