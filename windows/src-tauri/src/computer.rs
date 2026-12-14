//! Computer Use: a local preview, and turns on the approved screen or Notepad window.
mod apps;
mod capture;
pub(crate) mod direct;
mod guard;
mod locate;
mod policy;
pub(crate) mod steps;
mod trail;

use base64::{Engine, engine::general_purpose::STANDARD};
use capture::Target;
use editr_channel::{MAX_REPLY, MAX_REQUEST};
use serde_json::{Value, json};
use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::State;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::oneshot,
};
use uuid::Uuid;

const STOPPED: &str = "This preview has ended.";
const FAILED: &str = "Couldn’t capture this window. Keep it visible and still, then try again.";
const LIMIT: Duration = Duration::from_secs(900);
const DENIED: &str = "This request isn’t allowed.";

#[derive(Default)]
pub(crate) struct Preview {
    active: Mutex<Option<(Uuid, oneshot::Sender<()>)>>,
}
impl Preview {
    pub(crate) fn stop(&self) {
        self.active.lock().unwrap().take();
    }
}

struct Turn {
    id: Uuid,
    started: Instant,
    state: Phase,
}
enum Phase {
    Ready,
    Pending,
    Finished(Vec<u8>),
    Closed,
}
fn error(reason: &str) -> Vec<u8> {
    json!({"error":reason}).to_string().into_bytes()
}
fn encode(text: &str, bytes: &[u8]) -> Vec<u8> {
    if bytes.len() > MAX_REPLY / 4 * 3 {
        return error("The window is too large. Make it smaller and try again.");
    }
    let body = json!({"done":true,"text":text,"picture":STANDARD.encode(bytes)})
        .to_string()
        .into_bytes();
    if body.len() > MAX_REPLY {
        return error("The window is too large. Make it smaller and try again.");
    }
    body
}
impl Turn {
    fn new() -> Self {
        Self {
            id: Uuid::new_v4(),
            started: Instant::now(),
            state: Phase::Ready,
        }
    }
    fn handle(&mut self, bytes: &[u8]) -> Vec<u8> {
        if self.started.elapsed() >= LIMIT {
            self.state = Phase::Closed;
            return error(STOPPED);
        }
        if bytes.len() > MAX_REQUEST {
            return error(DENIED);
        }
        let Ok(q) = serde_json::from_slice::<Value>(bytes) else {
            return error(DENIED);
        };
        if q == json!({"action":"start","tool":"screenshot","args":{}})
            && matches!(self.state, Phase::Ready)
        {
            self.state = Phase::Pending;
            return json!({"id":self.id.to_string()}).to_string().into_bytes();
        }
        if q["id"].as_str() != Some(&self.id.to_string()) {
            return error(DENIED);
        }
        match q["action"].as_str() {
            Some("cancel") => {
                self.state = Phase::Closed;
                error(STOPPED)
            }
            Some("status") => match &mut self.state {
                Phase::Pending => br#"{"done":false}"#.to_vec(),
                Phase::Finished(bytes) => {
                    let out = std::mem::take(bytes);
                    self.state = Phase::Closed;
                    out
                }
                _ => error(STOPPED),
            },
            _ => error(DENIED),
        }
    }
}

// The only client in C1 is the local preview. Its private room and role live for one
// child process. No token is put in global settings, process arguments or chat history.
async fn request(engine: &Path, token: Uuid) -> Result<Value, String> {
    use std::process::Stdio;
    let mut child = tokio::process::Command::new(engine)
        .arg("computer")
        .env("EDITR_USR_PORT", token.to_string())
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| "Couldn’t start the preview server.")?;
    let mut input = child.stdin.take().ok_or(STOPPED)?;
    use tokio::io::AsyncReadExt;
    let output = child.stdout.take().ok_or(STOPPED)?;
    let mut lines = BufReader::new(output.take((MAX_REPLY + 65_536) as u64)).lines();
    for q in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"EditR preview","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"screenshot","arguments":{}}}),
    ] {
        input
            .write_all(format!("{q}\n").as_bytes())
            .await
            .map_err(|_| STOPPED)?;
        if q.get("id").is_none() {
            continue;
        }
        let line = lines
            .next_line()
            .await
            .map_err(|_| STOPPED)?
            .ok_or(STOPPED)?;
        let r: Value = serde_json::from_str(&line).map_err(|_| STOPPED)?;
        if r["id"] != q["id"] || !r["result"].is_object() {
            return Err(STOPPED.into());
        }
        if q["id"] == 2 {
            let parts = &r["result"]["content"];
            if parts[1]["mimeType"] != "image/jpeg" || !parts[1]["data"].is_string() {
                return Err(FAILED.into());
            }
            return Ok(json!({"text":parts[0]["text"],"picture":parts[1]["data"]}));
        }
    }
    Err(STOPPED.into())
}

async fn session(engine: &Path, target: Option<Target>) -> Result<Value, String> {
    let token = Uuid::new_v4();
    let turn = Arc::new(Mutex::new(Turn::new()));
    let handler = turn.clone();
    let _server = editr_channel::Server::open(
        &format!("com.editr.usr.{token}"),
        Arc::new(move |bytes| handler.lock().unwrap().handle(bytes)),
    )
    .map_err(|_| "Couldn’t open the preview channel.")?;
    // Dropping the future on disconnect must also disarm queued blocking work.
    let grant = Arc::new(());
    let pending = Arc::downgrade(&grant);
    let capture = async {
        loop {
            match turn.lock().unwrap().state {
                Phase::Pending => break,
                Phase::Ready => {}
                _ => return Err::<Value, String>(STOPPED.into()),
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        let (frame, width, height, bytes) = tokio::task::spawn_blocking(move || {
            pending.upgrade().ok_or_else(windows::core::Error::empty)?;
            capture::take(target)
        })
        .await
        .map_err(|_| FAILED)?
        .map_err(|e| {
            if e.code().0 == 0x80070005u32 as i32 {
                "Windows denied capture. Check screenshot permissions in Windows Settings."
            } else {
                FAILED
            }
        })?;
        let reply = encode(&frame.description(width, height), &bytes);
        {
            let mut guard = turn.lock().unwrap();
            if !matches!(guard.state, Phase::Pending) {
                return Err(STOPPED.into());
            }
            guard.state = Phase::Finished(reply);
        }
        std::future::pending().await
    };
    tokio::select! {
        result = request(engine, token) => result,
        result = capture => result,
    }
}

#[tauri::command]
pub(crate) async fn computer_permissions(window: tauri::WebviewWindow) -> Result<Value, String> {
    let near = window.hwnd().ok().map(|h| h.0 as isize);
    tokio::task::spawn_blocking(move || {
        let (supported, uia) = capture::capabilities().unwrap_or_default();
        let screen = capture::screen(near.map(|h| windows::Win32::Foundation::HWND(h as _)));
        json!({"supported":supported,"automation":uia,"notepad":capture::notepad(),"screen":screen})
    })
    .await
    .map_err(|_| FAILED.into())
}
#[tauri::command]
pub(crate) fn computer_stop(preview: State<'_, Preview>) {
    preview.stop()
}

#[tauri::command]
pub(crate) async fn computer_preview(
    window: tauri::WebviewWindow,
    app: State<'_, crate::App>,
    chats: State<'_, crate::ai::app::Chats>,
    preview: State<'_, Preview>,
    approved: Value,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err(DENIED.into());
    }
    let target = if approved == "sample" {
        None
    } else {
        let t = capture::notepad().ok_or(FAILED)?;
        if approved != json!(t) {
            return Err(FAILED.into());
        }
        Some(t)
    };
    let id = Uuid::new_v4();
    let (stop, closed) = oneshot::channel();
    *preview.active.lock().unwrap() = Some((id, stop));
    // A room change invalidates this one-shot grant even though the image stays local.
    let room = chats.hub.selected();
    let changed = async {
        while chats.hub.selected() == room {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let attempt = session(&app.engine, target.clone());
    let result = tokio::select! {
        biased;
        _ = closed => Err(STOPPED.into()),
        _ = changed => Err(STOPPED.into()),
        r = tokio::time::timeout(Duration::from_secs(20), attempt) => r.unwrap_or_else(|_| Err(STOPPED.into())),
    };
    let mut active = preview.active.lock().unwrap();
    if active.as_ref().map(|a| a.0) != Some(id) {
        return Err(STOPPED.into());
    }
    active.take();
    if chats.hub.selected() != room {
        return Err(STOPPED.into());
    }
    if target.is_some_and(|t| !t.valid()) {
        return Err(FAILED.into());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    const START: &[u8] = br#"{"action":"start","tool":"screenshot","args":{}}"#;
    fn ask(t: &mut Turn, action: &str, id: Uuid) -> Value {
        serde_json::from_slice(
            &t.handle(
                json!({"action":action,"id":id.to_string()})
                    .to_string()
                    .as_bytes(),
            ),
        )
        .unwrap()
    }
    #[tokio::test]
    async fn stop_disarms_the_pending_session() {
        let preview = Preview::default();
        let (stop, receiver) = oneshot::channel();
        *preview.active.lock().unwrap() = Some((Uuid::new_v4(), stop));
        preview.stop();
        assert!(receiver.await.is_err());
    }

    #[test]
    fn rejects_input_and_bad_frames() {
        let mut t = Turn::new();
        for b in [
            &b"{"[..],
            br#"{"action":"start","tool":"click","args":{}}"#,
            br#"{"action":"start","tool":"screenshot","args":{"desktop":true}}"#,
            &vec![32; MAX_REQUEST + 1],
        ] {
            assert_eq!(t.handle(b), error(DENIED));
        }
        let mut exact = START.to_vec();
        exact.resize(MAX_REQUEST, 32);
        assert_ne!(t.handle(&exact), error(DENIED));
        assert_eq!(t.handle(START), error(DENIED));
    }
    #[test]
    fn one_reply_only_for_the_correct_turn() {
        let mut t = Turn::new();
        let id = t.id;
        t.handle(START);
        assert_eq!(ask(&mut t, "status", id)["done"], false);
        t.state = Phase::Finished(encode("sample", b"abc"));
        assert_eq!(ask(&mut t, "status", Turn::new().id)["error"], DENIED);
        assert_eq!(ask(&mut t, "status", id)["picture"], "YWJj");
        assert_eq!(ask(&mut t, "status", id)["error"], STOPPED);
    }
    #[test]
    fn expiry_and_cancel_drop_pending_frames() {
        for expired in [true, false] {
            let mut t = Turn::new();
            let id = t.id;
            t.handle(START);
            if expired {
                t.started -= LIMIT;
            } else {
                ask(&mut t, "cancel", id);
            }
            assert_eq!(ask(&mut t, "status", id)["error"], STOPPED);
            assert!(matches!(t.state, Phase::Closed));
        }
    }
    #[test]
    fn counts_json_and_base64_overhead() {
        assert_eq!(
            encode("", &vec![0; MAX_REPLY / 4 * 3]),
            error("The window is too large. Make it smaller and try again.")
        );
        assert!(encode("", &vec![0; 2_249_900]).len() > 2_999_000);
    }
}

#[cfg(test)]
#[tokio::test]
async fn local_preview_over_mcp() {
    let Some(engine) = std::env::var_os("EDITR_PREVIEW_TEST_ENGINE") else {
        return;
    };
    let preview = tokio::time::timeout(Duration::from_secs(20), session(Path::new(&engine), None))
        .await
        .unwrap()
        .unwrap();
    assert!(preview["picture"].as_str().unwrap().starts_with("/9j/"));
}
