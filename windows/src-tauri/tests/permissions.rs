//! Permission requests end to end: the real engine's `permission-hook` hands made-up requests
//! from Claude Code, Codex and Antigravity to the app's request centre over its named pipe, and
//! prints the owner's answer in each app's format. The centre listens on a port of the test's
//! own, so a running EditR is never involved.
mod common;

use common::engine_path;
use editr_app::ai::permissions::{Center, Request};
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A centre on a port of this test's own.
fn center(name: &str) -> (Arc<Center>, String) {
    let port = format!("com.editr.permissions.test.{name}.{}", std::process::id());
    let center = Center::new(|_| {});
    center.open(&port);
    assert_eq!(center.issue(), "");
    (center, port)
}

/// Run the hook as an app would, with the request on stdin; returns what it prints.
fn hook(port: &str, app: &str, input: Value) -> JoinHandle<String> {
    let port = port.to_owned();
    let app = app.to_owned();
    std::thread::spawn(move || {
        let support = tempfile::tempdir().unwrap();
        let mut child = Command::new(engine_path())
            .args(["permission-hook", "--app", &app])
            .env("EDITR_PERMISSIONS_PORT", &port)
            .env("EDITR_SUPPORT_DIR", support.path())
            .env_remove("EDITR_EXPLAINING")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.to_string().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    })
}

/// Wait for the centre to hold a request.
fn arrived(center: &Center) -> Request {
    let start = Instant::now();
    loop {
        if let Some(r) = center.pending().into_iter().next() {
            return r;
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "no request arrived"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn claude_is_allowed() {
    let (center, port) = center("allow");
    let answer = hook(
        &port,
        "claude",
        json!({"session_id": "s1", "cwd": "C:\\Work\\demo", "hook_event_name": "PermissionRequest",
            "tool_name": "Bash", "tool_input": {"command": "npm run build", "description": "Build the demo"}}),
    );
    let r = arrived(&center);
    assert_eq!(r.app, "claude");
    assert_eq!(r.title, "Run a terminal command: Build the demo");
    assert_eq!(r.detail, "npm run build");
    assert_eq!(r.cwd, "C:\\Work\\demo");
    center.answer(&r.id, Some(true), "");
    let printed: Value = serde_json::from_str(&answer.join().unwrap()).unwrap();
    assert_eq!(
        printed["hookSpecificOutput"]["decision"]["behavior"],
        "allow"
    );
    assert!(center.pending().is_empty());
}

#[test]
fn codex_is_denied_with_a_note() {
    let (center, port) = center("deny");
    let answer = hook(
        &port,
        "codex",
        json!({"tool_name": "apply_patch", "tool_input": {"command": "*** Begin Patch"}}),
    );
    let r = arrived(&center);
    assert_eq!(r.title, "Change files");
    // Set aside first: still answerable from the badge.
    center.dismiss(&r.id);
    center.answer(&r.id, Some(false), "Try a dry run first");
    let printed: Value = serde_json::from_str(&answer.join().unwrap()).unwrap();
    let decision = &printed["hookSpecificOutput"]["decision"];
    assert_eq!(decision["behavior"], "deny");
    assert!(
        decision["message"]
            .as_str()
            .unwrap()
            .ends_with("Try a dry run first")
    );
}

#[test]
fn handed_back_requests_ask_in_the_app() {
    let (center, port) = center("back");
    let answer = hook(
        &port,
        "antigravity",
        json!({"conversationId": "c1", "toolCall": {"name": "run_command",
            "args": {"CommandLine": "git push", "Cwd": "C:\\Work\\demo"}}}),
    );
    let r = arrived(&center);
    assert_eq!(r.detail, "git push");
    center.answer(&r.id, None, "");
    assert_eq!(answer.join().unwrap(), r#"{"decision":"ask"}"#);
    // Claude Code with nothing to say prints nothing.
    let answer = hook(
        &port,
        "claude",
        json!({"tool_name": "Write", "tool_input": {"file_path": "C:\\Work\\demo\\a.txt"}}),
    );
    let r = arrived(&center);
    assert_eq!(r.title, "Create or replace a file");
    center.answer(&r.id, None, "");
    assert_eq!(answer.join().unwrap(), "");
}

#[test]
fn without_editr_the_app_asks_itself() {
    // Nothing listens on this port: the hook gives up at once and says nothing.
    let started = Instant::now();
    let answer = hook(
        "com.editr.permissions.test.nobody",
        "claude",
        json!({"tool_name": "Bash", "tool_input": {"command": "dir"}}),
    );
    assert_eq!(answer.join().unwrap(), "");
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_second_centre_cannot_take_the_port() {
    let (_first, port) = center("twice");
    let second = Center::new(|_| {});
    second.open(&port);
    assert!(second.issue().contains("Another copy of EditR"));
}
