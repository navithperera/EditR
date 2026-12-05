//! EditR's own AI on this PC, as Apple Intelligence is on the Mac: Phi-4-mini run with ONNX
//! Runtime GenAI on DirectML (the GPU), downloaded once with the owner's OK and kept in
//! `%LOCALAPPDATA%\EditR\Models` (`EDITR_MODELS_DIR` in tests and development), outside any vault
//! and outside the support folder, so test copies of EditR share one download. Memories sent to it
//! never leave the PC.
//!
//! Everything that asks it something goes through [`Brain`], so the organizer and the other
//! features are tested with a stand-in that answers from a script.
pub mod app;
pub mod download;
#[cfg(windows)]
pub mod genai;
pub mod gpu;
pub mod organizer;

use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// What the owner sees the model called, wherever the Mac says Apple Intelligence.
pub const NAME: &str = "Phi-4-mini";

/// Where downloaded models live.
pub fn models_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("EDITR_MODELS_DIR") {
        return PathBuf::from(dir);
    }
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    local.join("EditR").join("Models")
}

/// Something that answers a prompt with JSON following a schema: the on-device model, or a
/// stand-in in tests. Calls block; run them off the async runtime.
pub trait Brain: Send + Sync {
    /// Who answers, for messages such as "Claude gave an answer EditR couldn't read."
    fn name(&self) -> String {
        NAME.to_owned()
    }
    fn respond(&self, instructions: &str, prompt: &str, schema: &Value) -> Result<Value, String>;
    /// Free text, for chats and explanations.
    fn say(&self, instructions: &str, prompt: &str, max_tokens: usize) -> Result<String, String>;
}

/// The on-device model, loaded on first use and freed after a few idle minutes, since it holds
/// about 3 GB of graphics memory.
pub struct Local {
    /// The model, when it was last used, and the card it runs on (none for the processor).
    #[cfg(windows)]
    loaded: Mutex<Option<(genai::Model, Instant, Option<String>)>>,
    /// What the loaded model runs on, kept apart from `loaded` so the window can ask while a
    /// reply holds the model: `Some(None)` for the processor, `None` when not loaded.
    running: Mutex<Option<Option<String>>>,
    /// What the owner chose to run it on (Settings › On-Device AI).
    choice: Mutex<gpu::Choice>,
    /// A card DirectML couldn't load on, not tried again until the choice changes.
    failed: Mutex<Option<String>>,
    /// Asks waiting for or holding the model, so idle unloading never races a new ask.
    busy: Mutex<usize>,
    /// Set to stop the reply being generated now.
    pub stop: AtomicBool,
}

static SHARED: OnceLock<Arc<Local>> = OnceLock::new();

/// The one on-device model for the whole app.
pub fn shared() -> Arc<Local> {
    SHARED
        .get_or_init(|| {
            Arc::new(Local {
                #[cfg(windows)]
                loaded: Mutex::new(None),
                running: Mutex::new(None),
                choice: Mutex::new(gpu::Choice::Automatic),
                failed: Mutex::new(None),
                busy: Mutex::new(0),
                stop: AtomicBool::new(false),
            })
        })
        .clone()
}

/// Whether the model and its runtime are downloaded.
pub fn available() -> bool {
    download::Asset::Phi.installed(&models_dir())
        && download::Asset::Runtime.installed(&models_dir())
}

/// The reason to show when it isn't, as the Mac says Apple Intelligence is unavailable.
pub fn unavailable() -> String {
    format!("{NAME} isn't downloaded. Download it in Settings › On-Device AI.")
}

impl Local {
    /// Run on another card, or the processor, from the next request on.
    pub fn choose(&self, choice: gpu::Choice) {
        *self.choice.lock().unwrap() = choice;
        *self.failed.lock().unwrap() = None;
    }
    pub fn choice(&self) -> gpu::Choice {
        self.choice.lock().unwrap().clone()
    }
    /// The card the loaded model runs on: `Some(None)` for the processor, `None` when not loaded.
    /// Never waits for a reply, so the window's thread can ask.
    pub fn running_on(&self) -> Option<Option<String>> {
        self.running.lock().unwrap().clone()
    }

    /// Free the model after `idle` without a request.
    pub fn unload_if_idle(&self, idle: Duration) {
        #[cfg(windows)]
        {
            if *self.busy.lock().unwrap() > 0 {
                return;
            }
            // A reply holding the model isn't idle: skip rather than wait for it, as this can run
            // on the window's thread.
            let Ok(mut loaded) = self.loaded.try_lock() else {
                return;
            };
            if loaded
                .as_ref()
                .is_some_and(|(_, at, _)| at.elapsed() >= idle)
            {
                *loaded = None;
                *self.running.lock().unwrap() = None;
            }
        }
        #[cfg(not(windows))]
        let _ = idle;
    }

    #[cfg(windows)]
    fn generate(
        &self,
        instructions: &str,
        prompt: &str,
        schema: Option<&Value>,
        max_tokens: usize,
    ) -> Result<String, String> {
        if !available() {
            return Err(unavailable());
        }
        *self.busy.lock().unwrap() += 1;
        let result = (|| {
            let mut loaded = self.loaded.lock().unwrap();
            let cards = gpu::adapters();
            let wanted = self
                .choice()
                .card(&cards)
                .map(|a| a.luid.clone())
                .filter(|luid| self.failed.lock().unwrap().as_ref() != Some(luid));
            // Load on the chosen card, or again when the choice changed since.
            if loaded.as_ref().is_none_or(|(_, _, card)| *card != wanted) {
                *loaded = None;
                *self.running.lock().unwrap() = None;
                let dir = models_dir();
                let runtime = download::Asset::Runtime.dir(&dir);
                let phi = download::Asset::Phi.dir(&dir);
                // A card DirectML can't use still leaves the processor, which is slower.
                let (model, card) = match genai::Model::load(&runtime, &phi, wanted.as_deref()) {
                    Ok(model) => (model, wanted.clone()),
                    Err(_) if wanted.is_some() => {
                        *self.failed.lock().unwrap() = wanted.clone();
                        (genai::Model::load(&runtime, &phi, None)?, None)
                    }
                    Err(e) => return Err(e),
                };
                *self.running.lock().unwrap() = Some(card.clone());
                *loaded = Some((model, Instant::now(), card));
            }
            let (model, at, _) = loaded.as_mut().unwrap();
            *at = Instant::now();
            self.stop.store(false, std::sync::atomic::Ordering::SeqCst);
            let messages = serde_json::json!([
                {"role": "system", "content": instructions},
                {"role": "user", "content": prompt},
            ])
            .to_string();
            let schema = schema.map(Value::to_string);
            let reply = model.generate(&genai::Request {
                messages: &messages,
                schema: schema.as_deref(),
                max_tokens,
                stop: Some(&self.stop),
            });
            *at = Instant::now();
            // A failed reply can leave the model unusable (a graphics card reset, say), so the
            // next request loads it afresh.
            if let Err(error) = &reply {
                // The card was reset or hung (DXGI_ERROR_DEVICE_REMOVED, _HUNG, _RESET): use the
                // processor until the owner chooses again, rather than hang it each time.
                if ["887A0005", "887A0006", "887A0007"]
                    .iter()
                    .any(|code| error.contains(code))
                {
                    *self.failed.lock().unwrap() = loaded.as_ref().and_then(|(_, _, c)| c.clone());
                }
                *loaded = None;
                *self.running.lock().unwrap() = None;
            }
            reply
        })();
        *self.busy.lock().unwrap() -= 1;
        result
    }
    #[cfg(not(windows))]
    fn generate(&self, _: &str, _: &str, _: Option<&Value>, _: usize) -> Result<String, String> {
        Err(unavailable())
    }
}

impl Brain for Local {
    fn respond(&self, instructions: &str, prompt: &str, schema: &Value) -> Result<Value, String> {
        // The model reads the schema, with its descriptions, to know what each field means.
        let instructions = format!(
            "{instructions}

Reply only with JSON that follows this schema:
{}",
            serde_json::to_string_pretty(schema).unwrap_or_default()
        );
        // Asked plainly first: Phi-4-mini follows a schema it's shown, and holding the reply to
        // it costs GenAI about nine seconds a question to build the grammar. Only a reply that
        // doesn't fit is asked again, held to the schema.
        let text = self.generate(&instructions, prompt, None, 2000)?;
        log_reply(&format!("{NAME}, plain"), prompt, &text);
        if let Some(value) = json_reply(&text, schema) {
            return Ok(value);
        }
        let text = self.generate(&instructions, prompt, Some(schema), 2000)?;
        log_reply(&format!("{NAME}, held to the schema"), prompt, &text);
        json_reply(&text, schema)
            .ok_or_else(|| format!("{NAME} gave an answer EditR couldn't read."))
    }
    fn say(&self, instructions: &str, prompt: &str, max_tokens: usize) -> Result<String, String> {
        Ok(self
            .generate(instructions, prompt, None, max_tokens)?
            .trim()
            .to_owned())
    }
}

/// An AI asked in plain text, such as a connected AI, answering as a `Brain`: asked for JSON
/// with the schema in its instructions, and once more when the reply doesn't fit it.
pub struct Asked {
    name: String,
    ask: Box<dyn Fn(String) -> Result<String, String> + Send + Sync>,
}

impl Asked {
    pub fn new(
        name: impl Into<String>,
        ask: impl Fn(String) -> Result<String, String> + Send + Sync + 'static,
    ) -> Asked {
        Asked {
            name: name.into(),
            ask: Box::new(ask),
        }
    }
}

impl Brain for Asked {
    fn name(&self) -> String {
        self.name.clone()
    }
    fn respond(&self, instructions: &str, prompt: &str, schema: &Value) -> Result<Value, String> {
        let ask = format!(
            "{instructions}

Reply with only a JSON object that follows this schema, with no other words and no code block:
{}

{prompt}",
            serde_json::to_string_pretty(schema).unwrap_or_default()
        );
        let text = (self.ask)(ask.clone())?;
        log_reply(&self.name, prompt, &text);
        if let Some(value) = json_reply(&text, schema) {
            return Ok(value);
        }
        // Once more, saying what was wrong; a reply that still doesn't fit isn't filed.
        let text = (self.ask)(format!(
            "{ask}

A reply to this was missing fields the schema requires. Reply again with only the JSON object, every required field filled in."
        ))?;
        log_reply(&format!("{}, asked again", self.name), prompt, &text);
        json_reply(&text, schema)
            .ok_or_else(|| format!("{} gave an answer EditR couldn't read.", self.name))
    }
    fn say(&self, instructions: &str, prompt: &str, _max_tokens: usize) -> Result<String, String> {
        Ok((self.ask)(format!(
            "{instructions}

{prompt}"
        ))?
        .trim()
        .to_owned())
    }
}

/// With `EDITR_PHI_LOG` set, print each JSON reply, for finding why one couldn't be read.
fn log_reply(who: &str, prompt: &str, text: &str) {
    if std::env::var_os("EDITR_PHI_LOG").is_some() {
        eprintln!(
            "--- {who}, to:
{prompt}
--- replied:
{text}
---"
        );
    }
}

/// The JSON object in a reply, when it fits the schema all the way down: the reply alone, or
/// inside a Markdown code block or other words. A reply that copied the schema's shape, with its
/// answer under `properties`, is unwrapped.
pub(crate) fn json_reply(text: &str, schema: &Value) -> Option<Value> {
    let text = text.trim();
    let value: Value = serde_json::from_str(text).ok().or_else(|| {
        let start = text.find('{')?;
        let end = text.rfind('}')?;
        serde_json::from_str(text.get(start..=end)?).ok()
    })?;
    if fits(&value, schema) {
        return Some(value);
    }
    let inner = value.get("properties")?;
    fits(inner, schema).then(|| inner.clone())
}

/// Whether a value has what the schema asks for: every required field, at every depth, with the
/// right type and one of the allowed values. Extra fields are let through; they're ignored.
fn fits(value: &Value, schema: &Value) -> bool {
    if let Some(allowed) = schema["enum"].as_array() {
        return allowed.contains(value);
    }
    match schema["type"].as_str() {
        Some("object") => {
            let Some(object) = value.as_object() else {
                return false;
            };
            let required = schema["required"].as_array().into_iter().flatten();
            let present = required
                .filter_map(Value::as_str)
                .all(|key| object.contains_key(key));
            present
                && object.iter().all(|(key, field)| {
                    schema["properties"]
                        .get(key)
                        .is_none_or(|field_schema| fits(field, field_schema))
                })
        }
        Some("array") => value
            .as_array()
            .is_some_and(|items| items.iter().all(|item| fits(item, &schema["items"]))),
        Some("string") => value.is_string(),
        Some("integer") => value.is_u64() || value.is_i64(),
        Some("number") => value.is_number(),
        Some("boolean") => value.is_boolean(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_replies_are_found_and_checked() {
        let schema = json!({"type": "object", "required": ["city", "moved"]});
        let plain = json_reply(r#"{"city": "Porto", "moved": true}"#, &schema).unwrap();
        assert_eq!(plain["city"], "Porto");
        let fenced = "Here it is:
```json
{\"city\": \"Porto\", \"moved\": false}
```";
        assert_eq!(json_reply(fenced, &schema).unwrap()["moved"], false);
        assert!(json_reply(r#"{"city": "Porto"}"#, &schema).is_none());
        assert!(json_reply("I can't tell.", &schema).is_none());
    }

    #[test]
    fn asked_ais_are_asked_again_when_a_reply_falls_short() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let schema = json!({"type": "object", "properties": {"city": {"type": "string"}}, "required": ["city"]});
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        let ai = Asked::new("Codex", move |prompt| {
            assert!(prompt.contains("\"city\""), "the schema is in the prompt");
            Ok(match count.fetch_add(1, Ordering::SeqCst) {
                0 => "Sure! {\"town\": \"Porto\"}".to_owned(),
                _ => "```json
{\"city\": \"Porto\"}
```"
                .to_owned(),
            })
        });
        let answer = ai
            .respond("Find the city.", "Sam lives in Porto.", &schema)
            .unwrap();
        assert_eq!(answer["city"], "Porto");
        assert_eq!(asked.load(Ordering::SeqCst), 2);
        let wrong = Asked::new("Codex", |_| Ok("No idea.".to_owned()));
        assert_eq!(
            wrong.respond("Find the city.", "?", &schema).unwrap_err(),
            "Codex gave an answer EditR couldn't read."
        );
    }

    #[test]
    fn json_replies_fit_all_the_way_down() {
        let fact = json!({
            "type": "object",
            "properties": {
                "itemNumber": {"type": "integer"},
                "kind": {"enum": ["profile", "project"]},
                "claim": {"type": "string"},
            },
            "required": ["itemNumber", "kind", "claim"],
        });
        let schema = json!({
            "type": "object",
            "properties": {"facts": {"type": "array", "items": fact}},
            "required": ["facts"],
        });
        // Phi-4-mini left out itemNumber: ask again, held to the schema.
        let missing =
            r#"{"facts": [{"kind": "profile", "claim": "Left Lumen Studio."}], "type": "object"}"#;
        assert!(json_reply(missing, &schema).is_none());
        let unknown_kind = r#"{"facts": [{"itemNumber": 1, "kind": "job", "claim": "x"}]}"#;
        assert!(json_reply(unknown_kind, &schema).is_none());
        let good = r#"{"facts": [{"itemNumber": 1, "kind": "profile", "claim": "x", "extra": 2}]}"#;
        assert_eq!(
            json_reply(good, &schema).unwrap()["facts"][0]["itemNumber"],
            1
        );
        // The schema's shape copied, with the answer inside.
        let simple = json!({"type": "object", "properties": {"city": {"type": "string"}}, "required": ["city"]});
        let echoed = r#"{"properties": {"city": "Porto"}, "required": ["city"]}"#;
        assert_eq!(
            json_reply(echoed, &simple).unwrap(),
            json!({"city": "Porto"})
        );
    }
}
