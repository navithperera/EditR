//! A stand-in for Claude Code, Codex and Antigravity's `agy` in tests, so they run with no AI app
//! installed and use nobody's usage. Copied into a test's folder as `claude.exe`, `codex.exe` or
//! `agy.exe`, it answers as that app's command line does, and records each call in `calls.jsonl`
//! beside itself.
//!
//! What it answers depends on the prompt: `ANSWER:<text>` answers with that text, `FAIL-NOW`
//! fails as an app that isn't signed in, `SLOW-NOW` starts a child and waits (for timeout tests),
//! the MixR council's prompts get a draft, a review or a final answer, and Reorganize and DreamR
//! get the first note they show back with a line added.
use serde_json::json;
use std::io::{Read, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap().to_path_buf();
    if args.get(1).map(String::as_str) == Some("--grandchild") {
        // A child of the stand-in, as `node` starts the real Codex: it should stop with its parent.
        std::fs::write(dir.join("grandchild.pid"), std::process::id().to_string()).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(120));
        return;
    }
    let kind = exe.file_stem().unwrap().to_string_lossy().to_lowercase();
    if !["claude", "codex", "agy"].contains(&kind.as_str()) {
        // Run under its own name, as `cargo test --example fake_ai` does: nothing to do.
        return;
    }
    let args = &args[1..];
    let mut stdin = String::new();
    let _ = std::io::stdin().read_to_string(&mut stdin);
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let prompt = match kind.as_str() {
        "agy" => {
            let p = flag("-p").unwrap_or_default();
            if p.ends_with("standard input.") {
                format!("{p}\n{stdin}")
            } else {
                p
            }
        }
        _ => stdin.clone(),
    };
    let mut log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("calls.jsonl"))
        .unwrap();
    let cwd = std::env::current_dir().unwrap();
    let entries = std::fs::read_dir(&cwd).map(|d| d.count()).unwrap_or(0);
    writeln!(
        log,
        "{}",
        json!({"kind": kind, "args": args, "stdin": stdin, "cwd": cwd, "cwd_entries": entries,
               "direct": std::env::var("EDITR_USR_MODE").ok(),
               "has_port": std::env::var_os("EDITR_USR_PORT").is_some(),
               "explaining": std::env::var("EDITR_EXPLAINING").ok()})
    )
    .unwrap();

    if kind == "agy" && args.first().is_some_and(|a| a == "mcp") {
        let file = dir.join("registered-server");
        match args.get(1).map(String::as_str) {
            Some("list") => print!("{}", std::fs::read_to_string(file).unwrap_or_default()),
            Some("add") => {
                std::fs::write(file, args[2..].join(" ")).unwrap();
                println!("Added");
            }
            _ => std::process::exit(2),
        }
        return;
    }
    if kind == "codex" && args.first().map(String::as_str) == Some("debug") {
        println!(
            "{}",
            json!({"models": [
                {"slug": "gpt-test", "display_name": "GPT Test", "visibility": "list",
                 "supported_reasoning_levels": [{"effort": "low"}, {"effort": "medium"}, {"effort": "high"}]},
                {"slug": "hidden", "visibility": "hide"}]})
        );
        return;
    }
    if kind == "agy" && args.first().map(String::as_str) == Some("models") {
        println!("gemini-test-high\tGemini Test (High)\ngemini-test-low\tGemini Test (Low)");
        return;
    }
    if prompt.contains("FAIL-NOW") {
        eprintln!("Error: not signed in");
        std::process::exit(1);
    }
    if prompt.contains("SLOW-NOW") {
        // Waits for the child, which waits two minutes: a run stopped early ends both.
        let mut child = std::process::Command::new(&exe)
            .arg("--grandchild")
            .spawn()
            .unwrap();
        let _ = child.wait();
        return;
    }
    let name = match kind.as_str() {
        "claude" => "Claude",
        "codex" => "Codex",
        _ => "Gemini",
    };
    let answer = if let Some(i) = prompt.find("ANSWER:") {
        prompt[i + 7..]
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_owned()
    } else if let Some(notes) = prompt
        .find("\nThe notes:\n")
        .or_else(|| prompt.find("\nThe notes to improve now:\n"))
        .map(|i| &prompt[i..])
    {
        // Reorganize and DreamR: tidy the first note shown, adding one line.
        let first = notes.split("=== ").nth(1).unwrap_or("");
        let (path, raw) = first.split_once(" ===\n").unwrap_or(("", ""));
        let raw = raw.split("\n\n=== ").next().unwrap_or("").trim_end();
        json!({
            "summary": format!("{name} tidied {path}."),
            "notes": [{"path": path, "content": format!("{raw}\n- Tidied by {name}.\n")}],
        })
        .to_string()
    } else if prompt.contains("end with one line of JSON") {
        format!(
            "{name} would add a source.\n{{\"score\": 4, \"challenge\": false, \"ready\": true}}"
        )
    } else if prompt.contains("Write a first draft") || prompt.contains("improved draft") {
        format!("{name}'s draft.\nASKS: check the facts")
    } else if prompt.contains("Write the final answer") {
        "The council's final answer.".to_owned()
    } else {
        let last = prompt
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        format!(
            "{name} heard: {}",
            last.chars().take(80).collect::<String>()
        )
    };
    match kind.as_str() {
        "codex" => {
            if let Some(path) = flag("-o") {
                std::fs::write(path, &answer).unwrap();
            }
            if args.iter().any(|a| a == "--json") {
                println!(
                    "{}",
                    json!({"type": "thread.started", "thread_id": "thread-test"})
                );
            }
        }
        "agy" if flag("--output-format").as_deref() == Some("json") => {
            println!(
                "{}",
                json!({"status": "SUCCESS", "response": answer, "conversation_id": "conversation-test"})
            );
        }
        _ => println!("{answer}"),
    }
}
