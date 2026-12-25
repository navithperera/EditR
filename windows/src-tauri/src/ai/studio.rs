//! LM Studio's native inventory includes installed but unloaded models.
//! Hold the same reservation through preparation and the whole inference.
use super::lmstudio::{self, ADDRESS};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tauri::Emitter;
use tokio::{io::AsyncReadExt, process::Command, sync::Mutex};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

static TURN: Mutex<()> = Mutex::const_new(());
const GIB: u64 = 1 << 30;
const OFF: &str = "Start LM Studio’s local server on port 1234, then choose Refresh.";
const SLOW: &str = "LM Studio timed out. Refresh to check its state.";
const LOW: &str = "Too little available memory. Close unused apps and try again.";
const MISSING: &str = "This model isn’t installed. Refresh Models in Settings.";
const CONFLICT: &str = "Unload the other LM Studio model first.";
const UNSAFE_PATH: &str = "Couldn’t verify a single GGUF file. Manage this model in LM Studio.";
const CLI: &str = "Open LM Studio to install its lms command, then try again.";

#[derive(Deserialize, Serialize)]
struct Model {
    key: String,
    #[serde(rename = "type")]
    kind: String,
    size_bytes: Option<u64>,
    loaded_instances: Vec<Instance>,
    capabilities: Option<Capabilities>,
}

#[derive(Deserialize, Serialize)]
struct Instance {
    id: String,
}

#[derive(Deserialize, Serialize)]
struct Capabilities {
    vision: Option<bool>,
}

#[derive(Deserialize)]
struct Inventory {
    models: Vec<Model>,
}

impl Inventory {
    fn model(&self, key: &str) -> Result<&Model, String> {
        self.models
            .iter()
            .find(|m| m.key == key && m.kind == "llm")
            .ok_or(MISSING.into())
    }
    fn prepare(&self, key: &str, available: u64) -> Result<Option<String>, String> {
        let target = self.model(key)?;
        let mut loaded = self.models.iter().flat_map(|m| &m.loaded_instances);
        if let Some(instance) = loaded.next() {
            if loaded.next().is_some() || target.loaded_instances.is_empty() {
                return Err(CONFLICT.into());
            }
            if available < GIB {
                return Err(LOW.into());
            }
            return Ok(Some(instance.id.clone()));
        }
        let size = target
            .size_bytes
            .filter(|s| *s > 0)
            .ok_or("LM Studio didn’t report the model size.")?;
        if available.saturating_sub(2 * GIB) < size.max(3 * GIB) {
            return Err(LOW.into());
        }
        Ok(None)
    }
}

fn memory_status() -> MEMORYSTATUSEX {
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() {
        return MEMORYSTATUSEX::default();
    }
    m
}

pub(crate) fn memory() -> u64 {
    let m = memory_status();
    // Both physical RAM and remaining system commit can limit a cold load.
    m.ullAvailPhys.min(m.ullAvailPageFile)
}

/// The PC's physical memory.
pub(crate) fn installed_memory() -> u64 {
    memory_status().ullTotalPhys
}

pub(crate) fn capture_limit() -> i64 {
    limit_for(memory())
}

fn limit_for(available: u64) -> i64 {
    match available / GIB {
        0 => 0,
        1..=2 => 2_073_600,
        3..=4 => 4_194_304,
        _ => 16_777_216,
    }
}

async fn api(addr: &str, path: &str, body: Option<Value>, seconds: u64) -> Result<Value, String> {
    let data = body.map(|b| b.to_string());
    let method = if data.is_some() { "POST" } else { "GET" };
    let (status, bytes) = tokio::time::timeout(
        Duration::from_secs(seconds),
        lmstudio::request(addr, method, path, data.as_deref()),
    )
    .await
    .map_err(|_| SLOW)?
    .map_err(|_| OFF)?;
    if !(200..300).contains(&status) {
        return Err(format!(
            "LM Studio returned HTTP {status}. Check its server settings."
        ));
    }
    if bytes.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&bytes).map_err(|_| OFF.into())
}

async fn inventory(addr: &str) -> Result<Inventory, String> {
    let list: Inventory = serde_json::from_value(api(addr, "/api/v1/models", None, 4).await?)
        .map_err(|_| "Check that LM Studio supports the v1 models API.")?;
    let mut seen = std::collections::HashSet::new();
    if list.models.iter().any(|m| {
        m.key.is_empty()
            || lmstudio::server_name(&m.key) != "LM Studio"
            || !seen.insert(&m.key)
            || m.loaded_instances.iter().any(|i| i.id.is_empty())
    }) {
        return Err("LM Studio returned ambiguous models.".into());
    }
    Ok(list)
}

pub(super) async fn keys(addr: &str) -> Vec<String> {
    inventory(addr)
        .await
        .map(|v| {
            v.models
                .into_iter()
                .filter(|m| m.kind == "llm")
                .map(|m| m.key)
                .collect()
        })
        .unwrap_or_default()
}

async fn unload(addr: &str, id: &str) -> Result<(), String> {
    api(
        addr,
        "/api/v1/models/unload",
        Some(json!({"instance_id":id})),
        60,
    )
    .await?;
    Ok(())
}

async fn ensure(addr: &str, key: &str) -> Result<String, String> {
    ensure_with(addr, key, memory).await
}

async fn ensure_with(addr: &str, key: &str, available: fn() -> u64) -> Result<String, String> {
    if let Some(id) = inventory(addr).await?.prepare(key, available())? {
        return Ok(id);
    }
    let response = api(addr, "/api/v1/models/load", Some(json!({"model":key})), 300).await?;
    let id = response["instance_id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("Refresh to check whether the model loaded.")?;
    let updated = inventory(addr).await?;
    let checked = updated.prepare(key, available());
    if matches!(&checked, Ok(Some(active)) if active == id) {
        return Ok(id.into());
    }
    // Undo only the instance created by this request.
    if updated
        .model(key)?
        .loaded_instances
        .iter()
        .any(|i| i.id == id)
    {
        unload(addr, id).await?
    }
    Err(checked
        .err()
        .unwrap_or_else(|| "The model changed while loading. Refresh and try again.".into()))
}

/// Send a single approved JPEG only to the loopback model server.
pub(crate) async fn locate(
    key: &str,
    target: &str,
    image: &[u8],
    effort: &str,
) -> Result<String, String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let _reservation = TURN.lock().await;
    if inventory(ADDRESS)
        .await?
        .model(key)?
        .capabilities
        .as_ref()
        .and_then(|c| c.vision)
        != Some(true)
    {
        return Err("Choose an installed vision model in Settings.".into());
    }
    let id = ensure(ADDRESS, key).await?;
    let prompt = format!(
        "Localize an element on the GUI image according to the provided target and output a click position.\n * You must output a valid JSON following the format: {{\"x\": int, \"y\": int}}\n * The coordinates must be normalized between 0 and 1000.\n Your target is: {target}"
    );
    let mut request = json!({"model":id,"temperature":0,"max_tokens":128,"messages":[{"role":"user","content":[
        {"type":"image_url","image_url":{"url":format!("data:image/jpeg;base64,{}",STANDARD.encode(image))}},
        {"type":"text","text":prompt}
    ]}]});
    if matches!(effort, "low" | "medium" | "high") {
        request["reasoning_effort"] = json!(effort)
    }
    let reply = api(ADDRESS, "/v1/chat/completions", Some(request), 90).await?;
    reply["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_owned)
        .ok_or("The vision model didn’t return a point.".into())
}

pub(super) async fn join(model: &str) -> Result<(), String> {
    if lmstudio::server_name(model) == "LM Studio" {
        let _reservation = TURN.lock().await;
        ensure(ADDRESS, model).await?;
    }
    Ok(())
}

pub(super) async fn reply(
    addr: &str,
    key: &str,
    system: &str,
    user: &str,
) -> Result<String, String> {
    let _reservation = TURN.lock().await;
    let id = ensure(addr, key).await?;
    lmstudio::chat(addr, &id, system, user).await
}

#[tauri::command]
pub async fn studio_inventory(chats: tauri::State<'_, super::app::Chats>) -> Result<Value, String> {
    let (lm, ollama) = tokio::join!(inventory(ADDRESS), lmstudio::models(lmstudio::OLLAMA));
    let status = match &lm {
        Err(e) if e == OFF || e == SLOW => tokio::task::spawn_blocking(stopped)
            .await
            .unwrap_or("closed"),
        _ => "running",
    };
    let (models, error) = match lm {
        Ok(list) => (list.models, String::new()),
        Err(e) => (vec![], e),
    };
    let mut local: Vec<String> = crate::local::available()
        .then(|| lmstudio::PHI.to_owned())
        .into_iter()
        .collect();
    local.extend(
        models
            .iter()
            .filter(|m| m.kind == "llm")
            .map(|m| m.key.clone()),
    );
    local.extend(ollama.iter().map(|m| format!("ollama:{m}")));
    chats.hub.shared.setup.write().unwrap().lm_models = local;
    Ok(
        json!({"models":models,"status":status,"error":error,"available":memory(),"ollama":ollama,"phi":crate::local::available()}),
    )
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(".lmstudio"))
        .ok_or(CLI.into())
}

fn command() -> Result<Command, String> {
    let mut cmd = Command::new(home()?.join("bin/lms.exe"));
    cmd.creation_flags(0x08000000)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Ok(cmd)
}

/// Where LM Studio stands when its server doesn't answer: not installed, closed, or open with its
/// server off.
fn stopped() -> &'static str {
    if app_open() {
        "serverOff"
    } else if home().is_ok_and(|h| h.join("bin/lms.exe").is_file()) {
        "closed"
    } else {
        "notInstalled"
    }
}

fn app_open() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    // SAFETY: the snapshot is closed once, and the entry's size is set before it's filled.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut next = Process32FirstW(snapshot, &mut entry);
        let mut open = false;
        while next.is_ok() && !open {
            let name = &entry.szExeFile;
            let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
            open = String::from_utf16_lossy(&name[..len]).eq_ignore_ascii_case("LM Studio.exe");
            next = Process32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
        open
    }
}

/// Turn on LM Studio's local server with `lms server start`, which starts LM Studio's service if
/// it isn't running.
async fn start_server() -> Result<(), String> {
    if !home()?.join("bin/lms.exe").is_file() {
        return Err(CLI.into());
    }
    // No pipes: the server it starts would hold them open. If the command is slow, the checks
    // below still decide.
    let _ = tokio::time::timeout(
        Duration::from_secs(30),
        command()?
            .args(["server", "start"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status(),
    )
    .await;
    // The server takes a moment to answer after the command returns.
    for _ in 0..10 {
        if !matches!(inventory(ADDRESS).await, Err(e) if e == OFF || e == SLOW) {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Err("LM Studio's server didn't start. Start it in LM Studio's Developer tab.".into())
}

fn percent(line: &str) -> Option<f64> {
    let (before, _) = line.rsplit_once('%')?;
    before
        .rsplit(|c: char| !c.is_ascii_digit() && c != '.')
        .next()?
        .parse::<f64>()
        .ok()
        .filter(|n| (0.0..=100.0).contains(n))
}

async fn progress(mut reader: impl tokio::io::AsyncRead + Unpin, window: &tauri::WebviewWindow) {
    let mut line = String::new();
    let mut last = None;
    let mut buf = [0; 4096];
    while let Ok(n) = reader.read(&mut buf).await {
        if n == 0 {
            break;
        }
        for b in &buf[..n] {
            if line.len() > 256 || matches!(b, b'\n' | b'\r') {
                line.clear()
            }
            line.push(*b as char);
            if *b == b'%'
                && let Some(value) = percent(&line)
                && Some(value) != last
            {
                let _ = window.emit("studio-progress", value);
                last = Some(value);
            }
        }
    }
}

async fn download(slot: &str, window: &tauri::WebviewWindow) -> Result<(), String> {
    let size = match slot {
        "fast" => "0.8B",
        "medium" => "4B",
        _ => return Err(MISSING.into()),
    };
    let bytes = if slot == "fast" {
        1_200_000_000
    } else {
        4_200_000_000
    };
    crate::disk::room(&format!("Holo 3.1 {size}"), bytes, &home()?)?;
    let source = format!("mradermacher/Holo-3.1-{size}-GGUF@q4_k_m");
    let mut child = command()?
        .args(["get", &source, "--gguf", "--yes"])
        .spawn()
        .map_err(|_| CLI)?;
    let out = child.stdout.take().ok_or(CLI)?;
    let err = child.stderr.take().ok_or(CLI)?;
    let (_, _, status) = tokio::join!(progress(out, window), progress(err, window), child.wait());
    if status.is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err("Download failed. Check LM Studio and free disk space.".into())
    }
}

// Only an unambiguous file under the default model root. Never recycle a
// whole repository: it can contain other quantizations and shared projectors.
fn verified(root: &Path, relative: &str) -> Option<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    let clean =
        |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & 0x400 == 0);
    let mut file = root.to_owned();
    let parts: Vec<_> = relative.split(['/', '\\']).collect();
    if parts.len() != 3 || !clean(root) || !clean(root.parent()?) {
        return None;
    }
    for part in parts {
        if part.is_empty()
            || part.starts_with('.')
            || part.ends_with(['.', ' '])
            || part.contains([':', '*', '?', '"', '|', '<', '>'])
        {
            return None;
        }
        file.push(part);
        if !clean(&file) {
            return None;
        }
    }
    let name = file.file_name()?.to_str()?.to_lowercase();
    (file.is_file()
        && name.ends_with(".gguf")
        && !name.contains("mmproj")
        && !name.contains("-of-")
        && file
            .canonicalize()
            .ok()?
            .starts_with(root.canonicalize().ok()?))
    .then_some(file)
}

async fn model_file(key: &str) -> Result<PathBuf, String> {
    let result = tokio::time::timeout(
        Duration::from_secs(12),
        command()?.args(["ls", "--json"]).output(),
    )
    .await
    .map_err(|_| CLI)?
    .map_err(|_| CLI)?;
    if !result.status.success() {
        return Err(CLI.into());
    }
    let entries: Vec<Value> = serde_json::from_slice(&result.stdout).map_err(|_| UNSAFE_PATH)?;
    let mut matches = entries.iter().filter(|v| v["modelKey"] == key);
    let path = matches
        .next()
        .and_then(|v| v["path"].as_str())
        .ok_or(UNSAFE_PATH)?;
    if matches.next().is_some() {
        return Err(UNSAFE_PATH.into());
    }
    verified(&home()?.join("models"), path).ok_or(UNSAFE_PATH.into())
}

fn recycle(file: PathBuf) -> Result<(), String> {
    use windows::{
        Win32::{System::Com::*, UI::Shell::*},
        core::HSTRING,
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| UNSAFE_PATH)?;
        let result = (|| -> windows::core::Result<bool> {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
            op.SetOperationFlags(FOFX_RECYCLEONDELETE | FOF_ALLOWUNDO | FOF_WANTNUKEWARNING)?;
            let item: IShellItem =
                SHCreateItemFromParsingName(&HSTRING::from(file.as_os_str()), None)?;
            op.DeleteItem(&item, None)?;
            op.PerformOperations()?;
            Ok(!op.GetAnyOperationsAborted()?.as_bool())
        })();
        CoUninitialize();
        if result.is_ok_and(|done| done) {
            Ok(())
        } else {
            Err("Couldn’t move the model to the Recycle Bin.".into())
        }
    }
}

#[tauri::command]
pub async fn studio_change(
    window: tauri::WebviewWindow,
    action: String,
    key: String,
    confirmed: Option<String>,
) -> Result<String, String> {
    if window.label() != "main" {
        return Err("Open Models in Settings.".into());
    }
    if action == "download" {
        static DOWNLOAD: Mutex<()> = Mutex::const_new(());
        let _single = DOWNLOAD
            .try_lock()
            .map_err(|_| "A download is already running.")?;
        download(&key, &window).await?;
        return Ok(String::new());
    }
    if action == "start" {
        return start_server().await.map(|()| String::new());
    }
    let _reservation = TURN.lock().await;
    match action.as_str() {
        "load" => {
            ensure(ADDRESS, &key).await?;
        }
        "unload" => {
            for instance in &inventory(ADDRESS).await?.model(&key)?.loaded_instances {
                unload(ADDRESS, &instance.id).await?;
            }
        }
        "check" | "recycle" => {
            let file = model_file(&key).await?;
            if !inventory(ADDRESS)
                .await?
                .model(&key)?
                .loaded_instances
                .is_empty()
            {
                return Err("Unload this model first.".into());
            }
            if action == "check" {
                return Ok(file.display().to_string());
            }
            if confirmed.as_deref() != file.to_str() || confirmed.is_none() {
                return Err(UNSAFE_PATH.into());
            }
            tokio::task::spawn_blocking(move || recycle(file))
                .await
                .map_err(|_| UNSAFE_PATH)??;
        }
        _ => return Err(MISSING.into()),
    }
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn load_recheck_and_unload_use_instance_ids() {
        use tokio::{io::AsyncWriteExt, net::TcpListener};
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let mock = tokio::spawn(async move {
            let mut models = fixture().models;
            let before = json!({"models":models});
            models[0].loaded_instances.push(Instance {
                id: "fast-123".into(),
            });
            for (route, payload, answer) in [
                ("GET /api/v1/models ", "", before),
                (
                    "POST /api/v1/models/load ",
                    r#"{"model":"fast"}"#,
                    json!({"instance_id":"fast-123"}),
                ),
                ("GET /api/v1/models ", "", json!({"models":models})),
                (
                    "POST /api/v1/models/unload ",
                    r#"{"instance_id":"fast-123"}"#,
                    json!({}),
                ),
            ] {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = vec![];
                loop {
                    let mut block = [0; 1024];
                    let n = socket.read(&mut block).await.unwrap();
                    assert!(n > 0);
                    bytes.extend_from_slice(&block[..n]);
                    if bytes.ends_with(format!("\r\n\r\n{payload}").as_bytes()) {
                        break;
                    }
                    assert!(bytes.len() < 4096);
                }
                assert!(bytes.starts_with(route.as_bytes()));
                socket
                    .write_all(
                        format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{answer}").as_bytes(),
                    )
                    .await
                    .unwrap();
            }
        });
        let id = ensure_with(&address, "fast", || 6 * GIB).await.unwrap();
        assert_eq!(id, "fast-123");
        unload(&address, &id).await.unwrap();
        mock.await.unwrap();
    }
    fn fixture() -> Inventory {
        serde_json::from_value(json!({"models":[{"type":"llm","key":"fast","size_bytes":500000000,"loaded_instances":[],"capabilities":{"vision":true}},{"type":"llm","key":"other","size_bytes":6*GIB,"loaded_instances":[]}]})).unwrap()
    }
    #[test]
    fn one_model_and_memory_thresholds() {
        assert_eq!(limit_for(GIB - 1), 0);
        assert_eq!(limit_for(2 * GIB), 2_073_600);
        assert_eq!(limit_for(4 * GIB), 4_194_304);
        assert_eq!(limit_for(6 * GIB), 16_777_216);
        let mut list = fixture();
        println!(
            "Windows available bytes {}, capture limit {}",
            memory(),
            capture_limit()
        );
        assert!(list.prepare("fast", 5 * GIB - 1).is_err());
        assert!(list.prepare("fast", 5 * GIB).unwrap().is_none());
        assert!(list.prepare("other", 8 * GIB - 1).is_err());
        assert!(list.prepare("absent", 10 * GIB).is_err());
        list.models[0].loaded_instances.push(Instance {
            id: "instance".into(),
        });
        assert_eq!(list.prepare("fast", GIB).unwrap().unwrap(), "instance");
        assert!(list.prepare("fast", GIB - 1).is_err());
        assert!(list.prepare("other", 10 * GIB).is_err());
        list.models[1].loaded_instances.push(Instance {
            id: "duplicate".into(),
        });
        assert!(list.prepare("fast", 10 * GIB).is_err());
    }
    #[test]
    fn recycle_path_and_progress() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        std::fs::create_dir_all(root.join("publisher/repo")).unwrap();
        for name in ["a.gguf", "mmproj.gguf", "notes.txt", "a-1-of-2.gguf"] {
            std::fs::write(root.join("publisher/repo").join(name), b"fixture").unwrap()
        }
        assert!(verified(root, "publisher/repo/a.gguf").is_some());
        for path in [
            "publisher/repo",
            "../repo/a.gguf",
            "publisher/repo/mmproj.gguf",
            "publisher/repo/notes.txt",
            "publisher/repo/a-1-of-2.gguf",
            "publisher/repo/a.gguf:stream",
            "C:/repo/a.gguf",
            "publisher/repo/missing.gguf",
        ] {
            assert!(verified(root, path).is_none())
        }
        assert_eq!(percent("2%   99.57% | 4 MB"), Some(99.57));
        assert_eq!(percent("101%"), None);
    }
}
