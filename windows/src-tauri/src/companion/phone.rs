//! A phone's chats and AI permission requests, as the Mac's `Companion` serves them: the methods
//! (`requests.*`, `chats.list`, `chat.*`, `saved.continue`) and the `requests`, `chats` and `chat`
//! events. The chats and requests themselves live in the app (`ai::phone`), which hands them to
//! the server through a [`Bridge`], so the server needs nothing of Tauri.
use super::devices::Device;
use super::{Answer, Inner, Session};
use serde_json::{Value, json};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

pub type Reply = Pin<Box<dyn Future<Output = Answer> + Send>>;

/// What the app gives the server: its chats and requests, and a way to act on them.
pub trait Bridge: Send + Sync {
    /// Every waiting AI permission request, in the phone's format (see [`request`]).
    fn computer(&self, _method: &str, _p: &Value, _access: &str) -> Answer {
        Err("Computer Use is unavailable.".into())
    }
    fn requests(&self) -> Vec<Value>;
    /// Every open chat as one line each: id, title, council, live, onAir, busy, members, typing
    /// and latest.
    fn chats(&self) -> Vec<Value>;
    /// One chat's line and all of its posts (id, sender, message, date, kind); None once closed.
    fn chat(&self, id: &str) -> Option<(Value, Vec<Value>)>;
    /// Everything else, after the server checked what the device may do: `requests.answer`
    /// (id, allow, note), `requests.explain` and `requests.dismiss` (id), `chat.*` and
    /// `saved.continue` with the phone's own parameters.
    fn call(&self, method: &str, params: Value) -> Reply;
}

/// How long chat changes settle before phones hear of them, as on the Mac.
const SETTLE: Duration = Duration::from_millis(150);

/// Check an answer signed with the phone's answer key: ECDSA P-256 with SHA-256, DER encoded,
/// over `editr-answer|{id}|{allow|deny}|{note}`.
pub fn verify(message: &str, signature: &str, key: &str) -> bool {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let (Ok(raw), Ok(sig)) = (b64.decode(key.trim()), b64.decode(signature.trim())) else {
        return false;
    };
    ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_ASN1, raw)
        .verify(message.as_bytes(), &sig)
        .is_ok()
}

/// What a phone signs to allow or deny a request.
pub fn signed(id: &str, allow: bool, note: &str) -> String {
    format!(
        "editr-answer|{id}|{}|{note}",
        if allow { "allow" } else { "deny" }
    )
}

/// The posts a session hasn't been sent yet, and the newest ID among them. A chat the session
/// never read starts from its latest post, so a phone joining late hears only what's new.
fn unsent(posts: &[Value], sent: Option<u64>) -> (Vec<Value>, Option<u64>) {
    let id = |p: &Value| p["id"].as_u64().unwrap_or(0);
    let last = sent.unwrap_or_else(|| posts.last().map_or(0, |p| id(p).saturating_sub(1)));
    let fresh: Vec<Value> = posts.iter().filter(|p| id(p) > last).cloned().collect();
    let newest = fresh.last().map(id);
    (fresh, newest)
}

impl Inner {
    fn computer(&self, session: u64, method: &str, p: &Value) -> Answer {
        const NO: &str = "Check Computer Use access on your PC.";
        let state = self.state.lock().unwrap();
        let s = state.sessions.get(&session).ok_or(NO)?;
        let d = state
            .devices
            .iter()
            .find(|d| Some(&d.id) == s.device.as_ref() && d.fingerprint == s.fingerprint)
            .ok_or(NO)?;
        let access = d.access();
        match method {
            "computer.state" | "computer.stop" if access != "off" => {}
            "computer.pause" | "computer.resume" | "computer.mode" | "computer.say"
                if access == "control" => {}
            "computer.answer" if access == "control" => {
                let id = p["id"].as_str().ok_or(NO)?;
                let answer = p["answer"].as_str().ok_or(NO)?;
                if id.is_empty()
                    || id.contains('|')
                    || !matches!(answer, "once" | "chat" | "deny")
                    || !verify(
                        &format!("editr-computer|{id}|{answer}"),
                        p["signature"].as_str().unwrap_or_default(),
                        &d.answer_key,
                    )
                {
                    return Err("Invalid Computer Use answer.".into());
                }
            }
            _ => return Err(NO.into()),
        }
        self.bridge()?.computer(method, p, access)
    }
    pub(super) fn bridge(&self) -> Result<Arc<dyn Bridge>, String> {
        self.bridge
            .read()
            .unwrap()
            .clone()
            .ok_or_else(|| "EditR is still starting on your PC. Try again in a moment.".into())
    }

    /// What a device sees of the waiting requests.
    pub(super) fn requests_for(&self, device: &Device) -> Value {
        match (&device.requests[..], self.bridge()) {
            ("off", _) | (_, Err(_)) => json!([]),
            (_, Ok(bridge)) => json!(bridge.requests()),
        }
    }

    /// The counts Home shows: requests the device may see, and open chats.
    pub(super) fn counts(&self, device: &Device) -> (usize, usize) {
        let Ok(bridge) = self.bridge() else {
            return (0, 0);
        };
        let requests = if device.requests == "off" {
            0
        } else {
            bridge.requests().len()
        };
        (requests, bridge.chats().len())
    }

    /// The phone's chat and request methods; None for any other method.
    pub(super) async fn phone(
        &self,
        method: &str,
        p: &Value,
        device: &Device,
        session: u64,
    ) -> Option<Answer> {
        let text = |key: &str| p[key].as_str().map(str::to_string);
        let answer = match method {
            m if m.starts_with("computer.") => self.computer(session, m, p),
            "requests.list" => Ok(self.requests_for(device)),
            "requests.answer" => self.answer_request(p, device).await,
            "requests.explain" => match text("id").filter(|_| device.requests != "off") {
                None => Err("Choose a request.".into()),
                Some(id) => self
                    .forward(method, json!({"id": id}))
                    .await
                    .map(|_| json!({"explaining": true})),
            },
            "requests.dismiss" => match text("id").filter(|_| device.requests == "answer") {
                None => Err("Choose a request.".into()),
                Some(id) => self
                    .forward(method, json!({"id": id}))
                    .await
                    .map(|_| json!({"dismissed": true})),
            },
            "chats.list" => Ok(match (&device.chat[..], self.bridge()) {
                ("off", _) | (_, Err(_)) => json!([]),
                (_, Ok(bridge)) => json!(bridge.chats()),
            }),
            "chat.read" => self.read_chat(p, device, session),
            "saved.continue" | "chat.say" | "chat.new" | "chat.mode" | "chat.members"
            | "chat.count" | "chat.add" | "chat.remove" | "chat.allow" | "chat.member"
            | "chat.lead" | "chat.onair" | "chat.close" => {
                let refusal = match method {
                    "chat.members" if device.chat == "off" => {
                        Some("That chat was closed on your PC.")
                    }
                    "chat.members" => None,
                    _ if device.chat == "post" => None,
                    "chat.say" => Some(
                        "This phone can read chats but not post. Change that on your PC in Settings › Devices.",
                    ),
                    "chat.new" => Some("This phone can't start chats."),
                    "chat.mode" | "saved.continue" => Some("Choose a chat."),
                    _ => Some(
                        "This phone can read chats but not change them. Change that on your PC in Settings › Devices.",
                    ),
                };
                match refusal {
                    Some(message) => Err(message.into()),
                    None => self.forward(method, p.clone()).await,
                }
            }
            _ => return None,
        };
        Some(answer)
    }

    async fn forward(&self, method: &str, params: Value) -> Answer {
        self.bridge()?.call(method, params).await
    }

    async fn answer_request(&self, p: &Value, device: &Device) -> Answer {
        if device.requests != "answer" {
            return Err(
                "Answering from this phone is off. Turn it on in Settings › Devices on your PC."
                    .into(),
            );
        }
        let bridge = self.bridge()?;
        let gone = || "This request was already answered or has expired.".to_string();
        let (Some(id), Some(allow), Some(signature)) = (
            p["id"].as_str(),
            p["allow"].as_bool(),
            p["signature"].as_str(),
        ) else {
            return Err(gone());
        };
        if !bridge.requests().iter().any(|r| r["id"] == id) {
            return Err(gone());
        }
        let note = p["note"].as_str().unwrap_or("");
        if !verify(&signed(id, allow, note), signature, &device.answer_key) {
            return Err(
                "The answer wasn't confirmed with your fingerprint or face on the phone.".into(),
            );
        }
        bridge
            .call(
                "requests.answer",
                json!({"id": id, "allow": allow, "note": note}),
            )
            .await?;
        Ok(json!({"answered": true}))
    }

    fn read_chat(&self, p: &Value, device: &Device, session: u64) -> Answer {
        if device.chat == "off" {
            return Err("Chats are off for this phone.".into());
        }
        let id = p["chat"].as_str().unwrap_or("");
        let (summary, posts) = self
            .bridge()?
            .chat(id)
            .ok_or("That chat was closed on your PC.")?;
        let after = p["after"].as_u64().unwrap_or(0);
        let last = posts.last().and_then(|p| p["id"].as_u64()).unwrap_or(0);
        if let Some(s) = self.state.lock().unwrap().sessions.get_mut(&session) {
            s.sent.insert(id.to_owned(), last);
        }
        let posts: Vec<Value> = posts
            .into_iter()
            .filter(|p| p["id"].as_u64().unwrap_or(0) > after)
            .collect();
        Ok(json!({"chat": summary, "posts": posts}))
    }

    /// Tell every device that may see them the waiting requests.
    pub(super) fn requests_changed(&self) {
        self.broadcast("requests", |d| {
            (d.requests != "off").then(|| self.requests_for(d))
        });
    }

    /// Chats changed: once they settle, send each device the list, and each session the posts
    /// it hasn't had.
    pub(super) fn chats_changed(self: &Arc<Self>) {
        if self.chats_pending.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        self.handle.spawn(async move {
            tokio::time::sleep(SETTLE).await;
            me.chats_pending.store(false, Ordering::SeqCst);
            me.send_chats();
        });
    }

    pub(super) fn send_chats(&self) {
        let Ok(bridge) = self.bridge() else { return };
        let list = bridge.chats();
        self.broadcast("chats", |d| (d.chat != "off").then(|| json!(list)));
        for line in &list {
            let id = line["id"].as_str().unwrap_or("");
            let Some((_, posts)) = bridge.chat(id) else {
                continue;
            };
            self.each_session("chat", |d, session: &mut Session| {
                if d.chat == "off" {
                    return None;
                }
                let (fresh, newest) = unsent(&posts, session.sent.get(id).copied());
                let newest = newest?;
                session.sent.insert(id.to_owned(), newest);
                Some(json!({"chat": id, "posts": fresh}))
            });
        }
    }

    /// Send an event to every paired device's sessions, with what each session has been sent.
    fn each_session(
        &self,
        event: &str,
        mut data: impl FnMut(&Device, &mut Session) -> Option<Value>,
    ) {
        let mut state = self.state.lock().unwrap();
        let state = &mut *state;
        for session in state.sessions.values_mut() {
            let Some(device) = session
                .device
                .as_ref()
                .and_then(|id| state.devices.iter().find(|d| &d.id == id))
            else {
                continue;
            };
            if let Some(payload) = data(device, session) {
                let text = json!({"event": event, "data": payload}).to_string();
                let _ = session.out.send(super::Out::Text(text));
            }
        }
    }
}

/// A permission request as phones read it, with the times as ISO 8601 in UTC.
pub fn request(view: &Value, received: i64, deadline: i64) -> Value {
    json!({
        "id": view["id"], "app": view["app"], "appName": view["name"], "tool": view["tool"],
        "title": view["title"], "detail": view["detail"], "cwd": view["cwd"],
        "received": super::devices::iso8601(received), "deadline": super::devices::iso8601(deadline),
        "explanation": view["explanation"], "explaining": view["explaining"],
        "dismissed": view["dismissed"],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_signed_with_the_phone_key_are_accepted() {
        use base64::Engine;
        use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        let b64 = base64::engine::general_purpose::STANDARD;
        let key = b64.encode(pair.public_key().as_ref());
        let message = signed("r1", true, "");
        let signature = b64.encode(pair.sign(&rng, message.as_bytes()).unwrap().as_ref());
        assert!(verify(&message, &signature, &key));
        // Another request, another answer, or a note added later aren't what was signed.
        assert!(!verify(&signed("r2", true, ""), &signature, &key));
        assert!(!verify(&signed("r1", false, ""), &signature, &key));
        assert!(!verify(&signed("r1", true, "go"), &signature, &key));
        assert!(!verify(&message, "not base64!", &key));
        assert!(!verify(&message, &signature, ""));
    }

    #[test]
    fn a_session_hears_only_new_posts() {
        let posts: Vec<Value> = (1..=4).map(|id| json!({"id": id})).collect();
        // Never read: only the latest post.
        let (fresh, newest) = unsent(&posts, None);
        assert_eq!(fresh, vec![json!({"id": 4})]);
        assert_eq!(newest, Some(4));
        let (fresh, newest) = unsent(&posts, Some(2));
        assert_eq!(fresh.len(), 2);
        assert_eq!(newest, Some(4));
        assert_eq!(unsent(&posts, Some(4)), (Vec::new(), None));
        assert_eq!(unsent(&[], None), (Vec::new(), None));
    }

    #[test]
    fn requests_carry_dates_phones_parse() {
        let view = json!({"id": "a", "app": "claude", "name": "Claude Code", "tool": "Bash",
            "title": "Run ls", "detail": "ls", "cwd": "C:\\x", "explanation": null,
            "explaining": false, "dismissed": false});
        let r = request(&view, 0, 60);
        assert_eq!(r["appName"], "Claude Code");
        assert_eq!(r["received"], "1970-01-01T00:00:00Z");
        assert_eq!(r["deadline"], "1970-01-01T00:01:00Z");
    }
}
