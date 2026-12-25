//! The window's commands for EditR's on-device AI: downloading the models, and the work the Mac
//! gives Apple Intelligence (filing exports, the Inbox, branches, Suggest Sections, readable
//! titles). One piece of work runs at a time, off the window's thread; progress reaches the window
//! as `local-progress` and downloads as `local-changed`.
use super::download::{self, Asset};
use super::organizer::{self, CANCELLED, Organizer, Outcome, Vault};
use super::{Brain, models_dir};
use crate::ai::app::Chats;
use crate::ai::reorganize::{self, Choice};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

pub struct LocalApp {
    engine: PathBuf,
    handle: AppHandle,
    /// The download under way: its asset and bytes so far.
    downloading: Mutex<Option<(Asset, u64, u64)>>,
    stop_download: AtomicBool,
    /// The last download's failure, shown until the next try.
    download_error: Mutex<String>,
    /// Filing, branching or titling under way; one at a time, as the Mac's `importing`.
    busy: AtomicBool,
    cancel: AtomicBool,
    /// The connected AI that files memory imports (Settings › On-Device AI), or None for
    /// Phi-4-mini on this PC.
    import_ai: Mutex<Option<Choice>>,
}

impl LocalApp {
    pub fn new(
        handle: AppHandle,
        engine: PathBuf,
        settings: &serde_json::Map<String, Value>,
    ) -> LocalApp {
        LocalApp {
            import_ai: Mutex::new(
                settings
                    .get("importAI")
                    .and_then(|v| serde_json::from_value(v.clone()).ok()),
            ),
            engine,
            handle,
            downloading: Mutex::new(None),
            stop_download: AtomicBool::new(false),
            download_error: Mutex::new(String::new()),
            busy: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        }
    }
}

/// The engine for the vault the window has open.
struct Scoped {
    engine: PathBuf,
    scope: Vec<String>,
}
impl Vault for Scoped {
    fn run(&self, args: &[&str], input: Option<&str>) -> Result<Value, String> {
        let mut all: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        all.extend(self.scope.iter().cloned());
        crate::engine::run(&self.engine, &all, input)
    }
}

/// A connected AI answering the organizer's questions in place of Phi-4-mini: Claude, Codex,
/// Gemini, a model in LM Studio or Ollama, or the MixR council, each asked as Reorganize asks
/// them, with no tools and no access to files. Each reply is given up when the owner presses
/// Stop (the AI app is closed with it).
fn connected(handle: AppHandle, choice: Choice) -> super::Asked {
    let name = {
        let chats = handle.state::<Chats>();
        let setup = chats.hub.shared.setup.read().unwrap().clone();
        choice.name(&setup)
    };
    super::Asked::new(name, move |prompt: String| {
        let handle = handle.clone();
        let choice = choice.clone();
        tauri::async_runtime::block_on(async move {
            let chats = handle.state::<Chats>();
            let local = handle.state::<LocalApp>();
            let reply = reorganize::ask(&chats, &choice, &prompt, Arc::new(|_| {}), None);
            let stopped = async {
                while !local.cancel.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            };
            tokio::select! {
                reply = reply => reply,
                _ = stopped => Err(CANCELLED.to_owned()),
            }
        })
    })
}

/// Run one piece of work with the on-device model, or with the connected AI chosen for imports
/// when `import` is set, refusing a second while one runs.
async fn work<T: Send + 'static>(
    local: &LocalApp,
    scope: Vec<String>,
    import: bool,
    job: impl FnOnce(&Organizer, &dyn Fn(&str)) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    if local.busy.swap(true, Ordering::SeqCst) {
        return Err(format!(
            "{} is already working. Wait for it to finish, or stop it.",
            super::NAME
        ));
    }
    local.cancel.store(false, Ordering::SeqCst);
    let _ = local.handle.emit("local-changed", ());
    let engine = local.engine.clone();
    let handle = local.handle.clone();
    let connected = import
        .then(|| local.import_ai.lock().unwrap().clone())
        .flatten()
        .map(|choice| connected(handle.clone(), choice));
    let result = tauri::async_runtime::spawn_blocking(move || {
        let state: State<LocalApp> = tauri::Manager::state(&handle);
        let phi = super::shared();
        let brain: &dyn Brain = match &connected {
            Some(connected) => connected,
            None => &*phi,
        };
        let vault = Scoped { engine, scope };
        let organizer = Organizer {
            brain,
            vault: &vault,
            cancel: &state.cancel,
            ready: connected.is_some() || super::available(),
        };
        let progress = |text: &str| {
            let _ = handle.emit("local-progress", text);
        };
        job(&organizer, &progress)
    })
    .await
    .map_err(|e| e.to_string());
    local.busy.store(false, Ordering::SeqCst);
    let _ = local.handle.emit("local-progress", "");
    let _ = local.handle.emit("local-changed", ());
    result?
}

/// What's downloaded, what's downloading, and whether work is running.
#[tauri::command]
pub fn local_status(local: State<'_, LocalApp>) -> Value {
    let mut status = download::status(&models_dir());
    status["downloading"] = match *local.downloading.lock().unwrap() {
        Some((asset, done, total)) => json!({"key": asset.key(), "done": done, "total": total}),
        None => Value::Null,
    };
    status["error"] = json!(local.download_error.lock().unwrap().clone());
    status["busy"] = json!(local.busy.load(Ordering::SeqCst));
    status["name"] = json!(super::NAME);
    let brain = super::shared();
    status["adapters"] = json!(super::gpu::adapters());
    status["adapter"] = json!(brain.choice().setting());
    // What the loaded model runs on: a card's LUID, "cpu", or null when it isn't loaded.
    status["runningOn"] = match brain.running_on() {
        Some(Some(luid)) => json!(luid),
        Some(None) => json!("cpu"),
        None => Value::Null,
    };
    // Who files memory imports: the connected AI chosen, with the picker's choices, or null
    // for Phi-4-mini.
    let choice = local.import_ai.lock().unwrap().clone();
    status["importAI"] = json!(choice);
    if let Some(chats) = local.handle.try_state::<Chats>() {
        let setup = chats.hub.shared.setup.read().unwrap().clone();
        let recommended = connected_default(&setup);
        let shown = choice.clone().or_else(|| recommended.clone());
        status["importOptions"] = reorganize::options(&setup, shown.as_ref(), recommended.as_ref());
        status["importName"] = json!(choice.map(|c| c.name(&setup)));
    }
    status
}

/// The connected AI offered for imports first: Reorganize's mid-level default, but not
/// Phi-4-mini itself, which files imports without being chosen.
fn connected_default(setup: &crate::ai::setup::Setup) -> Option<Choice> {
    let mut lean = setup.clone();
    lean.lm_models.retain(|m| m != crate::ai::lmstudio::PHI);
    reorganize::default_choice(&lean, &crate::ai::tools::codex_default_model())
}

/// File memory imports with a connected AI, or with Phi-4-mini on this PC (`None`).
#[tauri::command]
pub fn local_set_import_ai(local: State<'_, LocalApp>, choice: Option<Choice>) {
    *local.import_ai.lock().unwrap() = choice.clone();
    crate::set_setting(&local.handle, "importAI", json!(choice));
    let _ = local.handle.emit("local-changed", ());
}

/// Run Phi-4-mini on another graphics card, or the processor ("auto", "cpu" or a card's LUID).
/// It moves at its next request.
#[tauri::command]
pub fn local_choose_adapter(local: State<'_, LocalApp>, choice: String) {
    let choice = super::gpu::Choice::from_setting(Some(&choice));
    super::shared().choose(choice.clone());
    crate::set_setting(&local.handle, "phiAdapter", json!(choice.setting()));
    let _ = local.handle.emit("local-changed", ());
}

/// Download one model (and the runtime it needs), with the owner's OK given in the window.
#[tauri::command]
pub async fn local_download(local: State<'_, LocalApp>, key: String) -> Result<(), String> {
    let asset = Asset::from_key(&key).ok_or("Unknown download.")?;
    {
        let mut current = local.downloading.lock().unwrap();
        if current.is_some() {
            return Err("Another download is under way.".into());
        }
        *current = Some((asset, 0, asset.size()));
    }
    local.stop_download.store(false, Ordering::SeqCst);
    local.download_error.lock().unwrap().clear();
    let _ = local.handle.emit("local-changed", ());
    let handle = local.handle.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let state: State<LocalApp> = tauri::Manager::state(&handle);
        let last = Mutex::new(std::time::Instant::now());
        download::fetch(
            asset,
            &models_dir(),
            &state.stop_download,
            &|part, done, total| {
                *state.downloading.lock().unwrap() = Some((part, done, total));
                // A few updates a second is plenty for a progress bar.
                let mut last = last.lock().unwrap();
                if last.elapsed().as_millis() > 300 || done == total {
                    *last = std::time::Instant::now();
                    let _ = handle.emit("local-changed", ());
                }
            },
        )
    })
    .await
    .map_err(|e| e.to_string())?;
    *local.downloading.lock().unwrap() = None;
    if let Err(error) = &result {
        *local.download_error.lock().unwrap() = error.clone();
    }
    let _ = local.handle.emit("local-changed", ());
    result
}

#[tauri::command]
pub fn local_stop_download(local: State<'_, LocalApp>) {
    local.stop_download.store(true, Ordering::SeqCst);
}

/// Remove a downloaded model. Phi-4-mini is unloaded first.
#[tauri::command]
pub fn local_remove(local: State<'_, LocalApp>, key: String) -> Result<(), String> {
    let asset = Asset::from_key(&key).ok_or("Unknown download.")?;
    if local.busy.load(Ordering::SeqCst) {
        return Err(format!("Wait for {} to finish first.", super::NAME));
    }
    if asset == Asset::Phi {
        super::shared().unload_if_idle(std::time::Duration::ZERO);
    }
    download::remove(asset, &models_dir())?;
    let _ = local.handle.emit("local-changed", ());
    Ok(())
}

/// Stop the work under way: filing, branching or titling, and the reply being generated.
#[tauri::command]
pub fn local_cancel(local: State<'_, LocalApp>) {
    local.cancel.store(true, Ordering::SeqCst);
    super::shared().stop.store(true, Ordering::SeqCst);
}

/// Bring in memories from an AI (Add to My Memories) or the tray's Add: file an export into
/// notes. Without the model the export waits in the Inbox, as on the Mac.
#[tauri::command]
pub async fn local_organize(
    local: State<'_, LocalApp>,
    scope: Vec<String>,
    raw: String,
    source: Option<String>,
    conversation: Option<String>,
) -> Result<String, String> {
    let outcome = work(&local, scope, true, move |organizer, progress| {
        organizer.organize(
            &raw,
            source.as_deref(),
            conversation.as_deref().unwrap_or(""),
            true,
            progress,
        )
    })
    .await;
    match outcome {
        Ok(Outcome::Organized(summary)) => Ok(summary.text()),
        Ok(Outcome::SavedToInbox(message)) => Ok(message),
        Err(e) if e == CANCELLED => Ok(String::new()),
        Err(e) => Err(e),
    }
}

/// Organize Inbox: file every export waiting there, archiving each original once filed.
#[tauri::command]
pub async fn local_organize_inbox(
    local: State<'_, LocalApp>,
    scope: Vec<String>,
    dumps: Vec<String>,
    direct: bool,
) -> Result<String, String> {
    let result = work(&local, scope, true, move |organizer, progress| {
        let mut totals = [0usize; 5];
        let mut finished = 0;
        let mut secrets = 0;
        for (i, path) in dumps.iter().enumerate() {
            let prefix = if dumps.len() == 1 {
                String::new()
            } else {
                format!("Dump {} of {}: ", i + 1, dumps.len())
            };
            let raw = organizer.vault.run(&["dumps", "read", "--path", path], None)?;
            let raw = raw["raw"].as_str().unwrap_or("").to_owned();
            let outcome = organizer
                .organize(&raw, None, "", false, &|text| progress(&format!("{prefix}{text}")))
                .map_err(|e| {
                    if e == CANCELLED { e } else { format!("Could not organize {path}. {e}") }
                })?;
            let summary = match outcome {
                Outcome::Organized(summary) => summary,
                Outcome::SavedToInbox(message) => return Ok(message),
            };
            organizer.vault.run(&["dumps", "archive", "--path", path], None)?;
            for (k, n) in [summary.facts, summary.new, summary.updated, summary.duplicate, summary.conflict]
                .into_iter()
                .enumerate()
            {
                totals[k] += n;
            }
            finished += 1;
            secrets += summary.secrets();
        }
        Ok(format!(
            "Organized {finished} inbox {}: {} memories, {} new, {} updated, {} already known, {} to resolve. {} Originals are kept in _inbox/dumps/organized.{}",
            if finished == 1 { "dump" } else { "dumps" },
            totals[0], totals[1], totals[2], totals[3], totals[4],
            if direct { "Notes saved." } else { "Changes are in the Review Queue." },
            organizer::secrets_note(secrets)
        ))
    })
    .await;
    match result {
        Err(e) if e == CANCELLED => Ok(String::new()),
        other => other,
    }
}

/// Organize Branches in the Atlas map.
#[tauri::command]
pub async fn local_organize_branches(
    local: State<'_, LocalApp>,
    scope: Vec<String>,
    direct: bool,
) -> Result<String, String> {
    if !super::available() {
        return Err(super::unavailable());
    }
    let result = work(&local, scope, false, |organizer, progress| {
        organizer.organize_branches(progress)
    })
    .await;
    match result {
        Ok(text) => Ok(text
            + if direct {
                ""
            } else {
                " Review the changes in the Review Queue."
            }),
        Err(e) if e == CANCELLED => Ok(String::new()),
        Err(e) => Err(e),
    }
}

/// Suggest Sections in a memory's Contents: a topic for each statement, by position.
#[tauri::command]
pub async fn local_suggest_sections(
    local: State<'_, LocalApp>,
    statements: Vec<String>,
    preferences: bool,
) -> Result<Value, String> {
    if !super::available() {
        return Err(format!(
            "{} You can move statements using their menus.",
            super::unavailable()
        ));
    }
    let topics = work(&local, Vec::new(), false, move |organizer, _| {
        organizer::suggested_sections(organizer.brain, organizer.cancel, &statements, preferences)
    })
    .await?;
    Ok(json!(topics))
}

#[derive(Deserialize)]
pub struct Untitled {
    id: String,
    /// A reason or commit message that hints at what changed.
    hint: String,
    /// A staged proposal rather than a commit in the history.
    proposal: bool,
}

/// Give changes short readable titles in the background, as the Mac does while its window is
/// open. Returns the IDs titled, and those that can't be, so neither is asked about again.
#[tauri::command]
pub async fn local_title_changes(
    local: State<'_, LocalApp>,
    scope: Vec<String>,
    items: Vec<Untitled>,
) -> Result<Value, String> {
    if !super::available() || items.is_empty() {
        return Ok(json!({"titled": [], "untitled": []}));
    }
    work(&local, scope, false, move |organizer, _| {
        let mut titled = Vec::new();
        let mut untitled = Vec::new();
        for item in items {
            let diff = if item.proposal {
                organizer
                    .vault
                    .run(&["proposals", "diff", "--id", &item.id], None)
                    .map(|d| {
                        d["hunks"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|h| {
                                let mark = match h["kind"].as_str() {
                                    Some("insert") => "+",
                                    Some("delete") => "-",
                                    _ => " ",
                                };
                                format!("{mark}{}", h["text"].as_str().unwrap_or(""))
                            })
                            .collect::<String>()
                    })
            } else {
                organizer
                    .vault
                    .run(&["timeline", "show", "--commit", &item.id], None)
                    .map(|d| d["diff"].as_str().unwrap_or("").to_owned())
            };
            let Ok(diff) = diff else {
                untitled.push(item.id);
                continue;
            };
            let Some(title) =
                organizer::title_for_change(organizer.brain, organizer.cancel, &diff, &item.hint)?
            else {
                untitled.push(item.id);
                continue;
            };
            let key = format!(
                "{}:{}",
                if item.proposal { "proposal" } else { "commit" },
                item.id
            );
            match organizer
                .vault
                .run(&["titles", "set", "--key", &key, "--title", &title], None)
            {
                Ok(_) => titled.push(item.id),
                Err(_) => untitled.push(item.id),
            }
        }
        Ok(json!({"titled": titled, "untitled": untitled}))
    })
    .await
    .or_else(|e| {
        if e == CANCELLED {
            Ok(json!({"titled": [], "untitled": []}))
        } else {
            Err(e)
        }
    })
}

/// The text on the clipboard, for the tray's Add Memories from Clipboard.
#[tauri::command]
pub fn clipboard_text() -> Result<String, String> {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::{HANDLE, HGLOBAL};
        use windows::Win32::System::DataExchange::{
            CloseClipboard, GetClipboardData, OpenClipboard,
        };
        use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
        use windows::Win32::System::Ole::CF_UNICODETEXT;
        OpenClipboard(None).map_err(|_| "The clipboard is in use. Try again.".to_owned())?;
        let text = (|| {
            let HANDLE(data) = GetClipboardData(u32::from(CF_UNICODETEXT.0)).ok()?;
            let global = HGLOBAL(data);
            let pointer = GlobalLock(global) as *const u16;
            if pointer.is_null() {
                return None;
            }
            let units = GlobalSize(global) / 2;
            let slice = std::slice::from_raw_parts(pointer, units);
            let end = slice.iter().position(|&u| u == 0).unwrap_or(units);
            let text = String::from_utf16_lossy(&slice[..end]);
            let _ = GlobalUnlock(global);
            Some(text)
        })();
        let _ = CloseClipboard();
        Ok(text.unwrap_or_default())
    }
    #[cfg(not(windows))]
    Err("Not on this system.".into())
}
