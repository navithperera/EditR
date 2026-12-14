//! Phones' way into the chats and permission requests: the companion server's [`Bridge`], which
//! hands it the open chats and waiting requests and does what a phone asks once the server has
//! checked that the phone may.
use super::app::Chats;
use super::permissions::Center;
use crate::companion::phone::{Bridge, Reply};
use serde_json::{Value, json};
use std::sync::Arc;
use tauri::{AppHandle, Manager};

pub struct Phone {
    pub handle: AppHandle,
}

const CLOSED: &str = "That chat was closed on your PC.";

fn post(p: &super::room::Post) -> Value {
    serde_json::to_value(p).unwrap_or(Value::Null)
}

impl Phone {
    fn center(&self) -> Arc<Center> {
        self.handle.state::<Arc<Center>>().inner().clone()
    }
}

impl Bridge for Phone {
    fn computer(&self, method: &str, p: &Value, access: &str) -> Result<Value, String> {
        let direct = self.handle.state::<crate::computer::direct::Direct>();
        if matches!(method, "computer.mode" | "computer.say") {
            let chats = self.handle.state::<Chats>();
            let room = chats.hub.shown();
            if p["chat"] != room.id || room.council_on() {
                return Err("Choose the current group chat on your PC.".into());
            }
            if method == "computer.say" {
                let text = p["text"].as_str().unwrap_or_default();
                if !room.say_as(text, p["spoken"] == true) {
                    return Err("Open a live group chat and write a shorter message.".into());
                }
                // A revised instruction cannot change an already reviewed input plan.
                direct.stop();
                return Ok(json!({"posted":true}));
            }
        }
        direct.phone(method, p, access)
    }
    fn requests(&self) -> Vec<Value> {
        self.center()
            .pending()
            .iter()
            .map(super::permissions::Request::phone)
            .collect()
    }

    fn chats(&self) -> Vec<Value> {
        self.handle.state::<Chats>().hub.list()
    }

    fn chat(&self, id: &str) -> Option<(Value, Vec<Value>)> {
        let room = self.handle.state::<Chats>().hub.get(id)?;
        Some((room.summary(), room.posts().iter().map(post).collect()))
    }

    fn call(&self, method: &str, p: Value) -> Reply {
        let handle = self.handle.clone();
        let method = method.to_owned();
        Box::pin(async move {
            let text = |key: &str| p[key].as_str().unwrap_or("").to_owned();
            match method.as_str() {
                "requests.answer" => {
                    let center = handle.state::<Arc<Center>>();
                    center.answer(&text("id"), p["allow"].as_bool(), &text("note"));
                    Ok(Value::Null)
                }
                // As on the Mac, a phone's Dismiss hands the request back to the app's own prompt.
                "requests.dismiss" => {
                    handle.state::<Arc<Center>>().answer(&text("id"), None, "");
                    Ok(Value::Null)
                }
                "requests.explain" => {
                    tauri::async_runtime::spawn(super::app::explain(handle.clone(), text("id")));
                    Ok(Value::Null)
                }
                _ => chat(&handle, &method, &p).await,
            }
        })
    }
}

async fn chat(handle: &AppHandle, method: &str, p: &Value) -> Result<Value, String> {
    let chats = handle.state::<Chats>();
    let hub = &chats.hub;
    let summary = |id: &str| hub.get(id).map(|r| r.summary()).ok_or(CLOSED);
    match method {
        "chat.new" => {
            let id = chats.act(None, "open", &json!({})).await?;
            Ok(summary(id.as_str().unwrap_or(""))?)
        }
        "saved.continue" => {
            let id = p["id"].as_str().ok_or("Choose a chat.")?;
            let content = chats
                .engine(
                    vec!["chats".into(), "read".into(), "--id".into(), id.into()],
                    None,
                )
                .await?;
            let id = chats.act(None, "resume", &json!({"chat": content})).await?;
            Ok(summary(id.as_str().unwrap_or(""))?)
        }
        _ => {
            let id = p["chat"].as_str().unwrap_or("");
            let room = hub.get(id).ok_or(CLOSED)?;
            match method {
                "chat.say" => {
                    let message = p["text"].as_str().unwrap_or("").trim();
                    if message.is_empty() {
                        return Err("Write a message first.".into());
                    }
                    chats
                        .act(Some(id), "say", &json!({"text": message}))
                        .await?;
                    Ok(json!({"posted": true}))
                }
                "chat.mode" => {
                    let council = p["council"].as_bool().ok_or("Choose a chat.")?;
                    chats
                        .act(Some(id), "mode", &json!({"council": council}))
                        .await?;
                    Ok(room.summary())
                }
                "chat.members" => Ok(hub.members(&room)),
                "chat.close" => {
                    chats.act(Some(id), "close", &json!({})).await?;
                    Ok(json!({"closed": true}))
                }
                _ => {
                    let action = method.strip_prefix("chat.").unwrap_or(method);
                    chats.act(Some(id), action, p).await?;
                    Ok(hub.members(&room))
                }
            }
        }
    }
}
