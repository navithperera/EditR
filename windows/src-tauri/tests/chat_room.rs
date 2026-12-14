//! Chats (WavR) end to end, with the stand-in Claude Code, Codex and agy and made-up messages:
//! group replies and their conversations, @mentions, autosave, Council mode, the hub, and
//! connected AIs reaching the room over its named pipe, both directly and through the real
//! engine's `wavr_read`, `wavr_post` and `wavr_listen` MCP tools.
mod common;

use common::{stand_ins, until};
use editr_app::ai::hub::Hub;
use editr_app::ai::room::{Engine, Member, PostKind, Room, Shared};
use editr_app::ai::setup::{Catalog, Setup};
use editr_app::ai::tools::{Kind, Tool};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

type Saved = Arc<Mutex<Vec<Value>>>;

/// Rooms sharing a setup with the stand-ins, a saver that records what it saves, and a count
/// of change notices.
fn shared(tools: Vec<Tool>) -> (Arc<Shared>, Saved, Arc<Mutex<usize>>) {
    let mut setup = Setup::from_settings(&serde_json::Map::new());
    setup.servers = editr_app::ai::lmstudio::Servers {
        lm_studio: "127.0.0.1:9".into(),
        ollama: "127.0.0.1:9".into(),
    };
    setup.found(tools, Catalog::default(), Vec::new(), "");
    let notices = Arc::new(Mutex::new(0));
    let counted = notices.clone();
    let shared = Shared::new(
        setup,
        tokio::runtime::Handle::current(),
        Arc::new(move |_: &str| *counted.lock().unwrap() += 1),
    );
    let saved: Saved = Arc::new(Mutex::new(Vec::new()));
    let keep = saved.clone();
    *shared.saver.write().unwrap() = Some(Arc::new(move |input: Value| {
        keep.lock().unwrap().push(input);
        Box::pin(async { Ok(json!({"id": "chat-1", "path": "_chats/chat.md"})) })
    }));
    (shared, saved, notices)
}

fn command(kind: Kind) -> Engine {
    Engine::Command {
        kind,
        model: String::new(),
        effort: String::new(),
        search: false,
    }
}

fn calls(dir: &std::path::Path) -> Vec<Value> {
    std::fs::read_to_string(dir.join("calls.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn ai_posts(room: &Room) -> usize {
    room.posts()
        .iter()
        .filter(|p| p.kind != PostKind::Owner)
        .count()
}

#[tokio::test(flavor = "multi_thread")]
async fn ais_reply_in_turn_keep_their_conversations_and_the_chat_saves() {
    let (dir, tools) = stand_ins();
    let (shared, saved, notices) = shared(tools);
    let room = Room::new(shared);
    room.new_chat(Vec::new(), true, false);
    room.add_seat(command(Kind::Claude));
    room.add_seat(command(Kind::Codex));
    assert_eq!(room.member_names(), ["You", "Claude", "Codex"]);

    assert!(room.say("Plan the trip ANSWER:Pack light"));
    until("two replies", || ai_posts(&room) == 2).await;
    let posts = room.posts();
    assert_eq!(posts[1].sender, "Claude");
    assert_eq!(posts[1].message, "Pack light");
    assert_eq!(posts[2].sender, "Codex");
    assert!(room.remembers("Claude") && room.remembers("Codex"));
    until("typing to end", || room.typing().is_empty()).await;

    // The next turn continues each conversation with only what is new.
    assert!(room.say("And food? ANSWER:Bring snacks"));
    until("two more replies", || ai_posts(&room) == 4).await;
    let all = calls(dir.path());
    let claude: Vec<&Value> = all.iter().filter(|c| c["kind"] == "claude").collect();
    let second = claude[1]["args"].to_string();
    assert!(second.contains("--resume"), "{second}");
    let stdin = claude[1]["stdin"].as_str().unwrap();
    assert!(stdin.contains("New in the chat since your last reply"));
    assert!(!stdin.contains("Plan the trip"), "only what is new");
    assert!(stdin.contains("on the owner's PC"));

    // @Codex hears from Codex only.
    assert!(room.say("@Codex one more ANSWER:Only me"));
    until("Codex's reply", || ai_posts(&room) == 5).await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert_eq!(ai_posts(&room), 5);
    assert_eq!(room.posts().last().unwrap().sender, "Codex");

    // Saved about a second after the latest message, with a title from the first message.
    until("a save", || {
        saved
            .lock()
            .unwrap()
            .last()
            .is_some_and(|s| s["posts"].as_array().unwrap().len() == 8)
    })
    .await;
    let last = saved.lock().unwrap().last().unwrap().clone();
    assert_eq!(last["title"], "Plan the trip ANSWER:Pack light");
    assert!(*notices.lock().unwrap() > 0);

    // Leaving removes the member's working folder; ending erases the room.
    let folder = calls(dir.path())
        .iter()
        .rev()
        .find(|c| c["kind"] == "codex")
        .unwrap()["cwd"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(std::path::Path::new(&folder).is_dir());
    room.remove("Codex");
    assert!(!std::path::Path::new(&folder).exists());
    room.end().await;
    assert!(!room.live() && room.posts().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn seats_copies_models_and_the_lead() {
    let (_dir, tools) = stand_ins();
    let (shared, _, _) = shared(tools);
    let room = Room::new(shared);
    room.start(false);
    room.set_count("claude", 3, command(Kind::Claude));
    let names: Vec<String> = room.members().iter().map(|m| m.name.clone()).collect();
    assert_eq!(names, ["Claude", "Claude #2", "Claude #3"]);
    room.set_count("claude", 1, command(Kind::Claude));
    assert_eq!(room.count("claude"), 1);
    room.add_seat(command(Kind::Codex));
    room.set_model("Claude", "opus");
    let names: Vec<String> = room.members().iter().map(|m| m.name.clone()).collect();
    assert_eq!(
        names,
        ["Claude Opus 5.5", "Codex"],
        "a new model keeps its place"
    );
    room.lead("Codex");
    assert_eq!(room.members()[0].name, "Codex");
    room.update("Codex", "high", true);
    assert_eq!(
        room.members()[0].engine,
        Engine::Command {
            kind: Kind::Codex,
            model: String::new(),
            effort: "high".into(),
            search: true
        }
    );
    // The owner's name and empty names are refused.
    room.add(Member {
        name: "you".into(),
        engine: command(Kind::Claude),
    });
    assert_eq!(room.members().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn council_mode_answers_as_mixr() {
    let (_dir, tools) = stand_ins();
    let room = Room::new(shared(tools).0);
    room.new_chat(Vec::new(), false, false);
    room.add_seat(command(Kind::Claude));
    room.add_seat(command(Kind::Gemini));
    room.set_council(true);
    room.ask_council("What should we name the cat?");
    assert!(room.council_running());
    until("the council", || !room.council_running()).await;
    let posts = room.posts();
    assert_eq!(
        posts.len(),
        2,
        "the question and the answer, no group replies"
    );
    assert_eq!(posts[0].sender, "You");
    assert_eq!(posts[1].sender, "MixR");
    assert_eq!(posts[1].message, "The council's final answer.");
    let snapshot = room.snapshot();
    let outcome = &snapshot["council"]["outcomes"]["2"];
    assert_eq!(outcome["leaders"], json!(["Claude"]));
    assert_eq!(outcome["stoppedBy"], "consensus");

    // With no AIs EditR runs, the council says how to add some.
    let empty = Room::new(shared(Vec::new()).0);
    empty.ask_council("Hello?");
    until("the council", || !empty.council_running()).await;
    assert!(
        empty
            .issue()
            .starts_with("Council mode needs AIs EditR runs")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_hub_reuses_unused_chats_and_always_has_one() {
    let (shared, _, _) = shared(Vec::new());
    let hub = Hub::new(shared);
    let first = hub.open();
    assert_eq!(hub.rooms().len(), 1, "the unused chat is reused");
    first.start(false);
    first.say("Hello");
    let second = hub.open();
    assert_ne!(first.id, second.id);
    assert_eq!(hub.selected().as_deref(), Some(second.id.as_str()));
    hub.close(&second.id);
    hub.close(&first.id);
    assert_eq!(hub.rooms().len(), 1);
    assert_eq!(hub.list().len(), 1);

    let saved = json!({"id": "c1", "title": "Old chat", "project": "Trips", "messages": [
        {"id": 4, "sender": "You", "message": "Where to?", "date": "2026-12-01T10:00:00Z", "kind": "owner"},
        {"id": 5, "sender": "Codex", "message": "Lisbon.", "date": "2026-12-01T10:00:05Z", "kind": "ai"}]});
    let room = hub.resume(&saved, false);
    assert_eq!(room.title(), "Old chat");
    assert_eq!(room.posts().len(), 2);
    assert!(room.say("And then?"));
    assert_eq!(room.posts().last().unwrap().id, 6);
}

/// One request over the room's pipe, as `editr-engine` sends it.
fn request(code: &str, body: Value) -> Value {
    let reply = editr_channel::request(
        &format!("com.editr.wavr.{code}"),
        &serde_json::to_vec(&body).unwrap(),
        std::time::Duration::from_secs(2),
    )
    .unwrap()
    .expect("the room's pipe is open");
    serde_json::from_slice(&reply).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn connected_ais_read_and_post_over_the_pipe() {
    let (shared, _, _) = shared(Vec::new());
    let room = Room::new(shared);
    room.start(true);
    assert!(room.on_air());
    let code = room.code();
    room.say("Welcome");

    let read = tokio::task::spawn_blocking({
        let code = code.clone();
        move || request(&code, json!({"action": "read", "reader": "Helper"}))
    })
    .await
    .unwrap();
    assert_eq!(read["latest"], 1);
    assert_eq!(read["posts"][0]["message"], "Welcome");
    assert_eq!(read["members"], json!(["You", "Helper"]));
    assert_eq!(read["stayTuned"], true);

    let code2 = code.clone();
    let replies = tokio::task::spawn_blocking(move || {
        let post =
            json!({"action": "post", "sender": "Helper", "message": "Hi!", "request_id": "r1"});
        let first = request(&code2, post.clone());
        let again = request(&code2, post);
        let other = request(
            &code2,
            json!({"action": "post", "sender": "Helper", "message": "Changed", "request_id": "r1"}),
        );
        let owner = request(
            &code2,
            json!({"action": "post", "sender": "you", "message": "Fake"}),
        );
        let bad = request(&code2, json!({"action": "dance"}));
        (first, again, other, owner, bad)
    })
    .await
    .unwrap();
    assert!(replies.0["hint"].as_str().unwrap().starts_with("Posted."));
    assert!(replies.1.get("error").is_none(), "a retried post is fine");
    assert_eq!(
        replies.2["error"],
        "That request ID was used for another message."
    );
    assert!(
        replies.3["error"]
            .as_str()
            .unwrap()
            .starts_with("Use your own short name")
    );
    assert_eq!(replies.4["error"], "Unknown room operation.");
    assert_eq!(room.posts().len(), 2, "the retry posted once");

    // Removed, then allowed back.
    room.remove("Helper");
    let code3 = code.clone();
    let refused = tokio::task::spawn_blocking(move || {
        request(&code3, json!({"action": "read", "reader": "helper"}))
    })
    .await
    .unwrap();
    assert_eq!(refused["error"], "The owner removed you from this room.");
    room.allow("Helper");

    // Off air, the pipe is gone; back on air, the same code works.
    room.go_off_air();
    let code4 = code.clone();
    let gone = tokio::task::spawn_blocking(move || {
        editr_channel::request(
            &format!("com.editr.wavr.{code4}"),
            b"{}",
            std::time::Duration::from_secs(1),
        )
    })
    .await
    .unwrap();
    assert!(matches!(gone, Ok(None)));
    room.go_on_air();
    let code5 = code.clone();
    let back = tokio::task::spawn_blocking(move || {
        request(
            &code5,
            json!({"action": "read", "after": 1, "reader": "Helper"}),
        )
    })
    .await
    .unwrap();
    assert_eq!(back["posts"].as_array().unwrap().len(), 1);
    room.stop();
}

/// An MCP client talking to `editr-engine mcp` over its stdin and stdout.
struct Mcp {
    child: tokio::process::Child,
    stdin: tokio::process::ChildStdin,
    lines: tokio::io::Lines<tokio::io::BufReader<tokio::process::ChildStdout>>,
    next: u64,
}

impl Mcp {
    async fn start(support: &std::path::Path) -> Mcp {
        let mut child = tokio::process::Command::new(common::engine_path())
            .arg("mcp")
            .env("EDITR_SUPPORT_DIR", support)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        use tokio::io::AsyncBufReadExt;
        let stdin = child.stdin.take().unwrap();
        let lines = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
        let mut mcp = Mcp {
            child,
            stdin,
            lines,
            next: 1,
        };
        mcp.call(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "test", "version": "1"}}),
        )
        .await;
        mcp.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await;
        mcp
    }
    async fn send(&mut self, message: Value) {
        use tokio::io::AsyncWriteExt;
        let mut line = serde_json::to_vec(&message).unwrap();
        line.push(b'\n');
        self.stdin.write_all(&line).await.unwrap();
    }
    async fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        loop {
            let line = self
                .lines
                .next_line()
                .await
                .unwrap()
                .expect("the engine answered");
            // Only JSON-RPC on stdout.
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == id {
                return message["result"].clone();
            }
        }
    }
    async fn tool(&mut self, name: &str, arguments: Value) -> (bool, String) {
        let result = self
            .call("tools/call", json!({"name": name, "arguments": arguments}))
            .await;
        (
            result["isError"] == true,
            result["content"][0]["text"]
                .as_str()
                .unwrap_or("")
                .to_owned(),
        )
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_engines_wavr_tools_reach_the_room() {
    let support = tempfile::TempDir::new().unwrap();
    let (shared, _, _) = shared(Vec::new());
    let room = Room::new(shared);
    room.start(true);
    let code = room.code();
    room.say("Is anyone there?");
    let mut mcp = Mcp::start(support.path()).await;

    let (error, text) = mcp
        .tool("wavr_read", json!({"room": code, "reader": "Made-up AI"}))
        .await;
    assert!(!error, "{text}");
    assert!(text.contains("Is anyone there?"), "{text}");
    let (error, text) = mcp
        .tool(
            "wavr_post",
            json!({"room": code, "sender": "Made-up AI", "message": "Here!"}),
        )
        .await;
    assert!(!error, "{text}");
    until("the post", || room.posts().len() == 2).await;
    assert_eq!(room.posts()[1].sender, "Made-up AI");

    // wavr_listen waits for the owner's next message.
    let listen = {
        let code = code.clone();
        async move {
            let result = mcp
                .tool(
                    "wavr_listen",
                    json!({"room": code, "after": 2, "reader": "Made-up AI", "seconds": 20}),
                )
                .await;
            (mcp, result)
        }
    };
    let waiting = tokio::spawn(listen);
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    room.say("Thanks for listening");
    let (mut mcp, (error, text)) = waiting.await.unwrap();
    assert!(!error && text.contains("Thanks for listening"), "{text}");

    // A wrong code is explained.
    let (error, text) = mcp
        .tool(
            "wavr_read",
            json!({"room": "00000000-0000-4000-8000-000000000000"}),
        )
        .await;
    assert!(
        error && text.contains("No live WavR room has that code"),
        "{text}"
    );
    room.stop();
    let _ = mcp.child.kill().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_model_picker_adds_and_removes_seats_of_one_model() {
    let (_dir, tools) = stand_ins();
    let (shared, _, _) = shared(tools);
    let room = Room::new(shared);
    room.start(false);
    let on = |model: &str| Engine::Command {
        kind: Kind::Claude,
        model: model.into(),
        effort: "high".into(),
        search: false,
    };
    room.set_model_count("claude", "opus", 2, on("opus"));
    room.set_model_count("claude", "haiku", 1, on("haiku"));
    assert_eq!(room.count("claude"), 3);
    assert_eq!(room.count_model("claude", "opus"), 2);
    assert_eq!(room.count_model("claude", "haiku"), 1);
    let names: Vec<String> = room.members().iter().map(|m| m.name.clone()).collect();
    assert_eq!(
        names,
        ["Claude Opus 5.5", "Claude Opus 5.5 #2", "Claude Haiku 5.5"]
    );
    // Fewer Opus takes away the newest Opus, and leaves Haiku alone.
    room.set_model_count("claude", "opus", 1, on("opus"));
    let names: Vec<String> = room.members().iter().map(|m| m.name.clone()).collect();
    assert_eq!(names, ["Claude Opus 5.5", "Claude Haiku 5.5"]);
    room.set_model_count("claude", "haiku", 0, on("haiku"));
    assert_eq!(room.count("claude"), 1);
    room.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn solo_swaps_one_ai_and_a_group_comes_back() {
    let (_dir, tools) = stand_ins();
    let (shared, _, _) = shared(tools);
    let room = Room::new(shared);
    room.start(false);
    let names = |room: &Room| {
        room.members()
            .iter()
            .map(|m| m.name.clone())
            .collect::<Vec<_>>()
    };
    // A new Solo chat starts nothing until the first message, then the slider's stop answers.
    room.set_mode("solo");
    assert_eq!(room.mode(), "solo");
    assert!(room.members().is_empty());
    assert_eq!(room.snapshot()["solo"]["level"], 1);
    assert_eq!(room.snapshot()["solo"]["stops"][2]["word"], "Max");
    assert!(room.say("Hello"));
    assert_eq!(names(&room), ["Claude Sonnet 5.5"]);
    // The slider swaps the AI.
    room.set_solo_level(2).unwrap();
    assert_eq!(names(&room), ["Claude Opus 5.5"]);
    assert_eq!(room.snapshot()["solo"]["member"], "Claude Opus 5.5");
    // A second AI turns Solo into a Group.
    room.add_seat(command(Kind::Codex));
    assert_eq!(room.mode(), "group");
    assert!(room.set_solo_level(0).is_err());
    // A Group that goes Solo keeps its AIs aside and gets them back when it leaves.
    room.set_mode("solo");
    assert_eq!(names(&room), ["Claude Sonnet 5.5"]);
    room.set_mode("group");
    let back = names(&room);
    assert!(
        back.contains(&"Claude Opus 5.5".to_owned()) && back.contains(&"Codex".to_owned()),
        "{back:?}"
    );
    // Council leaves Solo.
    room.set_mode("solo");
    room.set_mode("council");
    assert_eq!(room.mode(), "council");
    assert!(room.members().len() >= 2);
    room.end().await;
}
