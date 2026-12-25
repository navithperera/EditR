//! The parts of Settings › Check Up only the app can answer: whether the helper AI apps run starts
//! and answers, and what Copy Diagnostics says about this PC. The engine's `doctor` checks the
//! memory folder, its index, history and disks.
use crate::App;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use tauri::{AppHandle, State};

const HELLO: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"editr-check-up","version":"1"}}}"#;

/// Whether `engine mcp` starts and answers MCP's handshake within `wait`. One that hangs is as
/// broken as one that fails.
pub fn answers(engine: &Path, wait: Duration) -> bool {
    let mut command = Command::new(engine);
    command
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    let mut input = child.stdin.take();
    let sent = input
        .as_mut()
        .is_some_and(|i| i.write_all(format!("{HELLO}\n").as_bytes()).is_ok());
    let (reply, line) = mpsc::channel();
    if let Some(output) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = BufReader::new(output).read_line(&mut text);
            let _ = reply.send(text);
        });
    }
    let answered = sent
        && line
            .recv_timeout(wait)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .is_some_and(|v| v["id"] == 1 && v["result"].is_object());
    let _ = child.kill();
    let _ = child.wait();
    answered
}

#[tauri::command]
pub(crate) async fn checkup_helper(app: State<'_, App>) -> Result<bool, String> {
    let engine = app.engine.clone();
    tauri::async_runtime::spawn_blocking(move || answers(&engine, Duration::from_secs(5)))
        .await
        .map_err(|e| e.to_string())
}

/// The first line of Copy Diagnostics, and the home folder to leave out of it.
#[tauri::command]
pub(crate) fn checkup_about(handle: AppHandle) -> Value {
    let windows = match crate::appearance::windows_build() {
        Some(build) if build >= 22_000 => format!("Windows 11 (build {build})"),
        Some(build) => format!("Windows 10 (build {build})"),
        None => "Windows".into(),
    };
    let cores = std::thread::available_parallelism().map_or(0, usize::from);
    let memory = crate::ai::studio::installed_memory() >> 30;
    json!({
        "text": format!(
            "EditR {} on {windows}, {cores} cores, {memory} GB memory",
            handle.package_info().version
        ),
        "home": std::env::var("USERPROFILE").unwrap_or_default(),
    })
}
