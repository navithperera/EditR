//! The chats and the AIs EditR runs as the window sees them: Tauri commands over the hub, the
//! saver that writes chats through the engine, and Set Up AIs. Every change to a chat is told to
//! the windows as `chat-changed` with the chat's ID; a saved chat as `saved-chats-changed`.
use super::asks::{Center as Asks, Choice};
use super::council::{Budget, Leadership};
use super::hub::Hub;
use super::room::{Engine, Room, Saver, Shared};
use super::setup::{Member, Setup};
use super::tools;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

pub struct Chats {
    pub hub: Hub,
    /// The memory folder chats are saved in, as the window last said.
    vault: Arc<RwLock<Option<String>>>,
    /// Settings › Connected AIs › Start new chats on air.
    starts_on_air: AtomicBool,
    handle: AppHandle,
    engine: PathBuf,
    /// When the window last looked for newly installed or removed AI apps.
    looked: Mutex<Option<Instant>>,
}

/// Saves chats through `editr-engine chats save`, into the memory folder the window has open.
fn saver(handle: AppHandle, engine: PathBuf, vault: Arc<RwLock<Option<String>>>) -> Saver {
    Arc::new(move |input: Value| {
        let engine = engine.clone();
        let vault = vault.read().unwrap().clone();
        let handle = handle.clone();
        Box::pin(async move {
            let Some(vault) = vault else {
                return Err("Open a memory folder to save chats.".to_owned());
            };
            let args = vec![
                "chats".to_owned(),
                "save".to_owned(),
                "--content-stdin".to_owned(),
                "--vault-id".to_owned(),
                vault,
            ];
            let text = input.to_string();
            let saved = tokio::task::spawn_blocking(move || {
                crate::engine::run(&engine, &args, Some(&text))
            })
            .await
            .map_err(|e| e.to_string())??;
            let _ = handle.emit("saved-chats-changed", ());
            Ok(saved)
        })
    })
}

impl Chats {
    pub fn start(handle: &AppHandle, settings: &Map<String, Value>, engine: PathBuf) -> Chats {
        let target = handle.clone();
        let shared = Shared::new(
            Setup::from_settings(settings),
            tauri::async_runtime::handle().inner().clone(),
            Arc::new(move |id: &str| {
                let _ = target.emit("chat-changed", id);
                // Phones hear it too, once changes settle.
                if let Some(companion) = target.try_state::<crate::companion::Companion>() {
                    companion.chats_changed();
                }
                crate::tray_icon(&target);
            }),
        );
        let vault = Arc::new(RwLock::new(None));
        *shared.saver.write().unwrap() = Some(saver(handle.clone(), engine.clone(), vault.clone()));
        let chats = Chats {
            hub: Hub::new(shared),
            vault,
            starts_on_air: AtomicBool::new(false),
            handle: handle.clone(),
            engine,
            looked: Mutex::new(None),
        };
        chats.settings_changed(settings);
        chats
    }

    /// Follow Settings › Connected AIs: web search for new AIs, and new chats on air.
    pub fn settings_changed(&self, settings: &Map<String, Value>) {
        let flag = |key: &str, default: bool| {
            settings
                .get(key)
                .and_then(Value::as_bool)
                .unwrap_or(default)
        };
        *self.hub.shared.search_by_default.write().unwrap() = flag("aiWebSearchDefault", true);
        self.starts_on_air
            .store(flag("chatsStartOnAir", false), Ordering::SeqCst);
    }

    pub fn set_vault(&self, id: Option<String>) {
        *self.vault.write().unwrap() = id;
    }

    /// Whether the window has a memory folder open.
    pub fn has_vault(&self) -> bool {
        self.vault.read().unwrap().is_some()
    }

    /// Run an engine command on the memory folder the window has open (Reorganize, DreamR).
    pub async fn engine(
        &self,
        mut args: Vec<String>,
        input: Option<String>,
    ) -> Result<Value, String> {
        let vault = self
            .vault
            .read()
            .unwrap()
            .clone()
            .ok_or("Open a memory folder first.")?;
        args.extend(["--vault-id".to_owned(), vault]);
        let engine = self.engine.clone();
        tokio::task::spawn_blocking(move || crate::engine::run(&engine, &args, input.as_deref()))
            .await
            .map_err(|e| e.to_string())?
    }

    pub fn starts_on_air(&self) -> bool {
        self.starts_on_air.load(Ordering::SeqCst)
    }

    /// Find the AIs on this PC and their models, and LM Studio's, then save a new roster.
    pub async fn discover(&self) {
        *self.looked.lock().unwrap() = Some(Instant::now());
        let mut setup = self.hub.shared.setup.read().unwrap().clone();
        let before = setup.roster.clone();
        let dirs = tokio::task::spawn_blocking(tools::search_dirs)
            .await
            .unwrap_or_default();
        let codex = tokio::task::spawn_blocking(tools::codex_default_model)
            .await
            .unwrap_or_default();
        setup.discover(&dirs, &codex).await;
        {
            let mut shared = self.hub.shared.setup.write().unwrap();
            shared.tools = setup.tools;
            shared.catalog = setup.catalog;
            shared.lm_models = setup.lm_models;
            // The owner may have changed the roster meanwhile; only a first roster is taken.
            if shared.roster == before {
                shared.roster = setup.roster;
            }
        }
        self.save_setup();
    }

    /// While chats are shown, look every half minute for AI apps installed or removed since
    /// EditR last looked, so the AIs beside a chat stay current without a restart. The look is
    /// a cheap search for the apps; their models are asked for only when something changed.
    pub fn look_again(&self) {
        {
            let mut looked = self.looked.lock().unwrap();
            if looked.is_some_and(|at| at.elapsed() < Duration::from_secs(30)) {
                return;
            }
            *looked = Some(Instant::now());
        }
        let handle = self.handle.clone();
        tauri::async_runtime::spawn(async move {
            let found = tokio::task::spawn_blocking(|| tools::installed_in(&tools::search_dirs()))
                .await
                .unwrap_or_default();
            let chats = handle.state::<Chats>();
            let same = {
                let setup = chats.hub.shared.setup.read().unwrap();
                let paths = |tools: &[tools::Tool]| -> Vec<PathBuf> {
                    tools.iter().map(|t| t.path.clone()).collect()
                };
                paths(&found) == paths(&setup.tools)
            };
            if !same {
                chats.discover().await;
                let _ = handle.emit("chat-changed", chats.hub.shown().id.clone());
            }
        });
    }

    /// Save the roster, budget and leadership in the app's settings.
    fn save_setup(&self) {
        let values = self.hub.shared.setup.read().unwrap().to_settings();
        for (key, value) in values {
            crate::set_setting(&self.handle, key, value);
        }
        let _ = self.handle.emit("ai-setup-changed", ());
    }

    /// A chat opened in the window starts as soon as it is shown, saving as it goes.
    fn ensure_live(&self, room: &Room) {
        if !room.live() {
            room.new_chat(Vec::new(), true, self.starts_on_air());
        }
    }

    fn room(&self, id: Option<&str>) -> Result<Arc<Room>, String> {
        match id {
            Some(id) => self
                .hub
                .get(id)
                .ok_or_else(|| "That chat was closed.".to_owned()),
            None => Ok(self.hub.shown()),
        }
    }
}

fn text(params: &Value, key: &str) -> String {
    params[key].as_str().unwrap_or("").to_owned()
}

/// The open chats, for the list.
#[tauri::command]
pub fn chats_list(chats: State<'_, Chats>) -> Value {
    json!({
        "chats": chats.hub.list(),
        "shown": chats.hub.shown().id,
        "anyLive": chats.hub.any_live(),
        "anyTyping": chats.hub.any_typing(),
    })
}

/// What the tray panel shows, as the Mac's menu bar panel does: the chat on air (the one shown,
/// else any) with who is in it, or that WavR is off.
#[tauri::command]
pub fn chat_status(chats: State<'_, Chats>) -> Value {
    let shown = chats.hub.shown();
    let room = if shown.on_air() {
        Some(shown)
    } else {
        chats.hub.rooms().into_iter().find(|r| r.on_air())
    };
    let Some(room) = room else {
        return json!({"onAir": false});
    };
    let people: Vec<Value> = room
        .people()
        .into_iter()
        .filter(|p| p["name"] != super::room::OWNER)
        .collect();
    json!({"onAir": true, "chat": room.id, "people": people, "stayTuned": room.stay_tuned()})
}

/// One chat as the window shows it: its posts and council, and its AIs beside it.
#[tauri::command]
pub fn chat_show(chats: State<'_, Chats>, id: Option<String>) -> Result<Value, String> {
    let room = chats.room(id.as_deref())?;
    chats.ensure_live(&room);
    chats.look_again();
    let mut view = room.snapshot();
    view["members"] = chats.hub.members(&room);
    Ok(view)
}

/// Everything the owner does in a chat. Returns the chat's ID (a new one for `open` and
/// `resume`), or what the action gives back.
#[tauri::command]
pub async fn chat_action(
    chats: State<'_, Chats>,
    id: Option<String>,
    action: String,
    params: Value,
) -> Result<Value, String> {
    chats.act(id.as_deref(), &action, &params).await
}

impl Chats {
    /// What the window and phones do in a chat (`chat_action`).
    pub async fn act(
        &self,
        id: Option<&str>,
        action: &str,
        params: &Value,
    ) -> Result<Value, String> {
        let chats = self;
        let params = params.clone();
        let id = id.map(str::to_owned);
        let action = action.to_owned();
        let hub = &chats.hub;
        match action.as_str() {
            "open" => {
                let room = hub.open();
                chats.ensure_live(&room);
                // New chats start in the mode from Settings › Chats, Solo unless changed.
                if room.is_unused() && room.mode() == "group" {
                    let settings = crate::settings::load(&crate::settings::support_dir());
                    room.set_mode(super::levels::default_mode(&settings));
                }
                return Ok(json!(room.id));
            }
            "resume" => {
                let room = hub.resume(&params["chat"], chats.starts_on_air());
                return Ok(json!(room.id));
            }
            "select" => {
                hub.select(id.as_deref().unwrap_or(""));
                return Ok(Value::Null);
            }
            "close" => {
                hub.close(id.as_deref().unwrap_or(""));
                return Ok(Value::Null);
            }
            _ => {}
        }
        let room = chats.room(id.as_deref())?;
        if !room.live() && action != "end" {
            chats.ensure_live(&room);
        }
        let name = text(&params, "name");
        match action.as_str() {
            "say" => {
                let message = text(&params, "text");
                let spoken = params["spoken"] == true;
                if spoken && (room.council_on() || hub.shown().id != room.id) {
                    return Err("Live voice stopped because the chat changed.".into());
                }
                if room.council_on() {
                    if room.council_running() {
                        return Err(
                            "The council is still answering. Wait for it, then ask again.".into(),
                        );
                    }
                    room.ask_council(&message);
                } else if !room.say_as(&message, spoken) {
                    return Err("Couldn't post that message. It may be too long.".into());
                }
            }
            // "mode" is solo, group or council; phones from before Solo send "council" alone.
            "mode" => match params["mode"].as_str() {
                Some(mode) => room.set_mode(mode),
                None => room.set_council(params["council"].as_bool().unwrap_or(false)),
            },
            "level" => {
                let level = params["level"]
                    .as_u64()
                    .ok_or("Choose a stop on the slider.")? as usize;
                room.set_solo_level(level)?;
            }
            "stop" => room.stop_council(),
            "count" => {
                let kind = text(&params, "kind");
                let model = params["model"].as_str();
                let fresh = hub
                    .fresh(&kind, model)
                    .ok_or("That AI isn't available on this PC.")?;
                let count = params["count"].as_u64().unwrap_or(0) as usize;
                if count > room.count(&kind)
                    && let super::room::Engine::LmStudio { model } = &fresh
                {
                    super::studio::join(model).await?;
                }
                // With a model, as the picker beside each AI asks; without, as phones ask.
                match model {
                    Some(model) => room.set_model_count(&kind, model, count, fresh),
                    None => room.set_count(&kind, count, fresh),
                }
            }
            "add" => {
                let kind = text(&params, "kind");
                let engine = hub
                    .fresh(&kind, params["model"].as_str())
                    .ok_or("That AI isn't available on this PC.")?;
                if let super::room::Engine::LmStudio { model } = &engine {
                    super::studio::join(model).await?;
                }
                room.add_seat(engine);
            }
            "remove" => room.remove(&name),
            "allow" => room.allow(&name),
            "lead" => room.lead(&name),
            "member" => {
                let member = room
                    .members()
                    .into_iter()
                    .find(|m| m.name.to_lowercase() == name.to_lowercase())
                    .ok_or_else(|| format!("{name} isn't in this chat any more."))?;
                if let Some(model) = params["model"].as_str() {
                    if matches!(member.engine, super::room::Engine::LmStudio { .. }) {
                        super::studio::join(model).await?;
                    }
                    room.set_model(&member.name, model);
                } else if let super::room::Engine::Command { effort, search, .. } = &member.engine {
                    room.update(
                        &member.name,
                        params["effort"].as_str().unwrap_or(effort),
                        params["search"].as_bool().unwrap_or(*search),
                    );
                }
            }
            "onair" => {
                if params["on"].as_bool() == Some(true) {
                    room.go_on_air();
                } else {
                    room.go_off_air();
                }
            }
            "invite" => {
                room.go_on_air();
                return Ok(json!(room.invite()));
            }
            "stayTuned" => room.set_stay_tuned(params["on"].as_bool().unwrap_or(true)),
            "history" => room.keep_history(params["on"].as_bool().unwrap_or(true)),
            "draft" => room.set_draft(&text(&params, "text")),
            "dismiss" => room.dismiss_issue(),
            "save" => {
                room.save_as(&text(&params, "title"), &text(&params, "project"))
                    .await?;
            }
            "end" => room.stop(),
            other => return Err(format!("Unknown chat action: {other}")),
        }
        Ok(json!(room.id))
    }
}

/// Set Up AIs: the roster with names, models and efforts, the council's budget, and the AIs on
/// this PC. `refresh` looks for AIs again (as the Mac does when MixR opens).
#[tauri::command]
pub async fn ai_setup(chats: State<'_, Chats>, refresh: bool) -> Result<Value, String> {
    if refresh {
        chats.discover().await;
    }
    let search = chats.hub.shared.search_by_default();
    Ok(chats.hub.shared.setup.read().unwrap().view(search))
}

/// Change Set Up AIs: the whole roster (order, on and off, models, effort, web search, LM Studio
/// models added or copies removed), one AI's seats, the budget or the leadership rules.
#[tauri::command]
pub fn ai_setup_change(
    chats: State<'_, Chats>,
    action: String,
    params: Value,
) -> Result<Value, String> {
    {
        let mut setup = chats.hub.shared.setup.write().unwrap();
        match action.as_str() {
            "roster" => {
                setup.roster = serde_json::from_value::<Vec<Member>>(params["roster"].clone())
                    .map_err(|e| e.to_string())?;
            }
            "seats" => {
                let id = text(&params, "id");
                let member = setup
                    .roster
                    .iter()
                    .find(|m| m.id() == id)
                    .cloned()
                    .ok_or("That AI isn't in the list any more.")?;
                let count = params["count"].as_u64().unwrap_or(1) as usize;
                setup.roster = Setup::seated(&setup.roster, &member, count);
            }
            "budget" => {
                setup.budget = serde_json::from_value::<Budget>(params["budget"].clone())
                    .map_err(|e| e.to_string())?;
            }
            "leadership" => {
                setup.leadership =
                    serde_json::from_value::<Leadership>(params["leadership"].clone())
                        .map_err(|e| e.to_string())?;
            }
            other => return Err(format!("Unknown setup change: {other}")),
        }
    }
    chats.save_setup();
    let search = chats.hub.shared.search_by_default();
    Ok(chats.hub.shared.setup.read().unwrap().view(search))
}

// Permission requests from AI apps (see permissions.rs). The window follows
// `permissions-changed`.

type Center = Arc<super::permissions::Center>;

/// Every waiting request.
#[tauri::command]
pub fn permissions_list(center: State<'_, Center>) -> Value {
    center.view()
}

/// Allow, deny (with an optional note) or hand back (`allow` unset) a request.
#[tauri::command]
pub fn permission_answer(
    center: State<'_, Center>,
    id: String,
    allow: Option<bool>,
    note: Option<String>,
) {
    center.answer(&id, allow, note.as_deref().unwrap_or(""));
}

/// Put a request aside, as a badge beside its AI.
#[tauri::command]
pub fn permission_dismiss(center: State<'_, Center>, id: String) {
    center.dismiss(&id);
}

/// Explain a request in plain words.
#[tauri::command]
pub async fn permission_explain(handle: AppHandle, id: String) -> Result<(), String> {
    explain(handle, id).await;
    Ok(())
}

/// Settings › Connected AIs: how long apps wait, and what explains requests.
#[tauri::command]
pub fn permissions_configure(center: State<'_, Center>, wait: u64, explainer: String) {
    center.set_wait(wait);
    center.set_explainer(&explainer);
}

/// Explain a request with the explainer chosen in Settings, as the Mac does: EditR's own AI on
/// this PC (Phi-4-mini, where the Mac uses Apple Intelligence), the AI app that asked (or any
/// installed one), or an AI in the chat shown. Without Phi-4-mini downloaded, the AI apps explain.
pub async fn explain(handle: AppHandle, id: String) {
    use tauri::Manager;
    let center = handle.state::<Center>().inner().clone();
    let Some(request) = center.start_explaining(&id) else {
        return;
    };
    let chats = handle.state::<Chats>();
    let prompt = super::permissions::prompt(&request);
    let text = match center.explainer().as_str() {
        "wavr" => explain_in_chat(&chats.hub, &request, &prompt).await,
        "apple" if crate::local::available() => explain_on_device(prompt).await,
        _ => explain_with_app(&chats, &request, &prompt).await,
    };
    let text = text.unwrap_or_else(|e| format!("Couldn't explain this: {e}"));
    center.explained(&id, &text);
}

async fn explain_on_device(prompt: String) -> Result<String, String> {
    use crate::local::Brain;
    tauri::async_runtime::spawn_blocking(move || {
        crate::local::shared().say(
            "You explain what an AI coding assistant wants to do, for someone who does not write code.",
            &prompt,
            220,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

async fn explain_with_app(
    chats: &Chats,
    request: &super::permissions::Request,
    prompt: &str,
) -> Result<String, String> {
    let installed = chats.hub.shared.setup.read().unwrap().tools.clone();
    let wanted = match request.app.as_str() {
        "claude" => tools::Kind::Claude,
        "codex" => tools::Kind::Codex,
        _ => tools::Kind::Gemini,
    };
    let tool = installed
        .iter()
        .find(|t| t.kind == wanted)
        .or(installed.first())
        .ok_or("No Claude Code, Codex or Antigravity command-line tool was found on this PC.")?;
    let ask = tools::Ask {
        seconds: 120,
        ..Default::default()
    };
    tools::ask(tool, prompt, &ask).await
}

/// Ask in the chat shown, addressed to the AI that made the request when it's there.
async fn explain_in_chat(
    hub: &Hub,
    request: &super::permissions::Request,
    prompt: &str,
) -> Result<String, String> {
    let room = hub.shown();
    let people = room.people();
    if !room.live() || people.is_empty() {
        return Err("No chat has AIs in it. Add an AI to a chat, or choose another explainer in Settings › Connected AIs.".into());
    }
    let wanted = super::permissions::app_name(&request.app)
        .split(' ')
        .next()
        .unwrap_or("")
        .to_lowercase();
    let name = |p: &Value| p["name"].as_str().unwrap_or("").to_owned();
    let ai = people
        .iter()
        .find(|p| name(p).to_lowercase().contains(&wanted))
        .or_else(|| people.iter().find(|p| p["onDevice"] != true))
        .map(name)
        .ok_or("No AI is in the chat yet.")?;
    let asked = room.posts().last().map_or(0, |p| p.id);
    if !room.say(&format!("@{ai} {prompt}")) {
        return Err("Couldn't post in the chat.".into());
    }
    for _ in 0..180 {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        if let Some(reply) = room
            .posts()
            .into_iter()
            .find(|p| p.id > asked + 1 && p.sender == ai)
        {
            return Ok(reply.message);
        }
    }
    Err(format!("{ai} didn't reply in the chat within 90 seconds."))
}

// MARK: Questions from connected apps

/// The models connected apps may ask: every one EditR can run now, under the names its menus use.
pub fn ask_choices(chats: &Chats) -> Vec<Choice> {
    let servers = chats.hub.shared.setup.read().unwrap().servers.clone();
    // The local models as they are now: their servers start and stop at any time.
    let local = tauri::async_runtime::block_on(super::lmstudio::all_models(&servers));
    let setup = chats.hub.shared.setup.read().unwrap();
    choices(&setup, &local)
}

/// Each command-line AI's models, then the local ones. "Default" is left out when an AI lists its
/// models by name.
pub fn choices(setup: &Setup, local: &[String]) -> Vec<Choice> {
    let mut all = Vec::new();
    // Not Gemini: Antigravity has no switch that takes its file tools and servers away.
    for tool in setup.tools.iter().filter(|t| t.kind != tools::Kind::Gemini) {
        let models = setup.models(tool.kind);
        let named = models.iter().any(|(slug, _)| !slug.is_empty());
        for (slug, _) in models.iter().filter(|(slug, _)| !named || !slug.is_empty()) {
            let engine = asked_engine(setup, tool.kind, slug);
            all.push(Choice {
                id: format!("{}:{slug}", tool.kind.key()),
                name: setup.catalog.base_name(&engine.as_member()),
                local: false,
            });
        }
    }
    for model in local {
        let engine = Engine::LmStudio {
            model: model.clone(),
        };
        all.push(Choice {
            id: engine.kind(),
            name: setup.catalog.base_name(&engine.as_member()),
            local: true,
        });
    }
    all
}

/// A command-line AI on one model, at the effort Set Up AIs has for that AI if the model offers it,
/// and with web search off.
fn asked_engine(setup: &Setup, kind: tools::Kind, model: &str) -> Engine {
    let mut member = Engine::Command {
        kind,
        model: model.into(),
        effort: String::new(),
        search: false,
    }
    .as_member();
    if let Some(set) = setup.roster.iter().find(|m| m.engine == member.engine)
        && setup.catalog.efforts(&member).contains(&set.effort)
    {
        member.effort = set.effort.clone();
    }
    Engine::from_member(&member, false)
}

/// The AI for an ID from `choices`.
pub fn asked(setup: &Setup, id: &str) -> Option<Engine> {
    let (kind, model) = id.split_once(':')?;
    if kind == "lmstudio" {
        return Some(Engine::LmStudio {
            model: model.into(),
        });
    }
    let kind = tools::Kind::from_key(kind).filter(|k| *k != tools::Kind::Gemini)?;
    Some(asked_engine(setup, kind, model))
}

/// Ask one AI a connected app's question: no tools, files, memories or web search, and the message
/// whole. Without a model, the stop new Solo chats start on answers, as a new chat's would.
pub async fn answer_app(handle: AppHandle, job: super::asks::Job) -> super::asks::Answer {
    let chats = handle.state::<Chats>();
    let (engine, name, tool, servers) = {
        let room = chats.hub.shown();
        let (stops, start, _) = room.solo_stops();
        let setup = chats.hub.shared.setup.read().unwrap();
        let engine = match &job.model {
            Some(id) => asked(&setup, id),
            None => stops
                .get(start)
                .into_iter()
                .chain(stops.iter())
                .filter_map(|s| s.engine(false))
                .find(|e| {
                    !matches!(
                        e,
                        Engine::Command {
                            kind: tools::Kind::Gemini,
                            ..
                        }
                    )
                })
                .or_else(|| {
                    let model = setup.lm_models.first()?.clone();
                    Some(Engine::LmStudio { model })
                }),
        }
        .ok_or("EditR has no AI to ask. Set one up in Settings › Connected AIs.")?;
        let tool = match &engine {
            Engine::Command { kind, .. } => Some(
                setup
                    .tools
                    .iter()
                    .find(|t| t.kind == *kind)
                    .cloned()
                    .ok_or_else(|| format!("{} isn't installed on this PC.", kind.app()))?,
            ),
            Engine::LmStudio { .. } => None,
        };
        let name = setup.catalog.base_name(&engine.as_member());
        (engine, name, tool, setup.servers.clone())
    };
    let text = answer_with(&engine, tool.as_ref(), &servers, &job).await?;
    if text.trim().is_empty() {
        return Err(format!("{name} gave an empty answer."));
    }
    Ok((name, text.trim().to_owned()))
}

pub async fn answer_with(
    engine: &Engine,
    tool: Option<&tools::Tool>,
    servers: &super::lmstudio::Servers,
    job: &super::asks::Job,
) -> Result<String, String> {
    use super::asks::{persona, quoted};
    let (system, message) = (persona(&job.sender), quoted(&job.sender, &job.message));
    match (engine, tool) {
        (Engine::Command { model, effort, .. }, Some(tool)) => {
            let ask = tools::Ask {
                model: model.clone(),
                effort: effort.clone(),
                web_search: false,
                seconds: 600,
                alone: true,
            };
            tools::ask(tool, &format!("{system}\n\n{message}"), &ask).await
        }
        (Engine::LmStudio { model }, _) => {
            let length = super::lmstudio::Length {
                tokens: 4000,
                seconds: 600,
            };
            super::lmstudio::reply_within(servers, model, &system, &message, length)
                .await
                .map_err(|e| format!("{e} A long question may not fit in a local model."))
        }
        _ => Err("That AI isn't available.".into()),
    }
}

/// The questions waiting for the owner.
#[tauri::command]
pub fn asks_list(center: State<'_, Arc<Asks>>) -> Value {
    center.view()
}

/// The owner's answer: "once", "always" or "decline".
#[tauri::command]
pub fn asks_decide(center: State<'_, Arc<Asks>>, id: String, decision: String) {
    let decision = match decision.as_str() {
        "once" => super::asks::Decision::Once,
        "always" => super::asks::Decision::Always,
        _ => super::asks::Decision::Decline,
    };
    center.decide(&id, decision);
}

/// Whether connected apps may ask, and the apps always allowed, from the settings.
pub fn asks_settings(settings: &Map<String, Value>) -> (bool, Vec<String>) {
    let on = settings.get("asksFromApps") == Some(&Value::Bool(true));
    let allowed = settings
        .get("askAllowedApps")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    (on, allowed)
}

/// The AI apps on this PC that EditR can connect to its memories, and Claude Code's command-line
/// tool for `editr-engine connect --cli`, as the Mac's `AIConnections.refresh` finds them.
#[tauri::command]
pub async fn ai_connectable() -> Value {
    // Looked for here rather than taken from the chats' setup, which may still be looking.
    let found = tauri::async_runtime::spawn_blocking(|| tools::installed_in(&tools::search_dirs()))
        .await
        .unwrap_or_default();
    connectable(&found)
}

fn connectable(tools: &[tools::Tool]) -> Value {
    let tool = |kind: tools::Kind| tools.iter().find(|t| t.kind == kind);
    let home = std::env::var_os("EDITR_HOOKS_HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    let mut found = Vec::new();
    if tool(tools::Kind::Claude).is_some() {
        found.push("claude");
    }
    if home.join("AppData/Roaming/Claude").is_dir() || local.join("AnthropicClaude").is_dir() {
        found.push("claude-desktop");
    }
    if tool(tools::Kind::Codex).is_some() || home.join(".codex").is_dir() {
        found.push("codex");
    }
    if tool(tools::Kind::Gemini).is_some() || home.join(".gemini/config").is_dir() {
        found.push("antigravity");
    }
    json!({
        "found": found,
        "cli": tool(tools::Kind::Claude).map(|t| t.path.display().to_string()),
    })
}
