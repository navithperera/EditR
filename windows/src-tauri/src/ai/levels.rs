//! Solo's effort slider, the Windows side of the Mac's `ChatLevels`: each stop is a model with its
//! own effort, lowest first, as set in Settings › Chats (`chatLevels`, at most five), and
//! `chatLevelStart` is where new Solo chats start. Until the owner sets stops, they follow the AIs
//! on this PC: Claude Haiku, Sonnet and Opus with Claude Code, else Codex at three efforts, else
//! Gemini. `chatDefaultMode` is the mode new chats start in, Solo unless changed.
use super::room::Engine;
use super::tools::Kind;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const MAX: usize = 5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    pub kind: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: String,
}

impl Stop {
    fn new(kind: Kind, model: &str, effort: &str) -> Stop {
        Stop {
            kind: kind.key().into(),
            model: model.into(),
            effort: effort.into(),
        }
    }
    /// The chat member for this stop, searching the web as Settings says new AIs do.
    pub fn engine(&self, search: bool) -> Option<Engine> {
        Some(Engine::Command {
            kind: Kind::from_key(&self.kind)?,
            model: self.model.clone(),
            effort: self.effort.clone(),
            search,
        })
    }
    /// Whether a member runs this stop (web search aside).
    pub fn runs(&self, engine: &Engine) -> bool {
        matches!(engine, Engine::Command { kind, model, effort, .. }
            if kind.key() == self.kind && *model == self.model && *effort == self.effort)
    }
}

/// The stops for the AIs on this PC when the owner hasn't set any.
pub fn defaults(kinds: &[Kind], codex_model: &str) -> Vec<Stop> {
    if kinds.contains(&Kind::Claude) {
        return vec![
            Stop::new(Kind::Claude, "haiku", ""),
            Stop::new(Kind::Claude, "sonnet", "medium"),
            Stop::new(Kind::Claude, "opus", "high"),
        ];
    }
    if kinds.contains(&Kind::Codex) {
        return ["low", "medium", "high"]
            .iter()
            .map(|e| Stop::new(Kind::Codex, codex_model, e))
            .collect();
    }
    if kinds.contains(&Kind::Gemini) {
        return vec![Stop::new(Kind::Gemini, "", "high")];
    }
    vec![]
}

/// The stops to use: the owner's (those whose AI is on this PC, at most five), else the defaults.
pub fn stops(settings: &Map<String, Value>, kinds: &[Kind], codex_model: &str) -> Vec<Stop> {
    let saved: Vec<Stop> = settings
        .get("chatLevels")
        .and_then(|v| serde_json::from_value::<Vec<Stop>>(v.clone()).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|s| Kind::from_key(&s.kind).is_some_and(|k| kinds.contains(&k)))
        .take(MAX)
        .collect();
    if saved.is_empty() {
        defaults(kinds, codex_model)
    } else {
        saved
    }
}

/// The stop new Solo chats start on.
pub fn start(settings: &Map<String, Value>, count: usize) -> usize {
    let start = settings
        .get("chatLevelStart")
        .and_then(Value::as_u64)
        .unwrap_or(1) as usize;
    start.min(count.saturating_sub(1))
}

/// The mode new chats start in: "solo", "group" or "council".
pub fn default_mode(settings: &Map<String, Value>) -> &'static str {
    match settings.get("chatDefaultMode").and_then(Value::as_str) {
        Some("group") => "group",
        Some("council") => "council",
        _ => "solo",
    }
}

/// What the slider's stops say: effort words, none promising a fast mode the model may not have.
pub fn word(level: usize, count: usize) -> &'static str {
    let words: &[&str] = match count {
        0 | 1 => return "Only",
        2 => &["Low", "Max"],
        3 => &["Low", "Med", "Max"],
        4 => &["Low", "Med", "High", "Max"],
        _ => &["Min", "Low", "Med", "High", "Max"],
    };
    words[level.min(words.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn settings(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn stops_follow_the_ais_on_this_pc_until_set() {
        let claude = defaults(&[Kind::Codex, Kind::Claude], "gpt-6");
        assert_eq!(
            claude.iter().map(|s| s.model.as_str()).collect::<Vec<_>>(),
            ["haiku", "sonnet", "opus"]
        );
        let codex = defaults(&[Kind::Codex], "gpt-6");
        assert_eq!(
            codex.iter().map(|s| s.effort.as_str()).collect::<Vec<_>>(),
            ["low", "medium", "high"]
        );
        assert_eq!(defaults(&[Kind::Gemini], "")[0].kind, "gemini");
        assert!(defaults(&[], "").is_empty());
        let mine = settings(json!({"chatLevels": [
            {"kind":"gemini","model":"g","effort":"low"}, {"kind":"claude","model":"opus","effort":"max"},
            {"kind":"nope"}, {"kind":"claude","model":"a"}, {"kind":"claude","model":"b"},
            {"kind":"claude","model":"c"}, {"kind":"claude","model":"d"}, {"kind":"claude","model":"e"}
        ]}));
        let set = stops(&mine, &[Kind::Claude], "");
        assert_eq!(set.len(), MAX);
        assert_eq!(set[0], Stop::new(Kind::Claude, "opus", "max"));
        // Damaged settings fall back to the defaults.
        assert_eq!(
            stops(&settings(json!({"chatLevels": 3})), &[Kind::Claude], "").len(),
            3
        );
    }

    #[test]
    fn start_mode_and_words() {
        assert_eq!(start(&Map::new(), 3), 1);
        assert_eq!(start(&settings(json!({"chatLevelStart": 9})), 3), 2);
        assert_eq!(start(&Map::new(), 0), 0);
        assert_eq!(default_mode(&Map::new()), "solo");
        assert_eq!(
            default_mode(&settings(json!({"chatDefaultMode": "council"}))),
            "council"
        );
        assert_eq!(
            default_mode(&settings(json!({"chatDefaultMode": "x"}))),
            "solo"
        );
        assert_eq!(
            (0..5).map(|l| word(l, 5)).collect::<Vec<_>>(),
            ["Min", "Low", "Med", "High", "Max"]
        );
        assert_eq!(word(1, 2), "Max");
        assert_eq!(word(0, 1), "Only");
        let stop = Stop::new(Kind::Claude, "opus", "high");
        let engine = stop.engine(true).unwrap();
        assert!(stop.runs(&engine));
        assert!(!Stop::new(Kind::Claude, "opus", "max").runs(&engine));
    }
}
