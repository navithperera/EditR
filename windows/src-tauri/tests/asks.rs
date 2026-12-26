//! Questions from connected apps end to end: the real `editr-engine mcp` asks the app's question
//! centre over its named pipe. The centre listens on a port of the test's own, so a running EditR
//! is never involved, and the AIs are stand-ins.
mod common;

use common::{engine_path, stand_ins};
use editr_app::ai::asks::{Answer, Center, Choice, Decision, Job, Notice, Runner};
use editr_app::ai::room::Engine;
use editr_app::ai::tools::{self, Kind, Model};
use editr_app::ai::{app, lmstudio, setup};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn choice(id: &str, name: &str, local: bool) -> Choice {
    Choice {
        id: id.into(),
        name: name.into(),
        local,
    }
}

struct Bench {
    center: Arc<Center>,
    port: String,
    runs: Arc<AtomicUsize>,
    allowed: Arc<Mutex<Vec<String>>>,
}

/// A centre whose AI answers with how many bytes it was given.
fn bench(name: &str, on: bool) -> Bench {
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = runs.clone();
    let run: Runner = Arc::new(move |job: Job| {
        counted.fetch_add(1, Ordering::SeqCst);
        Box::pin(async move {
            if job.message.contains("SLOW") {
                tokio::time::sleep(Duration::from_secs(60)).await;
            }
            if job.message.contains("FAIL") {
                return Answer::Err("Claude Code: not signed in".into());
            }
            let who = job.model.unwrap_or_else(|| "auto".into());
            Ok((who, format!("{} bytes", job.message.len())))
        })
    });
    let allowed = Arc::new(Mutex::new(Vec::new()));
    let saved = allowed.clone();
    let center = Center::new(
        tokio::runtime::Handle::current(),
        Arc::new(|| {
            vec![
                choice("claude:opus", "Claude Opus", false),
                choice("lmstudio:qwen", "qwen", true),
            ]
        }),
        run,
        move |notice| {
            if let Notice::Allowed(list) = notice {
                *saved.lock().unwrap() = list;
            }
        },
    );
    let port = format!("com.editr.ask.test.{name}.{}", std::process::id());
    center.configure(&port, on, vec![]);
    Bench {
        center,
        port,
        runs,
        allowed,
    }
}

impl Bench {
    fn send(&self, id: &str, sender: &str, model: Option<&str>, message: &str) -> Value {
        let q = json!({"action": "ask", "id": id, "sender": sender, "model": model, "message": message});
        serde_json::from_slice(&self.center.receive(&serde_json::to_vec(&q).unwrap())).unwrap()
    }
    fn waiting(&self) -> Vec<Value> {
        self.center.view().as_array().unwrap().clone()
    }
    async fn settled(&self, id: &str, sender: &str, model: Option<&str>, message: &str) -> Value {
        for _ in 0..200 {
            let reply = self.send(id, sender, model, message);
            if reply["state"] != "running" {
                return reply;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the question never finished");
    }
}

fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_owner_decides_and_one_id_runs_once() {
    let b = bench("decide", true);
    let one = id();
    let model = Some("claude:opus");
    assert_eq!(
        b.send(&one, "Spectralyzer", model, "Why?")["state"],
        "waiting"
    );
    assert_eq!(
        b.send(&one, "Spectralyzer", model, "Why?")["state"],
        "waiting"
    );
    let shown = b.waiting();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0]["app"], "Spectralyzer");
    assert_eq!(shown[0]["model"], "Claude Opus");
    assert_eq!(shown[0]["message"], "Why?");
    assert_eq!(shown[0]["local"], false);
    assert_eq!(
        b.runs.load(Ordering::SeqCst),
        0,
        "nothing runs before the owner answers"
    );
    b.center.decide(&one, Decision::Once);
    b.center.decide(&one, Decision::Once);
    let done = b.settled(&one, "Spectralyzer", model, "Why?").await;
    assert_eq!(
        done,
        json!({"state": "done", "model": "claude:opus", "text": "4 bytes"})
    );
    b.send(&one, "Spectralyzer", model, "Why?");
    assert_eq!(b.runs.load(Ordering::SeqCst), 1);
    // Another app or message can't collect the answer with the same ID.
    assert!(b.send(&one, "Other", model, "Why?")["error"].is_string());
    assert!(b.send(&one, "Spectralyzer", model, "What?")["error"].is_string());
    // Once means once.
    assert_eq!(
        b.send(&id(), "Spectralyzer", None, "Again")["state"],
        "waiting"
    );

    let no = id();
    b.send(&no, "Spectralyzer", None, "Hello");
    b.center.decide(&no, Decision::Decline);
    assert_eq!(
        b.send(&no, "Spectralyzer", None, "Hello")["state"],
        "declined"
    );
    b.center.decide(&no, Decision::Once);
    assert_eq!(
        b.runs.load(Ordering::SeqCst),
        1,
        "a declined question never runs"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn always_covers_one_app_and_errors_are_passed_on() {
    let b = bench("always", true);
    let first = id();
    b.send(&first, "Spectralyzer", None, "One");
    b.center.decide(&first, Decision::Always);
    assert_eq!(*b.allowed.lock().unwrap(), ["Spectralyzer"]);
    let next = id();
    assert_eq!(
        b.send(&next, "spectralyzer", None, "FAIL")["state"],
        "running"
    );
    let failed = b.settled(&next, "spectralyzer", None, "FAIL").await;
    assert_eq!(failed["error"], "Claude Code: not signed in");
    assert_eq!(b.runs.load(Ordering::SeqCst), 2);
    assert_eq!(b.settled(&next, "spectralyzer", None, "FAIL").await, failed);
    assert_eq!(
        b.runs.load(Ordering::SeqCst),
        2,
        "a failed question isn't tried again"
    );
    assert_eq!(
        b.send(&id(), "Another app", None, "Two")["state"],
        "waiting"
    );
    // Removed in Settings, it asks again.
    b.center.configure(&b.port, true, vec![]);
    assert_eq!(
        b.send(&id(), "Spectralyzer", None, "Three")["state"],
        "waiting"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_expire_and_ended_ids_never_run_again() {
    let b = bench("expire", true);
    let late = id();
    b.send(&late, "App", None, "Hello");
    let now = Instant::now();
    assert!(!b.center.sweep_at(now + Duration::from_secs(290)));
    assert!(b.center.sweep_at(now + Duration::from_secs(301)));
    b.center.decide(&late, Decision::Once);
    let reply = b.send(&late, "App", None, "Hello");
    assert!(reply["error"].as_str().unwrap().contains("five minutes"));
    b.center.sweep_at(now + Duration::from_secs(302 + 600));
    let reply = b.send(&late, "App", None, "Hello");
    assert!(reply["error"].as_str().unwrap().contains("has ended"));
    assert_eq!(b.runs.load(Ordering::SeqCst), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn limits_and_turning_it_off() {
    let b = bench("limits", true);
    assert!(b.send("bad", "App", None, "Hello")["error"].is_string());
    assert!(b.send(&id(), "App", Some("claude:gone"), "Hello")["error"].is_string());
    assert!(b.send(&id(), "A\nB", None, "Hello")["error"].is_string());
    assert!(b.send(&id(), "App\u{200B}", None, "Hello")["error"].is_string());
    assert!(b.send(&id(), "App", None, &"x".repeat(24_001))["error"].is_string());
    let first = id();
    b.send(&first, "App", None, "SLOW");
    b.center.decide(&first, Decision::Once);
    // Two at a time from one app, however it writes its name.
    assert_eq!(b.send(&id(), "app", None, "Hello")["state"], "waiting");
    let third = b.send(&id(), "APP", None, "Hello");
    assert!(third["error"].as_str().unwrap().contains("already has 2"));
    for i in 2..20 {
        let app = format!("App {i}");
        assert_eq!(b.send(&id(), &app, None, "Hello")["state"], "waiting");
    }
    assert!(
        b.send(&id(), "One more", None, "Hello")["error"]
            .as_str()
            .unwrap()
            .contains("Too many")
    );
    b.center.configure(&b.port, false, vec![]);
    assert!(b.waiting().is_empty());
    assert!(b.send(&first, "App", None, "SLOW")["error"].is_string());
    b.center.configure(&b.port, true, vec!["App".into()]);
    let again = b.send(&first, "App", None, "SLOW");
    assert!(again["error"].as_str().unwrap().contains("has ended"));
    assert_eq!(b.runs.load(Ordering::SeqCst), 1);
}

/// `editr-engine mcp` as a connected app starts it.
struct Helper {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
    _support: tempfile::TempDir,
}

impl Helper {
    fn start(port: &str, run_by_editr: bool) -> Helper {
        let support = tempfile::tempdir().unwrap();
        let mut command = Command::new(engine_path());
        command
            .arg("mcp")
            .env("EDITR_ASK_PORT", port)
            .env("EDITR_SUPPORT_DIR", support.path())
            .env_remove("EDITR_EXPLAINING")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if run_by_editr {
            command.env("EDITR_EXPLAINING", "1");
        }
        let mut child = command.spawn().unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut helper = Helper {
            child,
            input,
            output,
            next: 0,
            _support: support,
        };
        helper.call(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}),
        );
        helper.write(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        helper
    }
    fn write(&mut self, message: Value) {
        writeln!(self.input, "{message}").unwrap();
        self.input.flush().unwrap();
    }
    fn call(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        self.write(json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params}));
        loop {
            let mut line = String::new();
            assert!(
                self.output.read_line(&mut line).unwrap() > 0,
                "the helper ended"
            );
            let reply: Value = serde_json::from_str(&line).unwrap();
            if reply["id"] == self.next {
                return reply["result"].clone();
            }
        }
    }
    /// A tool's reply: its JSON, or its error text.
    fn tool(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        let result = self.call("tools/call", json!({"name": name, "arguments": arguments}));
        let text = result["content"][0]["text"].as_str().unwrap().to_owned();
        if result["isError"] == true {
            return Err(text);
        }
        Ok(serde_json::from_str(&text).unwrap())
    }
}
impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connected_app_asks_through_the_real_helper() {
    let b = bench("helper", false);
    let port = b.port.clone();
    let mut helper = tokio::task::spawn_blocking({
        let port = port.clone();
        move || Helper::start(&port, false)
    })
    .await
    .unwrap();
    let off = helper.tool("ask_models", json!({})).unwrap_err();
    assert!(off.contains("Let connected apps ask your AIs"), "{off}");

    b.center.configure(&port, true, vec![]);
    let list = helper.tool("ask_models", json!({})).unwrap();
    assert_eq!(list["limit"], 24_000);
    assert_eq!(
        list["models"][1],
        json!({"id": "lmstudio:qwen", "name": "qwen", "place": "this computer"})
    );
    // A whole long question arrives, whatever JSON does to it.
    let message = "é\n\"".repeat(6_000);
    let one = id();
    let question = json!({"message": message, "sender": "Spectralyzer", "request_id": one, "model": "claude:opus"});
    let asked = helper.tool("ask_ai", question.clone()).unwrap();
    assert_eq!(asked["state"], "waiting");
    assert_eq!(b.waiting()[0]["message"].as_str().unwrap(), message);
    b.center.decide(&one, Decision::Once);
    let start = Instant::now();
    let done = loop {
        let reply = helper.tool("ask_ai", question.clone()).unwrap();
        if reply["state"] == "done" {
            break reply;
        }
        assert!(start.elapsed() < Duration::from_secs(20));
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(done["text"], "24000 bytes");
    assert_eq!(b.runs.load(Ordering::SeqCst), 1);

    // An AI that EditR itself runs can't ask another.
    let mut inner = Helper::start(&port, true);
    let refused = inner
        .tool(
            "ask_ai",
            json!({"message": "Hi", "sender": "Claude", "request_id": id()}),
        )
        .unwrap_err();
    assert!(refused.contains("can't ask another"));
}

#[tokio::test(flavor = "multi_thread")]
async fn every_model_is_listed_and_runs_alone() {
    let (dir, tools) = stand_ins();
    let mut set = setup::Setup::from_settings(&serde_json::Map::new());
    set.tools = tools;
    let model = |slug: &str, name: &str| Model {
        slug: slug.into(),
        name: name.into(),
        efforts: vec!["low".into(), "high".into()],
    };
    set.catalog.codex = vec![model("gpt-test", "GPT Test")];
    set.catalog.gemini = vec![model("gemini-test", "Gemini Test")];
    let local = ["qwen/qwen-test".to_owned(), "ollama:llama".to_owned()];
    let list = app::choices(&set, &local);
    let ids: Vec<&str> = list.iter().map(|c| c.id.as_str()).collect();
    for wanted in [
        "claude:opus",
        "claude:sonnet",
        "claude:haiku",
        "codex:gpt-test",
        "lmstudio:qwen/qwen-test",
        "lmstudio:ollama:llama",
    ] {
        assert!(ids.contains(&wanted), "{wanted} is missing from {ids:?}");
    }
    assert!(!ids.iter().any(|i| i.starts_with("gemini")));
    assert!(app::asked(&set, "gemini:gemini-test").is_none());
    assert!(
        !ids.iter().any(|i| i.ends_with(':')),
        "no Default beside named models"
    );
    for c in &list {
        let engine = app::asked(&set, &c.id).unwrap();
        assert_eq!(set.catalog.base_name(&engine.as_member()), c.name);
        assert_eq!(matches!(engine, Engine::LmStudio { .. }), c.local);
    }
    let message = format!("{}\nANSWER:Yes", "x".repeat(20_000));
    let servers = lmstudio::Servers::default();
    for (at, kind) in [Kind::Claude, Kind::Codex].into_iter().enumerate() {
        let job = Job {
            model: None,
            sender: "Spectralyzer".into(),
            message: message.clone(),
        };
        let c = list.iter().find(|c| c.id.starts_with(kind.key())).unwrap();
        let engine = app::asked(&set, &c.id).unwrap();
        let tool = set.tools.iter().find(|t| t.kind == kind);
        let text = app::answer_with(&engine, tool, &servers, &job)
            .await
            .unwrap();
        assert_eq!(text.trim(), "Yes");
        let calls = std::fs::read_to_string(dir.path().join("calls.jsonl")).unwrap();
        let call: Value = serde_json::from_str(calls.lines().nth(at).unwrap()).unwrap();
        assert_eq!(call["cwd_entries"], 0);
        assert_eq!(call["explaining"], "1");
        assert!(
            call.to_string().contains(&"x".repeat(20_000)),
            "the message is whole"
        );
        if kind == Kind::Codex {
            let args: Vec<&str> = call["args"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let locked = tools::codex_alone();
            assert!(args.windows(locked.len()).any(|w| w == locked), "{args:?}");
            assert!(
                !args.contains(&"--sandbox"),
                "read-only mode reads any file"
            );
        }
        if kind == Kind::Claude {
            let args = call["args"].as_array().unwrap();
            assert_eq!(
                args[1..4],
                [json!("--tools"), json!(""), json!("--strict-mcp-config")]
            );
        }
    }
}
