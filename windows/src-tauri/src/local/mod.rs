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
    fn respond(&self, instructions: &str, prompt: &str, schema: &Value) -> Result<Value, String>;
    /// Free text, for chats and explanations.
    fn say(&self, instructions: &str, prompt: &str, max_tokens: usize) -> Result<String, String>;
}

/// The on-device model, loaded on first use and freed after a few idle minutes, since it holds
/// about 3 GB of graphics memory.
pub struct Local {
    #[cfg(windows)]
    loaded: Mutex<Option<(genai::Model, Instant)>>,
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
    /// Free the model after `idle` without a request.
    pub fn unload_if_idle(&self, idle: Duration) {
        #[cfg(windows)]
        {
            if *self.busy.lock().unwrap() > 0 {
                return;
            }
            let mut loaded = self.loaded.lock().unwrap();
            if loaded.as_ref().is_some_and(|(_, at)| at.elapsed() >= idle) {
                *loaded = None;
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
            if loaded.is_none() {
                let dir = models_dir();
                let runtime = download::Asset::Runtime.dir(&dir);
                let phi = download::Asset::Phi.dir(&dir);
                // DirectML first; a PC whose graphics can't run it still works, slowly.
                let model = genai::Model::load(&runtime, &phi, true)
                    .or_else(|_| genai::Model::load(&runtime, &phi, false))?;
                *loaded = Some((model, Instant::now()));
            }
            let (model, at) = loaded.as_mut().unwrap();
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
        // Guidance only holds the reply to the schema; the model also needs to read it, with
        // its descriptions, to know what each field means.
        let instructions = format!(
            "{instructions}\n\nReply only with JSON that follows this schema:\n{}",
            serde_json::to_string_pretty(schema).unwrap_or_default()
        );
        let text = self.generate(&instructions, prompt, Some(schema), 2000)?;
        serde_json::from_str(text.trim())
            .map_err(|_| format!("{NAME} gave an answer EditR couldn't read."))
    }
    fn say(&self, instructions: &str, prompt: &str, max_tokens: usize) -> Result<String, String> {
        Ok(self
            .generate(instructions, prompt, None, max_tokens)?
            .trim()
            .to_owned())
    }
}
