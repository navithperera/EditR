//! The Chat tab's open chats, as on the Mac (`ChatHub`). Each is a room with the AIs EditR runs
//! and any AI chats invited in, and a council that answers in it in Council mode. Several can run
//! at once. They outlive the window when EditR stays in the tray, and end when EditR quits.
use super::room::{Room, Shared};
use serde_json::Value;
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
}
