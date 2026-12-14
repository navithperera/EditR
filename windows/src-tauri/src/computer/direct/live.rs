//! Go Live, hands-free, as the Mac's `HandsFree`: one press on Home opens a chat with the AI
//! chosen in Settings (Claude Haiku by default), EditR steps aside, and the bubble at the top of
//! the screen listens. Each thing the owner says becomes a Computer Use task on the whole screen;
//! said while a task runs, it reaches the driver at its next step. The session's requests and the
//! driver's replies are kept in a chat in the Go Live project.
use super::*;
use crate::ai::{room::Engine, tools::Kind};
use tauri::{AppHandle, Manager};

/// The project Go Live's chats are saved in, as on the Mac.
pub(crate) const PROJECT: &str = "Go Live";
const LONGEST: usize = 2000;
const ENDED: &str = "Go Live has ended.";

pub(crate) struct Live {
    room: String,
    driver: String,
    /// The settings each turn runs with: style, pointer, effort, delegation, unattended.
    template: Value,
    /// Earlier requests and replies in this session, for the driver's context.
    history: Vec<(String, String)>,
    /// What the owner said that no turn has taken yet.
    queued: Vec<String>,
    heard: String,
    reply: String,
    reply_id: u64,
    spoken: bool,
    options: Vec<String>,
    busy: bool,
}

impl Live {
    /// Adds Go Live's state to the bubble's status.
    pub(super) fn describe(&self, status: &mut Value) {
        if !status.is_object() {
            *status = json!({});
        }
        if status["running"] != true {
            status["driver"] = json!(self.driver);
            status["style"] = self.template["style"].clone();
            status["pointer"] = self.template["pointer"].clone();
            status["acting"] = json!("the screen");
            status["step"] = json!(if self.busy {
                "Getting ready…"
            } else {
                "Say what to do"
            });
        }
        status["live"] = json!({
            "heard": self.heard, "reply": self.reply, "replyId": self.reply_id, "speak": self.spoken,
            "options": self.options, "busy": self.busy,
        });
    }

    /// The task for one thing the owner said, with this session's earlier turns as context.
    fn task(&self, said: &str, approved: Value) -> Value {
        let clip = |s: &str| -> String {
            let mut t: String = s.chars().take(300).collect();
            if t.len() < s.len() {
                t.push('…');
            }
            t
        };
        let mut prompt = String::new();
        if !self.history.is_empty() {
            prompt.push_str("Earlier in this Go Live session, for context only:\n");
            for (asked, replied) in &self.history {
                prompt.push_str(&format!(
                    "The owner said: “{}”\nYou replied: {}\n",
                    clip(asked),
                    clip(replied)
                ));
            }
            prompt.push('\n');
        }
        prompt.push_str(&format!(
            "The owner says, by voice: “{said}”\n\nDo it on this PC. Keep your final message short and plain: \
             it is read aloud. If you need the owner to choose, ask one question followed by a numbered list \
             of two to six short options. If there is nothing to do on the screen, just answer."
        ));
        let t = &self.template;
        json!({
            "room": self.room, "driver": self.driver, "prompt": prompt, "approved": approved,
            "style": t["style"], "pointer": t["pointer"], "effort": t["effort"],
            "delegation": t["delegation"], "screen": true, "unattended": t["unattended"],
        })
    }

    pub(super) fn queue(&mut self, said: Vec<String>) {
        self.queued.extend(said);
    }

    /// Records a finished turn: its reply, any options in it, and the history.
    fn finish(&mut self, said: &str, reply: &str, spoken: bool) {
        self.reply = reply.to_owned();
        self.reply_id += 1;
        self.spoken = spoken;
        self.options = options(reply);
        if spoken {
            self.history.push((said.to_owned(), reply.to_owned()));
            if self.history.len() > 6 {
                self.history.remove(0);
            }
        }
    }
}

/// The options an AI asks the owner to pick from, as the Mac's `HandsFree.choices(in:)`: a
/// numbered, lettered or bulleted list in a reply that asks a question. Two to six, or none.
pub(crate) fn options(reply: &str) -> Vec<String> {
    if !reply.contains('?') {
        return vec![];
    }
    let mut out = vec![];
    for line in reply.lines() {
        let Some(rest) = marker(line.trim()) else {
            continue;
        };
        let mut option = rest.replace("**", "").trim().to_owned();
        // "Option: what it means" keeps the option.
        if let Some(colon) = option.find(':')
            && option[..colon].chars().count() <= 40
        {
            option.truncate(colon);
        }
        let option = option.trim().to_owned();
        if !option.is_empty() && option.chars().count() <= 80 {
            out.push(option);
        }
    }
    if (2..=6).contains(&out.len()) {
        out
    } else {
        vec![]
    }
}

/// The text after a list marker such as `1.`, `2)`, `-`, `•`, `a)` or `(B)`, followed by a space.
fn marker(line: &str) -> Option<&str> {
    let mut chars = line.char_indices();
    let (_, first) = chars.next()?;
    let end = if matches!(first, '-' | '*' | '•') {
        first.len_utf8()
    } else if first.is_ascii_digit() {
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 2 || !matches!(line.as_bytes().get(digits), Some(b'.' | b')')) {
            return None;
        }
        digits + 1
    } else {
        let s = line.strip_prefix('(').unwrap_or(line);
        let open = line.len() - s.len();
        let mut letters = s.chars();
        let letter = letters.next()?;
        if !matches!(letter.to_ascii_lowercase(), 'a'..='e') || letters.next() != Some(')') {
            return None;
        }
        open + 2
    };
    let rest = &line[end..];
    rest.starts_with(char::is_whitespace).then(|| rest.trim())
}

#[derive(serde::Deserialize)]
pub(crate) struct Start {
    kind: String,
    model: String,
    #[serde(default)]
    effort: String,
    style: String,
    pointer: bool,
    #[serde(default)]
    unattended: bool,
    #[serde(default)]
    delegation: Option<Value>,
}

/// The AIs Go Live can use, from the apps set up on this PC: each Claude model, and Codex's and
/// Gemini's models from their own lists.
#[tauri::command]
pub(crate) fn golive_choices(chats: State<'_, Chats>) -> Value {
    let setup = chats.hub.shared.setup.read().unwrap();
    let has = |k: Kind| setup.tools.iter().any(|t| t.kind == k);
    let mut out = vec![];
    for kind in [Kind::Claude, Kind::Codex] {
        if !has(kind) {
            continue;
        }
        for m in setup.model_choices(kind) {
            let model = m["slug"].as_str().unwrap_or_default();
            if model.is_empty() {
                continue;
            }
            let name = m["name"].as_str().unwrap_or(model);
            let name = if kind == Kind::Claude {
                format!("Claude {name}")
            } else {
                name.to_owned()
            };
            out.push(json!({"kind": kind.key(), "model": model, "name": name, "older": m["older"] == true}));
        }
    }
    if has(Kind::Gemini) {
        for m in &setup.catalog.gemini {
            out.push(json!({"kind":"gemini","model":m.slug,"name":m.name}));
        }
    }
    json!(out)
}

#[tauri::command]
pub(crate) async fn golive_start(
    window: WebviewWindow,
    chats: State<'_, Chats>,
    d: State<'_, Direct>,
    start: Start,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err(BLOCKED.into());
    }
    let busy = d.active.lock().unwrap().is_some();
    if busy || d.live.lock().unwrap().is_some() {
        return Err("Stop the current Computer Use turn first.".into());
    }
    let kind = Kind::from_key(&start.kind)
        .ok_or("Choose Claude, Codex or Gemini for Go Live in Settings › Computer Use.")?;
    if !chats
        .hub
        .shared
        .setup
        .read()
        .unwrap()
        .tools
        .iter()
        .any(|t| t.kind == kind)
    {
        return Err(format!(
            "{} isn't set up on this PC. Connect it in Settings › Connected AIs, or choose another AI for Go Live in Settings › Computer Use.",
            kind.app()
        ));
    }
    let delegation = start.delegation.unwrap_or_else(|| json!({"mode":"direct"}));
    if serde_json::from_value::<Delegation>(delegation.clone()).is_err() {
        return Err("Check Go Live's mode in Settings › Computer Use.".into());
    }
    let room = chats.hub.open();
    if !room.live() {
        room.start(false);
    }
    let engine = Engine::Command {
        kind,
        model: start.model.clone(),
        effort: start.effort.clone(),
        search: false,
    };
    room.add_seat(engine.clone());
    let driver = room
        .members()
        .into_iter()
        .rev()
        .find(|m| m.engine == engine)
        .map(|m| m.name)
        .ok_or("That AI couldn't join. Check Settings › Connected AIs.")?;
    room.name_chat("Hands-free", PROJECT);
    room.keep_history(true);
    *d.live.lock().unwrap() = Some(Live {
        room: room.id.clone(),
        driver: driver.clone(),
        template: json!({
            "style": start.style, "pointer": start.pointer, "effort": start.effort,
            "delegation": delegation, "unattended": start.unattended,
        }),
        history: vec![],
        queued: vec![],
        heard: String::new(),
        reply: String::new(),
        reply_id: 0,
        spoken: false,
        options: vec![],
        busy: false,
    });
    if let Err(e) = show_bubble(&window) {
        d.live.lock().unwrap().take();
        return Err(e.into());
    }
    // EditR steps aside: the screen is the owner's to watch, with the bubble on top.
    let _ = window.hide();
    Ok(json!({"room": room.id, "driver": driver}))
}

/// Something the owner said in Go Live: a new task, or steering for the one running.
#[tauri::command]
pub(crate) fn golive_say(window: WebviewWindow, text: String) -> Result<String, String> {
    if window.label() != "direct" {
        return Err(BLOCKED.into());
    }
    let text = text.trim().to_owned();
    if text.is_empty() || text.len() > LONGEST {
        return Err("Say that again, a little shorter.".into());
    }
    let handle = window.app_handle().clone();
    let d = handle.state::<Direct>();
    let chats = handle.state::<Chats>();
    let (room, start) = {
        let mut live = d.live.lock().unwrap();
        let l = live.as_mut().ok_or(ENDED)?;
        l.heard = text.clone();
        let running = d
            .active
            .lock()
            .unwrap()
            .clone()
            .filter(|r| !r.stopped.load(SeqCst));
        let start = if let Some(run) = running {
            run.steer.lock().unwrap().push(text.clone());
            false
        } else if l.busy {
            l.queued.push(text.clone());
            false
        } else {
            l.busy = true;
            l.options.clear();
            true
        };
        (l.room.clone(), start)
    };
    if let Some(room) = chats.hub.get(&room) {
        room.record("", &text, true, true);
    }
    if !start {
        return Ok("steer".into());
    }
    let main = handle.get_webview_window("main").ok_or(BLOCKED)?;
    tauri::async_runtime::spawn(session(handle.clone(), main, text));
    Ok("start".into())
}

/// Runs turns for what the owner said, and for anything said while they ran, until none is left.
async fn session(handle: AppHandle, main: WebviewWindow, first: String) {
    let d = handle.state::<Direct>();
    let chats = handle.state::<Chats>();
    let app = handle.state::<crate::App>();
    let mut next = Some(first);
    while let Some(said) = next.take() {
        let near = main.hwnd().ok().map(|h| h.0 as isize);
        let target = tokio::task::spawn_blocking(move || {
            capture::screen(near.map(|h| windows::Win32::Foundation::HWND(h as _)))
        })
        .await
        .ok()
        .flatten();
        let Some(task) = d
            .live
            .lock()
            .unwrap()
            .as_ref()
            .map(|l| l.task(&said, json!(target)))
        else {
            return;
        };
        let result = match serde_json::from_value::<Task>(task) {
            Ok(task) if target.is_some() => turn(&main, &app, &chats, &d, task).await,
            _ => Err(BLOCKED),
        };
        let mut live = d.live.lock().unwrap();
        let Some(l) = live.as_mut() else { return };
        let (reply, spoken) = match &result {
            Ok(reply) if !reply.trim().is_empty() => (reply.trim().to_owned(), true),
            Ok(_) => ("Done.".to_owned(), true),
            Err(reason) if *reason == CANCEL => ("Stopped.".to_owned(), false),
            Err(reason) => ((*reason).to_owned(), false),
        };
        if result.is_ok()
            && let Some(room) = chats.hub.get(&l.room)
        {
            room.record(&l.driver, &reply, false, false);
        }
        l.finish(&said, &reply, spoken);
        // Words no turn took become the next task; a stop drops them.
        let queued = std::mem::take(&mut l.queued);
        if result.is_ok() && !queued.is_empty() {
            next = Some(queued.join(" "));
        } else {
            l.busy = false;
        }
    }
}

/// Holds or resumes the running turn between actions ("pause", "continue").
#[tauri::command]
pub(crate) fn golive_hold(window: WebviewWindow, d: State<'_, Direct>, on: bool) -> bool {
    if window.label() != "direct" || d.live.lock().unwrap().is_none() {
        return false;
    }
    match d.active.lock().unwrap().as_ref() {
        Some(run) if !run.stopped.load(SeqCst) => {
            run.hold.store(on, SeqCst);
            true
        }
        _ => false,
    }
}

/// Ends Go Live: stops any turn, closes the bubble and brings EditR back.
#[tauri::command]
pub(crate) fn golive_stop(window: WebviewWindow, d: State<'_, Direct>) {
    if !matches!(window.label(), "direct" | "main") || d.live.lock().unwrap().take().is_none() {
        return;
    }
    let running = d.active.lock().unwrap().is_some();
    if running {
        // The turn's own clean-up sees Go Live has ended and brings EditR back.
        d.stop();
        return;
    }
    let handle = window.app_handle();
    if let Some(bubble) = handle.get_webview_window("direct") {
        let _ = bubble.destroy();
    }
    if let Some(main) = handle.get_webview_window("main") {
        let _ = main.show();
        let _ = main.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_read_from_a_question_with_a_list() {
        let reply = "I found two files. Which should I open?\n1. **Report.docx**: the latest\n2) Notes.txt\n";
        assert_eq!(options(reply), ["Report.docx", "Notes.txt"]);
        let bullets = "Where to?\n- Inbox\n• Drafts\n* Sent";
        assert_eq!(options(bullets), ["Inbox", "Drafts", "Sent"]);
        let letters = "Pick one?\na) Light\n(B) Dark";
        assert_eq!(options(letters), ["Light", "Dark"]);
        // No question, one option, too many, or not a list: no buttons.
        assert!(options("Done.\n1. Opened Notepad\n2. Typed hello").is_empty());
        assert!(options("Which?\n1. Only").is_empty());
        let many = "Which?\n".to_owned()
            + &(1..=7)
                .map(|n| format!("{n}. Item {n}\n"))
                .collect::<String>();
        assert!(options(&many).is_empty());
        assert!(options("Which?\n100. A\n200. B\nf) C\n-dash").is_empty());
    }

    #[test]
    fn tasks_carry_history_and_the_screen_target() {
        let mut l = Live {
            room: "r".into(),
            driver: "Claude Haiku".into(),
            template: json!({"style":"both","pointer":true,"effort":"","delegation":{"mode":"direct"},"unattended":false}),
            history: vec![],
            queued: vec![],
            heard: String::new(),
            reply: String::new(),
            reply_id: 0,
            spoken: false,
            options: vec![],
            busy: false,
        };
        let task = l.task("open notepad", json!({"screen":true}));
        assert_eq!(task["screen"], true);
        assert_eq!(task["approved"]["screen"], true);
        assert!(task["prompt"].as_str().unwrap().contains("“open notepad”"));
        assert!(!task["prompt"].as_str().unwrap().contains("Earlier"));
        for i in 0..8 {
            l.finish(&format!("ask {i}"), &format!("reply {i}"), true);
        }
        l.finish("ignored", "Stopped.", false);
        assert_eq!(l.history.len(), 6);
        assert_eq!(l.reply_id, 9);
        assert!(!l.spoken);
        let prompt = l.task("next", Value::Null)["prompt"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            prompt.contains("ask 7") && !prompt.contains("ask 1\n") && !prompt.contains("ignored")
        );
        assert!(serde_json::from_value::<Task>(l.task("x", json!({}))).is_ok());
        let mut status = Value::Null;
        l.describe(&mut status);
        assert_eq!(status["acting"], "the screen");
        assert_eq!(status["live"]["replyId"], 9);
    }
}
