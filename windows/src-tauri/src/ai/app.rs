//! The chats and the AIs EditR runs as the window sees them: Tauri commands over the hub, the
//! saver that writes chats through the engine, and Set Up AIs. Every change to a chat is told to
//! the windows as `chat-changed` with the chat's ID; a saved chat as `saved-chats-changed`.
use super::council::{Budget, Leadership};
use super::hub::Hub;
use super::room::{Room, Saver, Shared};
use super::setup::{Member, Setup};
use super::tools;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use tauri::{AppHandle, Emitter, State};

pub struct Chats {
    pub hub: Hub,
    /// The memory folder chats are saved in, as the window last said.
    vault: Arc<RwLock<Option<String>>>,
    /// Settings › Connected AIs › Start new chats on air.
    starts_on_air: AtomicBool,
    handle: AppHandle,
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
            }),
        );
        let vault = Arc::new(RwLock::new(None));
        *shared.saver.write().unwrap() = Some(saver(handle.clone(), engine, vault.clone()));
        let chats = Chats {
            hub: Hub::new(shared),
            vault,
            starts_on_air: AtomicBool::new(false),
            handle: handle.clone(),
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

    pub fn starts_on_air(&self) -> bool {
        self.starts_on_air.load(Ordering::SeqCst)
    }

    /// Find the AIs on this PC and their models, and LM Studio's, then save a new roster.
    pub async fn discover(&self) {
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

/// One chat as the window shows it: its posts and council, and its AIs beside it.
#[tauri::command]
pub fn chat_show(chats: State<'_, Chats>, id: Option<String>) -> Result<Value, String> {
    let room = chats.room(id.as_deref())?;
    chats.ensure_live(&room);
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
    let hub = &chats.hub;
    match action.as_str() {
        "open" => {
            let room = hub.open();
            chats.ensure_live(&room);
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
            if room.council_on() {
                if room.council_running() {
                    return Err(
                        "The council is still answering. Wait for it, then ask again.".into(),
                    );
                }
                room.ask_council(&message);
            } else if !room.say(&message) {
                return Err("Couldn't post that message. It may be too long.".into());
            }
        }
        "mode" => room.set_council(params["council"].as_bool().unwrap_or(false)),
        "stop" => room.stop_council(),
        "count" => {
            let kind = text(&params, "kind");
            let fresh = hub
                .fresh(&kind, None)
                .ok_or("That AI isn't available on this PC.")?;
            let count = params["count"].as_u64().unwrap_or(0) as usize;
            room.set_count(&kind, count, fresh);
        }
        "add" => {
            let kind = text(&params, "kind");
            let engine = hub
                .fresh(&kind, params["model"].as_str())
                .ok_or("That AI isn't available on this PC.")?;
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
