//! A question is data, never an approval. Only one top-level fenced block is accepted.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Card {
    questions: Vec<Question>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Question {
    title: String,
    options: Vec<Choice>,
    multiple: bool,
    #[serde(default = "yes")]
    other: bool,
}
fn yes() -> bool {
    true
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Choice {
    label: String,
    detail: String,
    #[serde(default)]
    recommended: bool,
}
fn short(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
}
impl Card {
    pub fn valid(&self) -> bool {
        (1..=4).contains(&self.questions.len())
            && self.questions.iter().all(|q| {
                q.other
                    && short(&q.title, 120)
                    && (2..=4).contains(&q.options.len())
                    && q.options.iter().filter(|o| o.recommended).count() <= 1
                    && q.options
                        .iter()
                        .all(|o| short(&o.label, 60) && short(&o.detail, 180))
                    && q.options
                        .iter()
                        .enumerate()
                        .all(|(i, o)| !q.options[..i].iter().any(|v| v.label == o.label))
            })
    }
}
fn extract(s: &str) -> Option<(String, Card)> {
    if s.len() > 65536 {
        return None;
    }
    let mut outer: Option<(char, usize)> = None;
    let mut offset = 0;
    let mut begin = None;
    let mut result = None;
    for line in s.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let trimmed = line.trim_end();
        let plain = trimmed.trim_start_matches(' ');
        let Some(ch @ ('`' | '~')) = plain.chars().next() else {
            continue;
        };
        let n = plain.chars().take_while(|c| *c == ch).count();
        if n < 3 {
            continue;
        }
        if let Some((a, b)) = begin {
            if trimmed == "```" {
                let raw: &str = &s[b..start];
                if raw.len() > 12288 {
                    return None;
                }
                let card: Card = serde_json::from_str(raw).ok()?;
                if !card.valid() {
                    return None;
                }
                result = Some((
                    format!("{}{}", &s[..a], &s[offset..]).trim().to_owned(),
                    card,
                ));
                begin = None;
            }
            continue;
        }
        if let Some((symbol, len)) = outer {
            if ch == symbol && n >= len && n == plain.len() {
                outer = None
            }
        } else if trimmed == "```editr-question" {
            if result.is_some() {
                return None;
            }
            begin = Some((start, offset));
        } else {
            outer = Some((ch, n))
        }
    }
    if begin.is_some() { None } else { result }
}
pub fn parse(text: &str) -> Value {
    match extract(text) {
        Some((text, question)) => json!({"text":text,"question":question}),
        None => json!({"text":text}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Value {
        json!({"questions":[{"title":"Where?","multiple":false,"options":[{"label":"Home","detail":"Stay in","recommended":true},{"label":"Away","detail":"Go out"}]}]})
    }
    fn block(v: &Value) -> String {
        format!("Before\n```editr-question\n{v}\n```\nAfter")
    }
    #[test]
    fn valid_question() {
        let parsed = parse(&block(&sample()));
        assert_eq!(parsed["text"], "Before\nAfter");
        assert_eq!(parsed["question"]["questions"][0]["other"], true);
    }
    #[test]
    fn all_or_nothing() {
        let mut cases = vec![];
        for (key, val) in [
            ("title", json!("x".repeat(121))),
            ("multiple", Value::Null),
            ("extra", json!(1)),
            (
                "options",
                json!(vec![sample()["questions"][0]["options"][0].clone(); 5]),
            ),
        ] {
            let mut v = sample();
            v["questions"][0][key] = val;
            cases.push(block(&v))
        }
        let mut v = sample();
        v["questions"][0]["options"][1]
            .as_object_mut()
            .unwrap()
            .remove("detail");
        cases.push(block(&v));
        let b = block(&sample());
        cases.extend([
            format!("{b}\n{b}"),
            format!("````markdown\n{b}\n````"),
            format!("~~~\n{b}\n~~~"),
            "```editr-question\n{}\n```".into(),
        ]);
        for s in cases {
            assert_eq!(parse(&s), json!({"text":s}));
        }
    }
}
