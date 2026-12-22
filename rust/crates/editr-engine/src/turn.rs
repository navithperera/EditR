//! Stateless operations on a turn. No vault access or provider history.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn clip(s: &str, limit: usize) -> String {
    if s.len() <= limit {
        return s.to_owned();
    }
    let mut n = limit.saturating_sub(3);
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    format!("{}…", &s[..n])
}

pub fn handoff(input: &str) -> Result<Value> {
    let packet: Value = serde_json::from_str(input)?;
    let posts = packet["posts"].as_array().context("No chat")?;
    ensure!(
        !posts.is_empty() && posts.len() <= 5000,
        "Choose a chat with messages"
    );
    let budget = match packet["target"].as_str().unwrap_or("") {
        "apple" => 3200,
        t if t.starts_with("lmstudio:") => 8000,
        _ => 16000,
    };
    let mut files = BTreeSet::new();
    let mut decisions = Vec::new();
    let mut request = None;
    let mut lines = Vec::new();
    for p in posts {
        let msg = p["message"].as_str().context("Missing message")?;
        let from = p["sender"].as_str().context("Missing sender")?;
        let owner = p["kind"] == "owner";
        if owner && request.is_none() {
            request = Some(msg);
        }
        if owner || from == "Computer Use" || p["action"] == true {
            decisions.push(clip(&format!("{from}: {msg}"), 360));
        }
        for a in p["attachments"].as_array().into_iter().flatten() {
            if let Some(name) = a["name"].as_str() {
                files.insert(name);
            }
        }
        lines.push(format!("{from}: {msg}"));
    }
    let all = lines.join("\n");
    let files = files.into_iter().collect::<Vec<_>>().join(", ");
    let full = format!("{all}\nFiles: {files}");
    if full.len() <= budget {
        return Ok(json!({"text":full,"budget":budget}));
    }
    // Quote the owner's decisions verbatim instead of inventing a summary.
    let mut selected = decisions.iter().rev().take(5).collect::<Vec<_>>();
    selected.reverse();
    let excerpts = selected
        .into_iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    let header = format!(
        "Original request\n{}\nFiles\n{}\nOwner and action excerpts\n{}\nRecent messages\n",
        clip(request.unwrap_or(""), budget / 4),
        clip(&files, budget / 8),
        clip(&excerpts, budget / 4)
    );
    let mut left = budget - header.len();
    let mut tail = Vec::new();
    for line in lines.iter().rev() {
        if left < 10 {
            break;
        }
        let part = clip(line, left - 1);
        left -= part.len() + 1;
        tail.push(part);
    }
    tail.reverse();
    Ok(json!({"text":header+&tail.join("\n"),"budget":budget}))
}

// USD per million text tokens, checked 2026-12-19 against the providers'
// standard API pricing pages. Never substitute a nearby model for an unknown one.
fn price(model: &str, input: u64, cached: u64, output: u64) -> Option<f64> {
    let (i, c, o) = match model {
        "claude-sonnet-4-6" | "claude-sonnet-4-5" => (3., 0.30, 15.),
        "claude-opus-4-6" | "claude-opus-4-5" => (5., 0.50, 25.),
        "claude-haiku-4-5" => (1., 0.10, 5.),
        "gpt-5.4" if input < 272000 => (2.50, 0.25, 15.),
        "gemini-2.5-flash-lite" => (0.10, 0.01, 0.40),
        _ => return None,
    };
    Some(
        (input.saturating_sub(cached) as f64 * i + cached as f64 * c + output as f64 * o)
            / 1_000_000.,
    )
}

fn count(v: &Value, keys: &[&str]) -> u64 {
    keys.iter().find_map(|k| v[*k].as_u64()).unwrap_or(0)
}
// Only provider events can create a helper. A code sample or a quoted tool
// call in a reply is ordinary prose. Never expose arbitrary tool arguments.
fn helpers(events: &[Value], provider: &str) -> Vec<Value> {
    let mut rows: Vec<Value> = Vec::new();
    for event in events {
        let t = event["type"].as_str().unwrap_or("");
        let parent = event["parent_tool_use_id"].as_str();
        if provider == "claude" && matches!(t, "assistant" | "user") {
            for block in event["message"]["content"].as_array().into_iter().flatten() {
                if t == "assistant"
                    && block["type"] == "tool_use"
                    && matches!(block["name"].as_str(), Some("Agent" | "Task" | "Skill"))
                {
                    let Some(id) = block["id"]
                        .as_str()
                        .filter(|id| !id.is_empty() && id.len() <= 120)
                    else {
                        continue;
                    };
                    if rows.len() >= 32 || rows.iter().any(|r| r["id"] == id) {
                        continue;
                    }
                    let parent = parent.filter(|p| rows.iter().any(|r| r["id"] == *p));
                    let input = &block["input"];
                    let title = input["description"]
                        .as_str()
                        .or_else(|| input["skill"].as_str())
                        .unwrap_or("Helper");
                    rows.push(json!({"id":id,"parent":parent,"task":clip(title,160),"status":"Started","detail":""}));
                } else if t == "assistant" && block["type"] == "text" {
                    if let Some(parent) = parent
                        && let Some(row) = rows.iter_mut().find(|r| r["id"] == parent)
                    {
                        row["detail"] = json!(clip(block["text"].as_str().unwrap_or(""), 4096));
                    }
                } else if t == "user"
                    && block["type"] == "tool_result"
                    && let Some(row) = rows.iter_mut().find(|r| r["id"] == block["tool_use_id"])
                {
                    row["status"] = json!(if block["is_error"] == true {
                        "Failed"
                    } else {
                        "Finished"
                    });
                    // A result is plain text or a list of blocks, of which only text is shown.
                    let text = match &block["content"] {
                        Value::Array(parts) => parts
                            .iter()
                            .filter(|p| p["type"] == "text")
                            .filter_map(|p| p["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n"),
                        other => other.as_str().unwrap_or("").to_owned(),
                    };
                    if !text.is_empty() {
                        row["detail"] = json!(clip(&text, 4096));
                    }
                }
            }
        }
        if provider == "codex" && matches!(t, "item.started" | "item.completed") {
            let item = &event["item"];
            if item["type"] != "collab_tool_call" {
                continue;
            }
            for id in item["receiver_thread_ids"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|s| !s.is_empty() && s.len() <= 120)
                .take(32)
            {
                if item["tool"] == "spawn_agent"
                    && rows.len() < 32
                    && !rows.iter().any(|r| r["id"] == id)
                {
                    rows.push(json!({"id":id,"task":clip(item["prompt"].as_str().unwrap_or("Helper"),160),"status":"Started","detail":""}));
                }
                if let Some(row) = rows.iter_mut().find(|r| r["id"] == id) {
                    let state = &item["agents_states"][id];
                    if let Some(status) = state["status"].as_str() {
                        row["status"] = json!(clip(status, 30));
                    }
                    if let Some(msg) = state["message"].as_str() {
                        row["detail"] = json!(clip(msg, 4096));
                    }
                }
            }
        }
    }
    rows
}
#[test]
fn assistant_events_only() {
    let claude = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Agent","id":"one","input":{"description":"Compare dates","secret":"hidden"}}]}}
{"type":"assistant","parent_tool_use_id":"one","message":{"content":[{"type":"tool_use","name":"Task","id":"two","input":{"description":"Check dates"}}]}}
{"type":"assistant","parent_tool_use_id":"two","message":{"content":[{"type":"text","text":"July"}]}}
{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"one","is_error":true}]}}"#;
    let rows = &usage(claude, "claude", "")["helpers"];
    assert!(!rows.to_string().contains("hidden"));
    assert_eq!(rows[0]["status"], "Failed");
    assert_eq!(rows[1]["parent"], "one");
    assert_eq!(rows[1]["detail"], "July");
    assert_eq!(usage(claude, "gemini", "")["helpers"], json!([]));
    let blocks = claude.replace(
        r#""is_error":true"#,
        r#""content":[{"type":"text","text":"Two dates"},{"type":"image"},{"type":"text","text":"differ"}]"#,
    );
    let row = &usage(&blocks, "claude", "")["helpers"][0];
    assert_eq!(row["detail"], "Two dates\ndiffer");
    assert_eq!(row["status"], "Finished");
    let codex = r#"{"type":"item.completed","item":{"type":"collab_tool_call","tool":"spawn_agent","receiver_thread_ids":["id"],"agents_states":{"id":{"status":"completed","message":"Okay"}}}}"#;
    assert_eq!(usage(codex, "codex", "")["helpers"][0]["detail"], "Okay");
}

pub fn usage(raw: &str, provider: &str, model: &str) -> Value {
    let one = serde_json::from_str::<Value>(raw).ok();
    let events = if let Some(one) = one {
        vec![one]
    } else {
        raw.lines()
            .filter_map(|s| serde_json::from_str(s).ok())
            .collect()
    };
    let mut last = json!(null);
    let agents = helpers(&events, provider);
    for e in events {
        let t = e["type"].as_str().unwrap_or("");
        if !t.is_empty() && !matches!(t, "result" | "turn.completed" | "response.completed") {
            continue;
        }
        let mut u = &e["usage"];
        if !u.is_object() {
            u = &e["usageMetadata"]
        }
        if !u.is_object() {
            u = &e["response"]["usage"]
        }
        if !u.is_object() {
            u = &e
        }
        let cached = count(
            u,
            &[
                "cache_read_input_tokens",
                "cached_input_tokens",
                "cachedContentTokenCount",
            ],
        )
        .max(count(&u["prompt_tokens_details"], &["cached_tokens"]))
        .max(count(&u["input_tokens_details"], &["cached_tokens"]));
        let mut input = count(
            u,
            &[
                "input_tokens",
                "prompt_tokens",
                "promptTokenCount",
                "prompt_eval_count",
            ],
        );
        if provider == "claude" {
            input = input
                .saturating_add(cached)
                .saturating_add(count(u, &["cache_creation_input_tokens"]));
        }
        let output = count(
            u,
            &[
                "output_tokens",
                "completion_tokens",
                "candidatesTokenCount",
                "eval_count",
            ],
        )
        .saturating_add(count(u, &["thoughtsTokenCount"]));
        // Ignore impossible provider totals before combining counters or bridging to Swift Int.
        if input.max(output).max(cached) > 1_000_000_000 {
            continue;
        }
        let model = e["model"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(model);
        let reported = e["total_cost_usd"]
            .as_f64()
            .filter(|v| *v >= 0. && *v < 1e6);
        if input + output + cached == 0 && reported.is_none() {
            continue;
        }
        let cost = reported.or_else(|| price(model, input, cached, output));
        last = json!({"model":model,"provider":provider,"input":input,"output":output,"cached":cached,"usd":cost});
    }
    json!({"usage":last,"helpers":agents})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_counters_do_not_replace_real_usage() {
        for key in [
            "input_tokens",
            "cache_read_input_tokens",
            "thoughtsTokenCount",
        ] {
            let invalid = json!({"usage":{(key):u64::MAX,"output_tokens":2}});
            let raw = format!("{}\n{}", json!({"usage":{"input_tokens":6}}), invalid);
            assert_eq!(usage(&raw, "claude", "test")["usage"]["input"], 6);
        }
    }
    #[test]
    fn packet_keeps_original_and_recent_and_never_private_drafts() {
        let mut posts = vec![
            json!({"sender":"You","message":"Plan a walk","original":"private draft","kind":"owner","attachments":[{"name":"map.pdf"}]}),
        ];
        let packet = |posts: &[Value]| {
            handoff(&json!({"target":"apple","posts":posts}).to_string()).unwrap()["text"]
                .as_str()
                .unwrap()
                .to_string()
        };
        assert!(!packet(&posts).contains("private draft"));
        posts.push(json!({"sender":"AI","message":"🌳".repeat(9000)}));
        posts.push(json!({"sender":"Computer Use","message":"Saved map"}));
        posts.push(json!({"sender":"You","message":"Take the ferry","kind":"owner"}));
        let text = packet(&posts);
        assert!(text.len() <= 3200);
        for s in ["Plan a walk", "map.pdf", "Saved map", "Take the ferry"] {
            assert!(text.contains(s))
        }
    }
    #[test]
    fn stats_from_provider_events() {
        for (provider, raw) in [
            (
                "claude",
                r#"{"type":"result","total_cost_usd":0.9,"usage":{"input_tokens":7,"cache_read_input_tokens":3,"output_tokens":2}}"#,
            ),
            (
                "codex",
                r#"{"type":"turn.started"}
{"type":"turn.completed","usage":{"input_tokens":10,"cached_input_tokens":3,"output_tokens":2}}"#,
            ),
            (
                "gemini",
                r#"{"usageMetadata":{"promptTokenCount":10,"cachedContentTokenCount":3,"candidatesTokenCount":2}}"#,
            ),
            (
                "lmstudio",
                r#"{"usage":{"prompt_tokens":10,"completion_tokens":2,"prompt_tokens_details":{"cached_tokens":3}}}"#,
            ),
            ("ollama", r#"{"prompt_eval_count":10,"eval_count":2}"#),
        ] {
            let u = &usage(raw, provider, "unknown")["usage"];
            assert_eq!(u["input"], 10);
            assert_eq!(u["output"], 2);
            if provider != "ollama" {
                assert_eq!(u["cached"], 3);
            }
            if provider == "claude" {
                assert_eq!(u["usd"], 0.9)
            } else {
                assert!(u["usd"].is_null())
            }
        }
        assert_eq!(price("gpt-5.4", 1000, 0, 0), Some(0.0025));
        assert!(usage("bad", "codex", "")["usage"].is_null());
    }
}
