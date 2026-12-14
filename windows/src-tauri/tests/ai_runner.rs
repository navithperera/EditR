//! The AI runner against stand-ins for Claude Code, Codex and `agy` (examples/fake_ai.rs), and a
//! stand-in LM Studio server: no AI app, account or usage needed.
mod common;

use common::stand_ins;
use editr_app::ai::lmstudio;
use editr_app::ai::tools::{self, Ask, Kind, Tool};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn calls(dir: &Path) -> Vec<Value> {
    std::fs::read_to_string(dir.join("calls.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn tool(tools: &[Tool], kind: Kind) -> &Tool {
    tools.iter().find(|t| t.kind == kind).unwrap()
}

fn args(call: &Value) -> Vec<String> {
    call["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_code_runs_with_no_tools_and_the_prompt_on_stdin() {
    let (dir, tools) = stand_ins();
    let claude = tool(&tools, Kind::Claude);
    let options = Ask {
        model: "sonnet".into(),
        effort: "high".into(),
        ..Default::default()
    };
    let answer = tools::ask(claude, "Say hello\nANSWER:Hello there", &options)
        .await
        .unwrap();
    assert_eq!(answer.trim(), "Hello there");
    let call = &calls(dir.path())[0];
    assert_eq!(
        args(call),
        [
            "-p",
            "--tools",
            "",
            "--no-session-persistence",
            "--model",
            "sonnet",
            "--effort",
            "high",
            "--output-format",
            "stream-json",
            "--verbose"
        ]
    );
    assert_eq!(call["stdin"], "Say hello\nANSWER:Hello there");
    assert_eq!(call["explaining"], "1");
    assert_eq!(call["cwd_entries"], 0, "the AI runs in an empty folder");
    let folder = PathBuf::from(call["cwd"].as_str().unwrap());
    assert!(!folder.exists(), "a one-off answer leaves no folder behind");

    // Web search: only the web tools, and the note asking for sources.
    let search = Ask {
        web_search: true,
        ..Default::default()
    };
    tools::ask(claude, "Find it", &search).await.unwrap();
    let call = &calls(dir.path())[1];
    assert_eq!(
        args(call)[..5],
        [
            "-p",
            "--tools",
            tools::SEARCH_TOOLS,
            "--allowedTools",
            tools::SEARCH_TOOLS
        ]
    );
    assert!(
        call["stdin"]
            .as_str()
            .unwrap()
            .ends_with(tools::SEARCH_NOTE)
    );

    // A conversation: a session ID first, then --resume in the same folder.
    let (_, session) = tools::reply(claude, "First", &Ask::default(), true, None)
        .await
        .unwrap();
    let session = session.unwrap();
    assert!(session.folder.is_dir());
    tools::reply(claude, "Second", &Ask::default(), true, Some(&session))
        .await
        .unwrap();
    let all = calls(dir.path());
    assert_eq!(
        args(&all[2])[3..5],
        ["--session-id".to_owned(), session.id.clone()]
    );
    assert_eq!(
        args(&all[3])[3..5],
        ["--resume".to_owned(), session.id.clone()]
    );
    assert_eq!(all[3]["cwd"], all[2]["cwd"]);
    std::fs::remove_dir_all(&session.folder).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn codex_runs_read_only_and_answers_through_its_file() {
    let (dir, tools) = stand_ins();
    let codex = tool(&tools, Kind::Codex);
    let options = Ask {
        model: "gpt-test".into(),
        effort: "medium".into(),
        ..Default::default()
    };
    let answer = tools::ask(codex, "ANSWER:From the file", &options)
        .await
        .unwrap();
    assert_eq!(answer, "From the file");
    let call = &calls(dir.path())[0];
    let a = args(call);
    assert_eq!(
        a[..5],
        [
            "exec",
            "--sandbox",
            "read-only",
            "--skip-git-repo-check",
            "--color"
        ]
    );
    assert!(a.contains(&"--ephemeral".into()));
    assert!(a.contains(&tools::codex_search(false).into()));
    assert!(a.contains(&"model_reasoning_effort=\"medium\"".into()));
    assert_eq!(a.last().unwrap(), "-", "the prompt comes from stdin");

    let (_, session) = tools::reply(codex, "Hi", &Ask::default(), true, None)
        .await
        .unwrap();
    let session = session.unwrap();
    assert_eq!(session.id, "thread-test");
    tools::reply(codex, "Again", &Ask::default(), true, Some(&session))
        .await
        .unwrap();
    let resumed = args(&calls(dir.path())[2]);
    assert_eq!(
        resumed[..4],
        ["exec", "resume", "-c", "sandbox_mode=\"read-only\""]
    );
    assert_eq!(resumed[resumed.len() - 2..], ["thread-test", "-"]);
    std::fs::remove_dir_all(&session.folder).unwrap();

    let models = tools::codex_models(codex).await;
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].efforts, ["low", "medium", "high"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn gemini_runs_sandboxed_and_long_prompts_go_on_stdin() {
    let (dir, tools) = stand_ins();
    let gemini = tool(&tools, Kind::Gemini);
    let answer = tools::ask(gemini, "/help ANSWER:Plain", &Ask::default())
        .await
        .unwrap();
    assert_eq!(answer.trim(), "Plain");
    let a = args(&calls(dir.path())[0]);
    assert_eq!(
        a[..5],
        [
            "--sandbox",
            "--output-format",
            "text",
            "--print-timeout",
            "300s"
        ]
    );
    let p = a.last().unwrap();
    assert!(
        p.starts_with("Answer in plain text"),
        "a prompt never starts with /"
    );
    assert!(p.contains("don't search the web"));

    let long = format!("{}\nANSWER:Long one", "x".repeat(40_000));
    let (text, session) = tools::reply(gemini, &long, &Ask::default(), true, None)
        .await
        .unwrap();
    assert_eq!(text, "Long one");
    let session = session.unwrap();
    assert_eq!(session.id, "conversation-test");
    let call = &calls(dir.path())[1];
    assert!(args(call).last().unwrap().ends_with("standard input."));
    assert!(call["stdin"].as_str().unwrap().len() > 40_000);
    std::fs::remove_dir_all(&session.folder).unwrap();

    let models = tools::gemini_models(gemini).await;
    assert_eq!(models[0].slug, "gemini-test");
    assert_eq!(models[0].efforts, ["low", "high"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn failures_and_timeouts_are_explained_and_stop_everything() {
    let (dir, tools) = stand_ins();
    let claude = tool(&tools, Kind::Claude);
    let error = tools::ask(claude, "FAIL-NOW", &Ask::default())
        .await
        .unwrap_err();
    assert_eq!(
        error,
        "claude.exe isn't signed in (Error: not signed in). Sign in to it again in a terminal, then try again."
    );
    let slow = Ask {
        seconds: 3,
        ..Default::default()
    };
    let error = tools::ask(claude, "SLOW-NOW", &slow).await.unwrap_err();
    assert_eq!(error, "claude.exe took too long and was stopped.");
    // The child it started (as node starts the real app) stopped too.
    let pid: u32 = std::fs::read_to_string(dir.path().join("grandchild.pid"))
        .unwrap()
        .parse()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let list = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .unwrap();
    assert!(
        !String::from_utf8_lossy(&list.stdout).contains("claude.exe"),
        "the grandchild is still running"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn lm_studio_and_ollama_models_and_replies() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            // Read the whole request: its head, then as much body as it announces.
            let mut raw = Vec::new();
            let mut buffer = vec![0u8; 65536];
            loop {
                let n = socket.read(&mut buffer).await.unwrap();
                raw.extend_from_slice(&buffer[..n]);
                if n == 0 {
                    break;
                }
                let text = String::from_utf8_lossy(&raw).into_owned();
                if let Some(end) = text.find("\r\n\r\n") {
                    let length: usize = text[..end]
                        .lines()
                        .find_map(|l| l.strip_prefix("Content-Length: "))
                        .map_or(0, |n| n.trim().parse().unwrap());
                    if raw.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            let request = String::from_utf8_lossy(&raw).into_owned();
            let body = if request.starts_with("GET /v1/models") {
                r#"{"data":[{"id":"qwen-test"},{"id":"nomic-embed-text"}]}"#.to_owned()
            } else {
                assert!(request.contains("\"role\":\"system\""));
                // Ollama's prefix is EditR's own: the server is asked for its own name.
                assert!(request.contains("\"model\":\"qwen-test\""));
                r#"{"choices":[{"message":{"content":"Local hello"}}]}"#.to_owned()
            };
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
        }
    });
    assert_eq!(lmstudio::models(&address).await, ["qwen-test"]);
    assert_eq!(
        lmstudio::chat(&address, "qwen-test", "Be brief", "Hi")
            .await
            .unwrap(),
        "Local hello"
    );
    // The same server as Ollama: its models carry the prefix, and replies come from it.
    let servers = lmstudio::Servers {
        lm_studio: "127.0.0.1:9".into(),
        ollama: address.clone(),
    };
    // Phi-4-mini is listed first when it's downloaded on this PC.
    let models = lmstudio::all_models(&servers).await;
    let ollama: Vec<&String> = models.iter().filter(|m| m.starts_with("ollama:")).collect();
    assert_eq!(ollama, ["ollama:qwen-test"]);
    assert_eq!(models.len(), 1 + usize::from(editr_app::local::available()));
    assert_eq!(
        lmstudio::reply(&servers, "ollama:qwen-test", "Be brief", "Hi")
            .await
            .unwrap(),
        "Local hello"
    );
    let off = lmstudio::Servers {
        lm_studio: "127.0.0.1:9".into(),
        ollama: "127.0.0.1:9".into(),
    };
    assert!(
        lmstudio::reply(&off, "ollama:m", "s", "u")
            .await
            .unwrap_err()
            .contains("Ollama")
    );
    // Nothing listening: no models, and a plain message.
    assert!(lmstudio::models("127.0.0.1:9").await.is_empty());
    assert!(
        lmstudio::chat("127.0.0.1:9", "m", "s", "u")
            .await
            .unwrap_err()
            .contains("local server")
    );
}
