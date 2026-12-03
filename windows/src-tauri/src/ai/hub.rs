//! The Chat tab's open chats, as on the Mac (`ChatHub`). Each is a room with the AIs EditR runs
//! and any AI chats invited in, and a council that answers in it in Council mode. Several can run
//! at once. They outlive the window when EditR stays in the tray, and end when EditR quits.
use super::room::{Engine, Room, Shared};
use super::setup::Engine as SetupEngine;
use super::tools::Kind;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

pub struct Hub {
    pub shared: Arc<Shared>,
    items: Mutex<Vec<Arc<Room>>>,
    selected: Mutex<Option<String>>,
}

impl Hub {
    pub fn new(shared: Arc<Shared>) -> Hub {
        // There is always a chat, so features that post to a chat have one.
        let first = Room::new(shared.clone());
        Hub {
            shared,
            items: Mutex::new(vec![first]),
            selected: Mutex::new(None),
        }
    }

    fn changed(&self, id: &str) {
        (self.shared.notify)(id);
    }

    pub fn rooms(&self) -> Vec<Arc<Room>> {
        self.items.lock().unwrap().clone()
    }
    pub fn get(&self, id: &str) -> Option<Arc<Room>> {
        self.items
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.id == id)
            .cloned()
    }
    pub fn selected(&self) -> Option<String> {
        self.selected.lock().unwrap().clone()
    }
    pub fn select(&self, id: &str) {
        if self.get(id).is_some() {
            *self.selected.lock().unwrap() = Some(id.into());
            self.changed(id);
        }
    }
    pub fn current(&self) -> Option<Arc<Room>> {
        self.selected().and_then(|id| self.get(&id))
    }
    /// The chat shown: the selected one, else the newest.
    pub fn shown(&self) -> Arc<Room> {
        self.current()
            .unwrap_or_else(|| self.items.lock().unwrap().last().unwrap().clone())
    }

    /// Open a new chat and select it. An unused one is reused rather than piling up.
    pub fn open(&self) -> Arc<Room> {
        let room = {
            let mut items = self.items.lock().unwrap();
            match items.iter().find(|r| r.is_unused()).cloned() {
                Some(idle) => idle,
                None => {
                    let room = Room::new(self.shared.clone());
                    items.push(room.clone());
                    room
                }
            }
        };
        *self.selected.lock().unwrap() = Some(room.id.clone());
        self.changed(&room.id);
        room
    }

    /// Close a chat: stop its council and end its room. A chat that saves as it goes saves first.
    pub fn close(&self, id: &str) {
        let Some(room) = self.get(id) else { return };
        room.stop_council();
        let ending = room.clone();
        self.shared.runtime.spawn(async move { ending.end().await });
        let mut items = self.items.lock().unwrap();
        items.retain(|r| r.id != id);
        if items.is_empty() {
            items.push(Room::new(self.shared.clone()));
        }
        let last = items.last().map(|r| r.id.clone());
        drop(items);
        let mut selected = self.selected.lock().unwrap();
        if selected.as_deref() == Some(id) {
            *selected = last;
        }
        drop(selected);
        self.changed(id);
    }

    /// Continue a saved chat: in the selected chat if nothing has happened in it, otherwise in a
    /// new one.
    pub fn resume(&self, chat: &Value, on_air: bool) -> Arc<Room> {
        let room = match self.current().filter(|r| r.is_unused()) {
            Some(room) => room,
            None => self.open(),
        };
        room.resume(chat, on_air);
        *self.selected.lock().unwrap() = Some(room.id.clone());
        self.changed(&room.id);
        room
    }

    /// The room other features use (Explain, Ask connected AIs, Reorganize's council): the
    /// selected chat when AIs are in it, else any chat with AIs, else the selected or first one.
    pub fn room(&self) -> Arc<Room> {
        if let Some(current) = self.current().filter(|r| r.has_participants()) {
            return current;
        }
        let items = self.rooms();
        items
            .iter()
            .find(|r| r.has_participants())
            .cloned()
            .or_else(|| self.current())
            .unwrap_or_else(|| items[0].clone())
    }

    /// Whether any chat is on air or has AIs in it, and whether an AI is writing in one: for the
    /// tray.
    pub fn any_live(&self) -> bool {
        self.rooms()
            .iter()
            .any(|r| r.on_air() || r.has_participants())
    }
    pub fn any_typing(&self) -> bool {
        self.rooms()
            .iter()
            .any(|r| !r.typing().is_empty() || r.council_running())
    }

    /// Every open chat as one line each.
    pub fn list(&self) -> Vec<Value> {
        self.rooms().iter().map(|r| r.summary()).collect()
    }

    /// End every chat, saving those that save as they go: for quitting.
    pub async fn end_all(&self) {
        for room in self.rooms() {
            room.stop_council();
            room.end().await;
        }
    }

    /// What a new AI of this kind starts as: Set Up AIs' model and effort (or the model chosen),
    /// web search as Settings says new AIs have it. None when that AI isn't on this PC.
    pub fn fresh(&self, kind: &str, model: Option<&str>) -> Option<Engine> {
        let setup = self.shared.setup.read().unwrap();
        if let Some(listed) = kind.strip_prefix("lmstudio:") {
            return Some(Engine::LmStudio {
                model: model.unwrap_or(listed).to_owned(),
            });
        }
        let kind = Kind::from_key(kind)?;
        setup.tools.iter().find(|t| t.kind == kind)?;
        let engine = match kind {
            Kind::Claude => SetupEngine::Claude,
            Kind::Codex => SetupEngine::Codex,
            Kind::Gemini => SetupEngine::Gemini,
        };
        let set = setup.roster.iter().find(|m| m.engine == engine);
        Some(Engine::Command {
            kind,
            model: model
                .map(str::to_owned)
                .or_else(|| set.map(|m| m.model.clone()))
                .unwrap_or_default(),
            effort: set.map(|m| m.effort.clone()).unwrap_or_default(),
            search: self.shared.search_by_default(),
        })
    }

    /// Everyone in a chat, the AIs that can join it, and how to invite AI chats, as the Mac sends
    /// it to phones and as the window shows it beside the chat.
    pub fn members(&self, room: &Room) -> Value {
        let setup = self.shared.setup.read().unwrap();
        let models = |kind: Kind| -> Vec<Value> {
            setup
                .models(kind)
                .into_iter()
                .map(|(slug, name)| json!({"slug": slug, "name": name}))
                .collect()
        };
        let lm: Vec<Value> = setup
            .lm_models
            .iter()
            .map(|m| json!({"slug": m, "name": m}))
            .collect();
        let mut people = room.people();
        for row in &mut people {
            let member = &mut row["member"];
            match member["kind"].as_str().and_then(Kind::from_key) {
                Some(kind) => member["models"] = json!(models(kind)),
                None if member.is_object() => member["models"] = json!(lm),
                None => {}
            }
        }
        let mut kinds = Vec::new();
        let mut addable = Vec::new();
        for tool in &setup.tools {
            let title = match tool.kind {
                Kind::Claude => "Claude",
                Kind::Codex => "Codex",
                Kind::Gemini => "Gemini",
            };
            let key = tool.kind.key();
            kinds.push(
                json!({"key": key, "title": title, "onDevice": false, "count": room.count(key)}),
            );
            addable.push(json!({"key": key, "title": title, "models": models(tool.kind)}));
        }
        for model in &setup.lm_models {
            let engine = Engine::LmStudio {
                model: model.clone(),
            };
            let title = setup.catalog.base_name(&engine.as_member());
            kinds.push(json!({"key": engine.kind(), "title": title, "onDevice": true, "count": room.count(&engine.kind())}));
        }
        let on_air = room.on_air();
        json!({
            "chat": room.summary(), "people": people, "kinds": kinds, "addable": addable,
            "maxSeats": super::room::MAX_SEATS, "onAir": on_air,
            "invite": if on_air { room.invite() } else { String::new() },
            "removed": room.snapshot()["removed"], "lmStudio": !setup.lm_models.is_empty(),
        })
    }
}
