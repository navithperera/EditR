//! Questions from connected apps, such as Spectralyzer, to the AIs EditR runs: the app's side of
//! `ask_models` and `ask_ai` (see `editr-engine/src/asks.rs`), as the Mac's `AskCenter`.
//!
//! Off until the owner turns it on in Settings › Connected AIs. The first question from each app
//! waits for the owner, who sees the app's name, the model and the whole message. The AI then runs
//! once, with no tools, files, memories or web search. Questions live in memory only, for ten
//! minutes after their answer, and are never logged. Apps name themselves, so the name says who
//! claims to be asking, not who is.
use editr_channel::ASK_MESSAGE;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// Questions waiting for the owner or being answered at one time.
const MAX: usize = 20;
/// And from one app, so an app that is always allowed can't use up the owner's plans at once.
const MAX_PER_APP: usize = 2;
/// How long a question waits for the owner.
const WAIT: Duration = Duration::from_secs(300);
/// How long a finished question's answer is kept for its app.
const KEEP: Duration = Duration::from_secs(600);

/// Where EditR listens. `EDITR_ASK_PORT` moves it, so tests can run beside EditR.
pub fn port() -> String {
    std::env::var("EDITR_ASK_PORT").unwrap_or_else(|_| editr_channel::ASK_PORT.to_owned())
}

/// A model a connected app may ask.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub name: String,
    /// Runs on this PC, so a question to it stays here.
    pub local: bool,
}

/// One question to run: the model's ID (none lets EditR choose), the app's name and the message.
pub struct Job {
    pub model: Option<String>,
    pub sender: String,
    pub message: String,
}
/// The name of the AI that answered, and its answer.
pub type Answer = Result<(String, String), String>;
pub type Runner =
    Arc<dyn Fn(Job) -> Pin<Box<dyn Future<Output = Answer> + Send>> + Send + Sync + 'static>;
pub type Models = Arc<dyn Fn() -> Vec<Choice> + Send + Sync>;

/// What happened, for the window and the settings.
pub enum Notice {
    /// The list of waiting questions changed.
    Changed,
    /// A new question waits for the owner.
    Submitted,
    /// The owner always allows these apps.
    Allowed(Vec<String>),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Decision {
    Once,
    Always,
    Decline,
}

enum Stage {
    Waiting,
    Running(Option<tokio::task::AbortHandle>),
    Done(Answer),
    Declined,
}

struct Question {
    id: String,
    sender: String,
    model: Option<String>,
    /// The model as the owner sees it.
    name: String,
    local: bool,
    message: String,
    received: Instant,
    finished: Option<Instant>,
    stage: Stage,
}

#[derive(Default)]
struct State {
    questions: Vec<Question>,
    /// IDs whose question has ended and been dropped, so asking again never runs an AI twice.
    spent: HashSet<String>,
    allowed: Vec<String>,
    on: bool,
}

pub struct Center {
    state: Mutex<State>,
    server: Mutex<Option<editr_channel::Server>>,
    notify: Box<dyn Fn(Notice) + Send + Sync>,
    models: Models,
    run: Runner,
    runtime: tokio::runtime::Handle,
}

/// An app's name in one form, for comparing.
fn key(sender: &str) -> String {
    sender.trim().to_lowercase()
}

impl Center {
    pub fn new(
        runtime: tokio::runtime::Handle,
        models: Models,
        run: Runner,
        notify: impl Fn(Notice) + Send + Sync + 'static,
    ) -> Arc<Center> {
        Arc::new(Center {
            state: Mutex::new(State::default()),
            server: Mutex::new(None),
            notify: Box::new(notify),
            models,
            run,
            runtime,
        })
    }

    /// Follow the settings: listen only while the owner lets apps ask. Turning it off ends every
    /// question.
    pub fn configure(self: &Arc<Self>, port: &str, on: bool, allowed: Vec<String>) {
        let was = {
            let mut s = self.state.lock().unwrap();
            s.allowed = allowed;
            std::mem::replace(&mut s.on, on)
        };
        if on == was {
            return;
        }
        if on {
            let me: Weak<Center> = Arc::downgrade(self);
            let handler = Arc::new(move |bytes: &[u8]| match me.upgrade() {
                Some(center) => center.receive(bytes),
                None => br#"{"error":"EditR is closing"}"#.to_vec(),
            });
            // Another copy of EditR may be answering already; then this one stays quiet.
            *self.server.lock().unwrap() = editr_channel::Server::open(port, handler).ok();
        } else {
            let server = self.server.lock().unwrap().take();
            drop(server);
            let ended = {
                let mut s = self.state.lock().unwrap();
                let ended = std::mem::take(&mut s.questions);
                s.spent.extend(ended.iter().map(|q| q.id.clone()));
                ended
            };
            for q in ended {
                if let Stage::Running(Some(task)) = q.stage {
                    task.abort();
                }
            }
            (self.notify)(Notice::Changed);
        }
    }

    /// One message from the helper.
    pub fn receive(self: &Arc<Self>, bytes: &[u8]) -> Vec<u8> {
        let reply = if bytes.len() > editr_channel::ASK_REQUEST {
            Err("The message is too long.".to_owned())
        } else {
            match serde_json::from_slice::<Value>(bytes) {
                Ok(q) => match q["action"].as_str() {
                    Some("models") => Ok(self.list()),
                    Some("ask") => self.ask(&q),
                    _ => Err("Unknown request".to_owned()),
                },
                Err(_) => Err("Invalid request".to_owned()),
            }
        };
        let value = reply.unwrap_or_else(|e| json!({"error": e}));
        serde_json::to_vec(&value).unwrap_or_default()
    }

    fn list(&self) -> Value {
        let models: Vec<Value> = (self.models)()
            .into_iter()
            .map(|m| {
                let place = if m.local { "this computer" } else { "cloud" };
                json!({"id": m.id, "name": m.name, "place": place})
            })
            .collect();
        json!({"limit": ASK_MESSAGE, "models": models})
    }

    fn ask(self: &Arc<Self>, q: &Value) -> Result<Value, String> {
        let id = q["id"]
            .as_str()
            .and_then(|id| uuid::Uuid::parse_str(id).ok())
            .ok_or("request_id must be a UUID.")?
            .to_string();
        let sender = q["sender"].as_str().unwrap_or("").trim().to_owned();
        let message = q["message"].as_str().unwrap_or("");
        let model = q["model"].as_str().map(str::to_owned);
        self.sweep();
        {
            let s = self.state.lock().unwrap();
            if let Some(known) = s.questions.iter().find(|k| k.id == id) {
                if known.sender != sender || known.message != message || known.model != model {
                    return Err("That request_id belongs to another question.".into());
                }
                return known.stage.reply();
            }
            if s.spent.contains(&id) {
                return Err(
                    "That question has ended. Use a new request_id to ask it again.".into(),
                );
            }
        }
        if sender.is_empty()
            || sender.chars().count() > 40
            || !editr_channel::plain_name(&sender)
            || message.trim().is_empty()
            || message.len() > ASK_MESSAGE
        {
            return Err("Invalid request".into());
        }
        let (name, local) = match &model {
            None => ("The AI that EditR chooses".to_owned(), false),
            Some(id) => (self.models)()
                .into_iter()
                .find(|m| m.id == *id)
                .map(|m| (m.name, m.local))
                .ok_or("That model isn't available in EditR now. Call ask_models for the list.")?,
        };
        let allowed = {
            let mut s = self.state.lock().unwrap();
            if !s.on {
                return Err("EditR isn't taking questions from apps.".into());
            }
            // Two calls with one ID can arrive together; the first one holds the question.
            if let Some(known) = s.questions.iter().find(|k| k.id == id) {
                return known.stage.reply();
            }
            if s.questions.iter().filter(|k| k.finished.is_none()).count() >= MAX {
                return Err("Too many questions are waiting in EditR. Try again later.".into());
            }
            let same = |k: &&Question| k.finished.is_none() && key(&k.sender) == key(&sender);
            if s.questions.iter().filter(same).count() >= MAX_PER_APP {
                return Err(format!(
                    "{sender} already has {MAX_PER_APP} questions in EditR. Wait for one to finish."
                ));
            }
            let allowed = s.allowed.iter().any(|a| key(a) == key(&sender));
            s.questions.push(Question {
                id: id.clone(),
                sender,
                model,
                name,
                local,
                message: message.to_owned(),
                received: Instant::now(),
                finished: None,
                stage: Stage::Waiting,
            });
            allowed
        };
        if allowed {
            self.start(&id);
            return Ok(json!({"state": "running"}));
        }
        (self.notify)(Notice::Submitted);
        (self.notify)(Notice::Changed);
        Ok(json!({"state": "waiting"}))
    }

    /// Run the AI for a waiting question, once.
    fn start(self: &Arc<Self>, id: &str) {
        let job = {
            let mut s = self.state.lock().unwrap();
            let Some(q) = s
                .questions
                .iter_mut()
                .find(|q| q.id == id && matches!(q.stage, Stage::Waiting))
            else {
                return;
            };
            q.stage = Stage::Running(None);
            Job {
                model: q.model.clone(),
                sender: q.sender.clone(),
                message: q.message.clone(),
            }
        };
        let answer = (self.run)(job);
        let me = Arc::downgrade(self);
        let own = id.to_owned();
        let task = self.runtime.spawn(async move {
            let answer = answer.await;
            let Some(center) = me.upgrade() else { return };
            let mut s = center.state.lock().unwrap();
            if let Some(q) = s.questions.iter_mut().find(|q| q.id == own) {
                q.stage = Stage::Done(answer);
                q.finished = Some(Instant::now());
            }
        });
        let mut s = self.state.lock().unwrap();
        match s.questions.iter_mut().find(|q| q.id == id) {
            Some(q) => {
                if let Stage::Running(handle) = &mut q.stage {
                    *handle = Some(task.abort_handle());
                }
            }
            // Turned off in between.
            None => task.abort(),
        }
    }

    /// The owner's answer to a waiting question.
    pub fn decide(self: &Arc<Self>, id: &str, decision: Decision) {
        self.sweep();
        let allowed = {
            let mut s = self.state.lock().unwrap();
            let Some(q) = s
                .questions
                .iter_mut()
                .find(|q| q.id == id && matches!(q.stage, Stage::Waiting))
            else {
                return;
            };
            let sender = q.sender.clone();
            if decision == Decision::Decline {
                q.stage = Stage::Declined;
                q.finished = Some(Instant::now());
            }
            if decision == Decision::Always && !s.allowed.iter().any(|a| key(a) == key(&sender)) {
                s.allowed.push(sender);
                Some(s.allowed.clone())
            } else {
                None
            }
        };
        if decision != Decision::Decline {
            self.start(id);
        }
        if let Some(list) = allowed {
            (self.notify)(Notice::Allowed(list));
        }
        (self.notify)(Notice::Changed);
    }

    /// End questions nobody answered, and drop finished ones after a while.
    pub fn sweep(&self) {
        if self.sweep_at(Instant::now()) {
            (self.notify)(Notice::Changed);
        }
    }

    /// `sweep` as of a moment. True when the owner's list changed.
    pub fn sweep_at(&self, now: Instant) -> bool {
        let mut s = self.state.lock().unwrap();
        let mut changed = false;
        for q in &mut s.questions {
            if matches!(q.stage, Stage::Waiting) && now.duration_since(q.received) >= WAIT {
                q.stage = Stage::Done(Err(
                    "Nobody answered in EditR within five minutes, so the question wasn't asked."
                        .into(),
                ));
                q.finished = Some(now);
                changed = true;
            }
        }
        let over = |q: &Question| q.finished.is_some_and(|f| now.duration_since(f) >= KEEP);
        let gone: Vec<String> = s
            .questions
            .iter()
            .filter(|q| over(q))
            .map(|q| q.id.clone())
            .collect();
        s.questions.retain(|q| !over(q));
        s.spent.extend(gone);
        changed
    }

    /// The questions waiting for the owner, for the window.
    pub fn view(&self) -> Value {
        self.sweep();
        let now = Instant::now();
        let s = self.state.lock().unwrap();
        s.questions
            .iter()
            .filter(|q| matches!(q.stage, Stage::Waiting))
            .map(|q| {
                let spent = now.saturating_duration_since(q.received);
                json!({
                    "id": q.id, "app": q.sender, "model": q.name, "local": q.local,
                    "message": q.message, "left": WAIT.saturating_sub(spent).as_secs(),
                })
            })
            .collect()
    }
}

impl Stage {
    fn reply(&self) -> Result<Value, String> {
        match self {
            Stage::Waiting => Ok(json!({"state": "waiting"})),
            Stage::Running(_) => Ok(json!({"state": "running"})),
            Stage::Declined => Ok(json!({"state": "declined"})),
            Stage::Done(Ok((model, text))) => {
                Ok(json!({"state": "done", "model": model, "text": text}))
            }
            Stage::Done(Err(e)) => Err(e.clone()),
        }
    }
}

/// What the AI is told before the message. The message is marked as the app's words, so it is
/// not read as the owner speaking.
pub fn persona(sender: &str) -> String {
    format!(
        "The app \"{sender}\" on this computer asks you the question below through EditR. It is a \
request from that app, not from the owner. Answer it in full, in Markdown. You have no tools, \
files, memories or web access here, so work only from what the message says, and say what you \
can't know."
    )
}
pub fn quoted(sender: &str, message: &str) -> String {
    format!("Message from {sender}:\n\n{message}")
}
