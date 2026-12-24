//! EditR for Windows. The window is a web view (Svelte, in `windows/src`); this crate gives it
//! the engine, the app's settings, Windows' accent colour and Mica, a watcher on the memory
//! folder, the tray icon with its panel (the counterpart of the Mac's menu bar extra), and the
//! companion server for phones and other computers.
pub mod ai;
mod appearance;
pub mod companion;
mod computer;
mod dictation;
pub mod engine;
mod fonts;
mod frame;
pub mod local;
#[cfg(windows)]
mod parakeet;
mod settings;

use companion::{Companion, Context, Notice};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::{Effect, EffectsBuilder};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, Rect, State, Theme, WebviewUrl,
    WebviewWindowBuilder, WindowEvent,
};

struct App {
    engine: PathBuf,
    support: PathBuf,
    settings: Mutex<Map<String, Value>>,
    watcher: Mutex<Option<RecommendedWatcher>>,
    /// Closing the window keeps EditR in the tray (the engine's `enable_menu_bar_utility`).
    keep_running: AtomicBool,
    /// Counts quit requests, so a window that answered one (by staying open because a draft
    /// couldn't be saved) cancels that request's fallback.
    quit_request: AtomicU64,
}

/// Run one engine command. Arguments are passed as given; the app adds `--vault-id` itself.
#[tauri::command]
async fn engine(
    app: State<'_, App>,
    args: Vec<String>,
    input: Option<String>,
) -> Result<Value, String> {
    let path = app.engine.clone();
    tauri::async_runtime::spawn_blocking(move || engine::run(&path, &args, input.as_deref()))
        .await
        .map_err(|e| e.to_string())?
}

/// The engine's full path, for the setup code AI apps are given.
#[tauri::command]
fn engine_path(app: State<'_, App>) -> String {
    app.engine.display().to_string()
}

#[tauri::command]
fn settings_load(app: State<'_, App>) -> Map<String, Value> {
    app.settings.lock().unwrap().clone()
}

/// Save the app's settings and tell the other window (main or tray panel).
#[tauri::command]
fn settings_save(
    handle: AppHandle,
    window: tauri::WebviewWindow,
    app: State<'_, App>,
    settings: Map<String, Value>,
) -> Result<(), String> {
    // Merged into what's there: the window only knows its own keys, and the Rust side keeps
    // others in the same file (Set Up AIs' roster, budget and leadership).
    let settings = {
        let mut all = app.settings.lock().unwrap();
        all.extend(settings);
        all.clone()
    };
    settings::save(&app.support, &settings).map_err(|e| e.to_string())?;
    if let Some(companion) = handle.try_state::<Companion>() {
        companion.set_style(&settings);
    }
    if let Some(chats) = handle.try_state::<ai::app::Chats>() {
        chats.settings_changed(&settings);
    }
    if let Some(center) = handle.try_state::<std::sync::Arc<ai::permissions::Center>>() {
        center.set_auto(settings.get("explainAutomatically") == Some(&Value::Bool(true)));
    }
    if let Some(asks) = handle.try_state::<std::sync::Arc<ai::asks::Center>>() {
        let (on, allowed) = ai::app::asks_settings(&settings);
        asks.configure(&ai::asks::port(), on, allowed);
    }
    for (label, other) in handle.webview_windows() {
        if label != window.label() {
            let _ = other.emit("settings-changed", &settings);
        }
    }
    Ok(())
}

/// Change one setting from the Rust side and tell both windows.
pub(crate) fn set_setting(handle: &AppHandle, key: &str, value: Value) {
    let app = handle.state::<App>();
    let settings = {
        let mut settings = app.settings.lock().unwrap();
        if settings.get(key) == Some(&value) {
            return;
        }
        settings.insert(key.into(), value);
        settings.clone()
    };
    let _ = settings::save(&app.support, &settings);
    let _ = handle.emit("settings-changed", &settings);
}

// MARK: Devices

/// Everything Settings › Devices shows: the server, paired devices, pairing, linked computers.
#[tauri::command]
fn companion_status(companion: State<'_, Companion>) -> Value {
    let mut status = companion.status();
    status["links"] = companion.links_status();
    status
}

/// Let paired devices connect, or stop. Remembered for the next launch.
#[tauri::command]
fn companion_enable(handle: AppHandle, companion: State<'_, Companion>, on: bool) {
    companion.set_enabled(on);
    set_setting(&handle, "companionEnabled", Value::Bool(on));
}

/// Look up this PC's addresses again (Settings › Devices does every few seconds while open).
#[tauri::command]
async fn companion_refresh(handle: AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        handle.state::<Companion>().refresh_network();
    })
    .await;
}

/// The main window's view of the vault, after each refresh.
#[tauri::command]
fn companion_sync(
    handle: AppHandle,
    companion: State<'_, Companion>,
    chats: State<'_, ai::app::Chats>,
    context: Context,
) {
    chats.set_vault(context.vault_id.clone());
    companion.sync(context);
    tray_icon(&handle);
}

/// Show a pairing code for five minutes. Turns device connections on.
#[tauri::command]
fn companion_pair(handle: AppHandle, companion: State<'_, Companion>) -> String {
    let code = companion.begin_pairing();
    set_setting(&handle, "companionEnabled", Value::Bool(true));
    code
}

#[tauri::command]
fn companion_pair_end(companion: State<'_, Companion>) {
    companion.end_pairing();
}

#[tauri::command]
async fn companion_pair_confirm(companion: State<'_, Companion>) -> Result<(), String> {
    companion.confirm_pairing().await
}

/// Change what a device may do: its memory changes and whether it may approve.
#[tauri::command]
fn companion_device(
    companion: State<'_, Companion>,
    id: String,
    changes: Option<String>,
    approve: Option<bool>,
) {
    companion.update(&id, changes, approve);
}

/// Change what a phone may do with chats and AI permission requests.
#[tauri::command]
fn companion_computer(
    window: tauri::WebviewWindow,
    companion: State<'_, Companion>,
    id: String,
    access: String,
) {
    if window.label() == "main" {
        companion.set_computer(&id, access);
    }
}

#[tauri::command]
fn companion_modes(
    companion: State<'_, Companion>,
    id: String,
    chat: Option<String>,
    requests: Option<String>,
) {
    companion.set_modes(&id, chat, requests);
}

#[tauri::command]
async fn companion_level(
    companion: State<'_, Companion>,
    id: String,
    level: String,
) -> Result<(), String> {
    companion.set_level(id, level).await
}

#[tauri::command]
async fn companion_remove(companion: State<'_, Companion>, id: String) -> Result<(), String> {
    companion.remove(id).await
}

/// Pair with another computer at `host` with the code it shows; waits for its owner to confirm.
#[tauri::command]
async fn link_pair(
    companion: State<'_, Companion>,
    host: String,
    name: Option<String>,
    code: String,
) -> Result<Value, String> {
    let link = companion.link_pair(host, name, code).await?;
    serde_json::to_value(link).map_err(|e| e.to_string())
}

#[tauri::command]
fn link_forget(companion: State<'_, Companion>, id: String) {
    companion.link_forget(&id);
}

/// Look for other computers with EditR on this network while the Connect sheet is open.
#[tauri::command]
fn link_browse(companion: State<'_, Companion>, on: bool) {
    companion.browse(on);
}

/// One read from a linked computer.
#[tauri::command]
async fn link_call(
    companion: State<'_, Companion>,
    id: String,
    method: String,
    params: Value,
) -> Result<Value, String> {
    companion.link_call(id, method, params).await
}

/// Every note a linked computer shares with this PC, read into memory for Add or Replace.
#[tauri::command]
async fn link_notes(
    companion: State<'_, Companion>,
    id: String,
    cap: Option<String>,
) -> Result<Vec<Value>, String> {
    companion.link_notes(id, cap).await
}

/// Let AIs on this PC read a linked computer's memories while its screen is open, or stop.
#[tauri::command]
fn link_share(companion: State<'_, Companion>, id: Option<String>, closing: Option<String>) {
    companion.link_share(id.as_deref(), closing.as_deref());
}

/// Google Drive for desktop's folder, when it's there, for the first-run screen's button.
#[tauri::command]
fn google_drive() -> Option<String> {
    let profile = std::env::var_os("USERPROFILE").map(PathBuf::from);
    [
        Some(PathBuf::from(r"G:\My Drive")),
        profile.as_ref().map(|p| p.join("My Drive")),
        profile.map(|p| p.join("Google Drive")),
    ]
    .into_iter()
    .flatten()
    .find(|p| p.is_dir())
    .map(|p| p.display().to_string())
}

/// What the Native style needs from Windows.
#[derive(serde::Serialize)]
struct System {
    accent: Option<u32>,
    mica: bool,
}

#[tauri::command]
fn system() -> System {
    System {
        accent: appearance::system_accent(),
        mica: appearance::mica_available(),
    }
}

/// Match the window to the style: Mica (or Acrylic for the tray panel) behind Native, the style's
/// own canvas otherwise, and the title bar, Mica and the page in light or dark. `dark` is `None`
/// for the System appearance: the window then follows Windows' app mode itself, and the page
/// hears Windows' changes through `prefers-color-scheme`.
#[tauri::command]
fn window_style(
    window: tauri::WebviewWindow,
    native: bool,
    dark: Option<bool>,
) -> Result<(), String> {
    window
        .set_theme(dark.map(|dark| if dark { Theme::Dark } else { Theme::Light }))
        .map_err(|e| e.to_string())?;
    if native && appearance::mica_available() {
        // The tray panel is a flyout, which Windows draws in Acrylic; the window gets Mica, in
        // the app's own light or dark when one is chosen (plain Mica follows Windows' mode).
        let effect = match (window.label() == "panel", dark) {
            (true, _) => Effect::Acrylic,
            (false, Some(true)) => Effect::MicaDark,
            (false, Some(false)) => Effect::MicaLight,
            (false, None) => Effect::Mica,
        };
        window.set_effects(EffectsBuilder::new().effect(effect).build())
    } else {
        window.set_effects(None)
    }
    .map_err(|e| e.to_string())
}

/// Open another computer's memories in a window of its own, as the Mac's Other Mac window: 900 ×
/// 600 at first, one per linked computer, brought to the front when it is already open.
#[tauri::command]
fn open_other_computer(handle: AppHandle, id: String, name: String) -> Result<(), String> {
    let label = other_window_label(&id);
    if let Some(window) = handle.get_webview_window(&label) {
        let _ = window.unminimize();
        window.show().map_err(|e| e.to_string())?;
        return window.set_focus().map_err(|e| e.to_string());
    }
    let id_query: String = id
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'-' {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    WebviewWindowBuilder::new(
        &handle,
        label,
        WebviewUrl::App(format!("index.html?other={id_query}").into()),
    )
    .title(format!("{name}'s memories"))
    .inner_size(900.0, 600.0)
    .min_inner_size(600.0, 400.0)
    .decorations(false)
    .transparent(true)
    .shadow(true)
    .center()
    .build()
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// A window label for a linked computer: letters, digits and dashes from its id.
fn other_window_label(id: &str) -> String {
    let safe: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    format!("other-{safe}")
}

/// Watch the memory folder while the window is open; `None` stops watching. Changes arrive as a
/// `vault-changed` event, which the window debounces before refreshing.
#[tauri::command]
fn watch(handle: AppHandle, app: State<'_, App>, path: Option<String>) -> Result<(), String> {
    let mut slot = app.watcher.lock().unwrap();
    *slot = None;
    let Some(path) = path else { return Ok(()) };
    let target = handle.clone();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok() {
            let _ = target.emit("vault-changed", ());
        }
    })
    .map_err(|e| e.to_string())?;
    watcher
        .watch(std::path::Path::new(&path), RecursiveMode::Recursive)
        .map_err(|e| e.to_string())?;
    *slot = Some(watcher);
    Ok(())
}

/// Show or hide the tray icon, and whether closing the window keeps EditR running there.
#[tauri::command]
fn tray(
    handle: AppHandle,
    app: State<'_, App>,
    shown: bool,
    tooltip: String,
) -> Result<(), String> {
    app.keep_running.store(shown, Ordering::SeqCst);
    if let Some(icon) = handle.tray_by_id("main") {
        icon.set_visible(shown).map_err(|e| e.to_string())?;
        icon.set_tooltip(Some(tooltip)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The window couldn't save a draft, so EditR stays open and shows it, as the Mac stops quitting.
#[tauri::command]
fn quit_cancel(handle: AppHandle, app: State<'_, App>) {
    app.quit_request.fetch_add(1, Ordering::SeqCst);
    show_main(&handle);
}

/// Bring the main window back, from the tray or a second launch.
#[tauri::command]
fn open_main(handle: AppHandle) {
    show_main(&handle);
}

/// Quit EditR. The main window calls this once its drafts are saved; the tray panel asks the main
/// window to save them first.
#[tauri::command]
fn quit(handle: AppHandle, window: tauri::WebviewWindow) {
    if window.label() == "main" {
        frame::remember(&handle.state::<App>().support, &window);
        // Chats that save as they go save what is new before EditR ends.
        if let Some(chats) = handle.try_state::<ai::app::Chats>() {
            tauri::async_runtime::block_on(async {
                let _ =
                    tokio::time::timeout(std::time::Duration::from_secs(5), chats.hub.end_all())
                        .await;
            });
        }
        handle.exit(0);
    } else {
        request_quit(&handle);
    }
}

/// The tray icon, as the Mac's menu bar icon: a shield while a permission request waits, on air
/// while a chat is (speech bubbles while an AI writes in one), a full tray while changes wait for
/// review, otherwise the logo, drawn dark on a light taskbar. Set only when it changes, since chats
/// change often.
pub(crate) fn tray_icon(handle: &AppHandle) {
    static SHOWN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    let requests = handle
        .try_state::<std::sync::Arc<ai::permissions::Center>>()
        .is_some_and(|c| !c.pending().is_empty());
    let chats = handle.try_state::<ai::app::Chats>();
    let live = chats.as_ref().is_some_and(|c| c.hub.any_live());
    let changes = handle
        .try_state::<Companion>()
        .is_some_and(|c| c.changes_waiting());
    let (state, bytes): (u8, &[u8]) = if requests {
        (1, include_bytes!("../icons/tray-shield.png"))
    } else if live && chats.as_ref().is_some_and(|c| c.hub.any_typing()) {
        (2, include_bytes!("../icons/tray-writing.png"))
    } else if live {
        (3, include_bytes!("../icons/tray-onair.png"))
    } else if changes {
        (4, include_bytes!("../icons/tray-changes.png"))
    } else {
        (5, include_bytes!("../icons/tray-dark.png"))
    };
    let light = appearance::light_taskbar();
    let state = state | if light { 0x10 } else { 0 };
    // Before the tray exists there's nothing to change, and nothing to remember.
    let Some(tray) = handle.tray_by_id("main") else {
        return;
    };
    if SHOWN.swap(state, Ordering::SeqCst) == state {
        return;
    }
    let image = match (light, state & 0x0f) {
        (true, 5) => tauri::image::Image::from_bytes(include_bytes!("../icons/tray-light.png")),
        (true, _) => tauri::image::Image::from_bytes(bytes).map(|white| {
            // The state icons are white: keep their shape, in the light logo's near-black.
            let mut rgba = white.rgba().to_vec();
            for pixel in rgba.as_chunks_mut::<4>().0 {
                pixel[..3].copy_from_slice(&[0x1c, 0x1c, 0x1c]);
            }
            tauri::image::Image::new_owned(rgba, white.width(), white.height())
        }),
        _ => tauri::image::Image::from_bytes(bytes),
    };
    if let Ok(image) = image {
        let _ = tray.set_icon(Some(image));
    }
}

fn show_main(handle: &AppHandle) {
    if let Some(panel) = handle.get_webview_window("panel") {
        let _ = panel.hide();
    }
    if let Some(window) = handle.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit("main-visible", true);
    }
}

/// Fit the tray panel to its content, up to 720 px tall like the Mac's. While it's open its
/// bottom edge stays put, so it grows upwards from the taskbar as Windows' flyouts do.
#[tauri::command]
fn panel_fit(window: tauri::WebviewWindow, height: f64) -> Result<(), String> {
    // Inner sizes throughout: `set_size` sets the inner size, and the outer one includes the
    // invisible resize border, so mixing them would grow the panel on every call.
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let old = window.inner_size().map_err(|e| e.to_string())?;
    let width = (PANEL_WIDTH * scale).round() as u32;
    let new = (height.clamp(160.0, 720.0) * scale).round() as u32;
    if new == old.height && width == old.width {
        return Ok(());
    }
    let position = window.outer_position().map_err(|e| e.to_string())?;
    window
        .set_size(tauri::PhysicalSize::new(width, new))
        .map_err(|e| e.to_string())?;
    if window.is_visible().unwrap_or(false) {
        let y = position.y + old.height as i32 - new as i32;
        window
            .set_position(PhysicalPosition::new(position.x, y))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The tray panel's width, as the Mac's.
const PANEL_WIDTH: f64 = 400.0;

/// Quit once the window has saved any draft still waiting for its debounce. The window answers
/// `quit-requested` by saving and calling `quit`, or `quit_cancel` when a draft can't be saved;
/// if it doesn't answer (it hung, or never loaded), EditR quits anyway after a few seconds.
fn request_quit(handle: &AppHandle) {
    match handle.get_webview_window("main") {
        Some(window) if window.emit("quit-requested", ()).is_ok() => {
            let handle = handle.clone();
            let request = handle
                .state::<App>()
                .quit_request
                .fetch_add(1, Ordering::SeqCst)
                + 1;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(5));
                if handle.state::<App>().quit_request.load(Ordering::SeqCst) == request {
                    handle.exit(0);
                }
            });
        }
        _ => handle.exit(0),
    }
}

/// Open the tray panel just above the tray icon, like Windows' own flyouts.
fn toggle_panel(handle: &AppHandle, icon: Rect) {
    let Some(panel) = handle.get_webview_window("panel") else {
        return;
    };
    if panel.is_visible().unwrap_or(false) {
        let _ = panel.hide();
        return;
    }
    let scale = panel.scale_factor().unwrap_or(1.0);
    let position = icon.position.to_physical::<f64>(scale);
    let size = icon.size.to_physical::<f64>(scale);
    let outer = panel.outer_size().unwrap_or_default();
    let (width, height) = (f64::from(outer.width), f64::from(outer.height));
    let gap = 12.0 * scale;
    let mut x = position.x + size.width / 2.0 - width / 2.0;
    // Above the icon when the taskbar is at the bottom; below it when it's at the top.
    let mut y = if position.y > height {
        position.y - height - gap
    } else {
        position.y + size.height + gap
    };
    // Keep it on the screen the tray icon is on, clear of the taskbar. (The hidden panel's own
    // monitor is wherever it was last, which needn't be this one.)
    let on_icon = handle.available_monitors().ok().and_then(|monitors| {
        monitors.into_iter().find(|m| {
            let (p, s) = (m.position(), m.size());
            let (mx, my) = (f64::from(p.x), f64::from(p.y));
            position.x >= mx
                && position.x < mx + f64::from(s.width)
                && position.y >= my
                && position.y < my + f64::from(s.height)
        })
    });
    if let Some(monitor) = on_icon.or_else(|| handle.primary_monitor().ok().flatten()) {
        let area = monitor.work_area();
        let left = f64::from(area.position.x);
        let top = f64::from(area.position.y);
        let right = left + f64::from(area.size.width);
        let bottom = top + f64::from(area.size.height);
        // `max` rather than `clamp`: on a screen smaller than the panel, the left or top edge wins.
        x = x.min(right - width - gap).max(left + gap);
        y = y.min(bottom - height - gap).max(top + gap);
    }
    let _ = panel.set_position(PhysicalPosition::new(x, y));
    let _ = panel.show();
    let _ = panel.set_focus();
}

pub fn run() {
    let support = settings::support_dir();
    let state = App {
        engine: engine::locate(),
        settings: Mutex::new(settings::load(&support)),
        support,
        watcher: Mutex::new(None),
        keep_running: AtomicBool::new(false),
        quit_request: AtomicU64::new(0),
    };
    let mut builder = tauri::Builder::default();
    // One EditR per memory library. A copy started with its own support folder (a dev or test
    // run) is a different library, so it runs beside the installed app instead of handing over.
    if std::env::var_os("EDITR_SUPPORT_DIR").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|handle, _, _| {
            show_main(handle)
        }));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .manage(computer::Preview::default())
        .manage(computer::direct::Direct::default())
        .manage(dictation::Dictation::default())
        .invoke_handler(tauri::generate_handler![
            engine,
            engine_path,
            computer::steps::local_plan,
            computer::direct::delegate::draft_steps,
            computer::direct::local_start,
            computer::computer_permissions,
            computer::computer_preview,
            computer::computer_stop,
            computer::direct::direct_info,
            computer::direct::direct_start,
            computer::direct::direct_status,
            computer::direct::direct_answer,
            computer::direct::direct_stop,
            computer::direct::direct_release,
            computer::direct::direct_test_stop,
            computer::direct::live::golive_choices,
            computer::direct::live::golive_start,
            computer::direct::live::golive_say,
            computer::direct::live::golive_hold,
            computer::direct::live::golive_stop,
            fonts::interface_fonts,
            fonts::add_font,
            fonts::font_data,
            settings_load,
            settings_save,
            google_drive,
            system,
            window_style,
            open_other_computer,
            watch,
            tray,
            open_main,
            panel_fit,
            quit,
            quit_cancel,
            companion_status,
            companion_enable,
            companion_refresh,
            companion_sync,
            companion_pair,
            companion_pair_end,
            companion_pair_confirm,
            companion_device,
            companion_modes,
            companion_computer,
            companion_level,
            companion_remove,
            link_pair,
            link_forget,
            link_browse,
            link_call,
            link_notes,
            link_share,
            ai::app::chats_list,
            ai::app::ai_connectable,
            ai::usage::usage_view,
            ai::usage::usage_refresh,
            ai::app::chat_show,
            ai::app::chat_status,
            ai::ask::memory_ask_view,
            ai::ask::memory_ask,
            local::app::local_status,
            local::app::local_download,
            local::app::local_stop_download,
            local::app::local_remove,
            local::app::local_cancel,
            local::app::local_organize,
            local::app::local_organize_inbox,
            local::app::local_organize_branches,
            local::app::local_suggest_sections,
            local::app::local_title_changes,
            local::app::clipboard_text,
            local::app::local_choose_adapter,
            local::app::local_set_import_ai,
            dictation::dictation_start,
            dictation::dictation_stop,
            ai::app::chat_action,
            ai::studio::studio_inventory,
            ai::studio::studio_change,
            ai::app::ai_setup,
            ai::app::ai_setup_change,
            ai::app::permissions_list,
            ai::app::permission_answer,
            ai::app::permission_dismiss,
            ai::app::permission_explain,
            ai::app::permissions_configure,
            ai::app::asks_list,
            ai::app::asks_decide,
            ai::reorganize::reorganize_view,
            ai::reorganize::reorganize_prepare,
            ai::reorganize::reorganize_backups,
            ai::reorganize::reorganize_set,
            ai::reorganize::reorganize_open,
            ai::reorganize::reorganize_start,
            ai::reorganize::reorganize_cancel,
            ai::reorganize::reorganize_apply,
            ai::reorganize::reorganize_revert,
            ai::reorganize::reorganize_keep,
            ai::dreamr::dreamr_view,
            ai::dreamr::dreamr_set,
            ai::dreamr::dreamr_start,
            ai::dreamr::dreamr_stop,
            ai::dreamr::dreamr_discard,
            ai::dreamr::dreamr_apply
        ])
        .setup(|app| {
            let handle = app.handle();
            // The companion server for phones and other computers. Its notices become events:
            // `companion-changed` redraws Settings › Devices; `vault-changed` refreshes after a
            // device changed memories.
            let target = handle.clone();
            let state = handle.state::<App>();
            let companion = Companion::new(companion::Options {
                engine: state.engine.clone(),
                support: state.support.clone(),
                name: companion::net::computer_name(),
                port: companion::PORT,
                advertise: true,
                notify: std::sync::Arc::new(move |notice| {
                    let _ = match notice {
                        Notice::Changed => target.emit("companion-changed", ()),
                        Notice::Vault => target.emit("vault-changed", ()),
                    };
                }),
            });
            let settings = state.settings.lock().unwrap().clone();
            companion.set_style(&settings);
            // Chats and the AIs EditR runs, found in the background.
            let chats = ai::app::Chats::start(handle, &settings, state.engine.clone());
            handle.manage(chats);
            // EditR's on-device AI: downloads, and the work the Mac gives Apple Intelligence.
            handle.manage(local::app::LocalApp::new(
                handle.clone(),
                state.engine.clone(),
                &settings,
            ));
            // The graphics card chosen for Phi-4-mini, fastest by default.
            local::shared().choose(local::gpu::Choice::from_setting(
                settings.get("phiAdapter").and_then(Value::as_str),
            ));
            // Free Phi-4-mini's memory after five idle minutes.
            tauri::async_runtime::spawn(async {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                    local::shared().unload_if_idle(std::time::Duration::from_secs(300));
                }
            });
            // Reorganize with AI and DreamR, whose scheduled dreams run while EditR is open or in
            // the tray.
            handle.manage(std::sync::Arc::new(ai::reorganize::Reorganize::new(
                handle, &settings,
            )));
            let dreamr = ai::dreamr::DreamR::new(handle, &settings, &state.support);
            dreamr.start_schedule();
            handle.manage(dreamr);
            let finder = handle.clone();
            tauri::async_runtime::spawn(async move {
                finder.state::<ai::app::Chats>().discover().await;
            });
            // AI apps can hand EditR their permission requests whenever it runs.
            let target = handle.clone();
            let center = ai::permissions::Center::new(move |notice| match notice {
                ai::permissions::Notice::Changed => {
                    let _ = target.emit("permissions-changed", ());
                    tray_icon(&target);
                    if let Some(companion) = target.try_state::<Companion>() {
                        companion.requests_changed();
                    }
                }
                ai::permissions::Notice::Submitted(id) => {
                    if let Some(main) = target.get_webview_window("main") {
                        let _ =
                            main.request_user_attention(Some(tauri::UserAttentionType::Critical));
                    }
                    let center = target.state::<std::sync::Arc<ai::permissions::Center>>();
                    if center.auto() {
                        tauri::async_runtime::spawn(ai::app::explain(target.clone(), id));
                    }
                }
            });
            center.set_auto(settings.get("explainAutomatically") == Some(&Value::Bool(true)));
            center.open(&ai::permissions::port());
            handle.manage(center);
            // Connected apps, such as Spectralyzer, can ask the owner's AIs once the owner lets them.
            let (target, lister, runner) = (handle.clone(), handle.clone(), handle.clone());
            let asks = ai::asks::Center::new(
                tauri::async_runtime::handle().inner().clone(),
                std::sync::Arc::new(move || ai::app::ask_choices(&lister.state())),
                std::sync::Arc::new(move |job| Box::pin(ai::app::answer_app(runner.clone(), job))),
                move |notice| match notice {
                    ai::asks::Notice::Changed => {
                        let _ = target.emit("asks-changed", ());
                    }
                    ai::asks::Notice::Submitted => {
                        if let Some(main) = target.get_webview_window("main") {
                            let _ = main
                                .request_user_attention(Some(tauri::UserAttentionType::Critical));
                        }
                    }
                    ai::asks::Notice::Allowed(apps) => {
                        set_setting(&target, "askAllowedApps", apps.into());
                    }
                },
            );
            let (on, allowed) = ai::app::asks_settings(&settings);
            asks.configure(&ai::asks::port(), on, allowed);
            handle.manage(asks);
            let enabled = settings.get("companionEnabled") == Some(&Value::Bool(true));
            handle.manage(companion);
            // Phones reach the chats and the permission requests through the server.
            handle
                .state::<Companion>()
                .set_bridge(std::sync::Arc::new(ai::phone::Phone {
                    handle: handle.clone(),
                }));
            let monitor = handle.clone();
            tauri::async_runtime::spawn(async move {
                let mut last = String::new();
                loop {
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                    let stamp = monitor.state::<computer::direct::Direct>().stamp();
                    if last != stamp {
                        last = stamp;
                        monitor.state::<Companion>().computer_changed();
                    }
                }
            });
            if enabled {
                handle.state::<Companion>().set_enabled(true);
            }
            if let Some(main) = handle.get_webview_window("main") {
                frame::restore(&handle.state::<App>().support, &main);
            }
            WebviewWindowBuilder::new(handle, "panel", WebviewUrl::App("index.html?panel".into()))
                .title("EditR")
                .inner_size(PANEL_WIDTH, 620.0)
                .resizable(false)
                .decorations(false)
                .transparent(true)
                .skip_taskbar(true)
                .always_on_top(true)
                .visible(false)
                .build()?;
            let open = MenuItem::with_id(handle, "open", "Open EditR", true, None::<&str>)?;
            let quit = MenuItem::with_id(handle, "quit", "Quit EditR", true, None::<&str>)?;
            let menu = Menu::with_items(handle, &[&open, &quit])?;
            TrayIconBuilder::with_id("main")
                .icon(tauri::image::Image::from_bytes(include_bytes!(
                    "../icons/tray-dark.png"
                ))?)
                .tooltip("EditR")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|handle, event| match event.id.as_ref() {
                    "open" => show_main(handle),
                    "quit" => request_quit(handle),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        rect,
                        ..
                    } = event
                    {
                        toggle_panel(tray.app_handle(), rect);
                    }
                })
                .build(handle)?
                .set_visible(false)?;
            Ok(())
        })
        .on_window_event(|window, event| match (window.label(), event) {
            // Windows' mode changed: the taskbar may have gone light or dark.
            ("direct", WindowEvent::CloseRequested { .. }) => {
                window.state::<computer::direct::Direct>().stop()
            }
            ("main", WindowEvent::ThemeChanged(_)) => tray_icon(window.app_handle()),
            ("main", WindowEvent::CloseRequested { api, .. }) => {
                window.state::<computer::direct::Direct>().close();
                window.state::<computer::Preview>().stop();
                // The tray panel is a hidden window, so closing the main window alone wouldn't end
                // EditR: either keep running in the tray, or quit outright.
                let app = window.state::<App>();
                if let Some(main) = window.app_handle().get_webview_window("main") {
                    frame::remember(&app.support, &main);
                }
                if app.keep_running.load(Ordering::SeqCst) {
                    api.prevent_close();
                    let _ = window.hide();
                    let _ = window.emit("main-visible", false);
                } else {
                    api.prevent_close();
                    request_quit(window.app_handle());
                }
            }
            // The panel closes when you click elsewhere, like a flyout.
            ("panel", WindowEvent::Focused(false)) => {
                let _ = window.hide();
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("EditR could not start");
}
