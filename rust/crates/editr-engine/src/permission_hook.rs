//! `editr-engine permission-hook --app <app>`: hand an AI app's permission request to EditR and
//! print the owner's answer. It never fails the app: with EditR closed, no answer in time or
//! any error, it prints nothing (Antigravity: "ask"), and the app shows its own prompt.
use editr_engine::permissions::{Request, normalize, output, passthrough};
use serde_json::{Value, json};
use std::io::Read;
use std::time::{Duration, Instant};

const PORT: &str = "com.editr.permissions";

/// Where EditR listens. On Windows `EDITR_PERMISSIONS_PORT` moves it, so the app's tests can run
/// beside EditR; the Mac always uses `PORT`.
fn port() -> String {
    if cfg!(windows) {
        std::env::var("EDITR_PERMISSIONS_PORT").unwrap_or_else(|_| PORT.to_owned())
    } else {
        PORT.to_owned()
    }
}

pub fn run(app: &str) {
    let mut raw = String::new();
    let _ = std::io::stdin().take(1 << 20).read_to_string(&mut raw);
    let input: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    // EditR's own explainer runs these apps; their requests never come back to EditR.
    let answer = if std::env::var_os("EDITR_EXPLAINING").is_some() {
        None
    } else {
        match normalize(app, &input) {
            Some(request) => ask(&request).ok().flatten(),
            None => {
                if let Some(text) = passthrough(app) {
                    println!("{text}");
                }
                return;
            }
        }
    };
    if let Some(text) = output(
        app,
        answer.as_ref().map(|(allow, note)| (*allow, note.as_str())),
    ) {
        println!("{text}");
    }
}

/// Show the request in EditR and wait for Allow or Deny, up to the owner's wait setting.
fn ask(r: &Request) -> anyhow::Result<Option<(bool, String)>> {
    let port = port();
    let send = |payload: Value| crate::wavr::send(&port, payload, 2.0);
    let reply = send(
        json!({"action": "submit", "app": r.app, "tool": r.tool, "title": r.title,
        "detail": r.detail, "cwd": r.cwd, "session": r.session}),
    )?;
    let id = reply["id"].as_str().unwrap_or_default().to_owned();
    let wait = reply["wait"].as_u64().unwrap_or(60).clamp(5, 300);
    let deadline = Instant::now() + Duration::from_secs(wait);
    loop {
        std::thread::sleep(Duration::from_millis(400));
        let status = send(json!({"action": "status", "id": id}))?;
        match status["decision"].as_str() {
            Some("allow") => return Ok(Some((true, String::new()))),
            Some("deny") => {
                return Ok(Some((
                    false,
                    status["note"].as_str().unwrap_or("").to_owned(),
                )));
            }
            // Dismissed in EditR, or EditR restarted: let the app ask.
            Some("none") => return Ok(None),
            _ => {}
        }
        if Instant::now() >= deadline {
            let _ = send(json!({"action": "withdraw", "id": id}));
            return Ok(None);
        }
    }
}
