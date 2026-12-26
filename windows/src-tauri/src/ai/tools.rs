//! The AI apps on this PC that EditR runs itself: Claude Code, Codex and Gemini through
//! Antigravity's `agy`. A port of `AICommand` in macos/EditR/Intelligence/AICommands.swift.
//!
//! EditR runs them with least privilege: in an empty temporary folder, with Claude Code's tools
//! off, Codex in its read-only sandbox and Antigravity with its sandbox on and no way to approve
//! anything, and with `EDITR_EXPLAINING` set so their permission hooks never send EditR's own
//! runs back to EditR. Their output is only shown, never run.
//!
//! What differs on Windows: the apps are found through the user's and the system's `PATH` from
//! the registry plus the places their installers use; npm's `.cmd` shims are read and the script
//! they point to is run with `node` directly, so nothing passes through `cmd.exe`; prompts go on
//! standard input, since Windows limits a command line to 32,767 characters; and each run is held
//! in a Job Object, so a timeout or Stop ends the whole process tree.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Claude,
    Codex,
    Gemini,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Claude, Kind::Codex, Kind::Gemini];

    pub fn key(self) -> &'static str {
        match self {
            Kind::Claude => "claude",
            Kind::Codex => "codex",
            Kind::Gemini => "gemini",
        }
    }
    pub fn from_key(key: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.key() == key)
    }
    /// The app's name, as the Mac shows it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Claude => "Claude Code",
            Kind::Codex => "Codex",
            Kind::Gemini => "Gemini",
        }
    }
    /// The app that has to be installed for this AI.
    pub fn app(self) -> &'static str {
        match self {
            Kind::Claude => "Claude Code",
            Kind::Codex => "Codex",
            Kind::Gemini => "Antigravity",
        }
    }
    /// The command it's installed as.
    fn command(self) -> &'static str {
        match self {
            Kind::Claude => "claude",
            Kind::Codex => "codex",
            Kind::Gemini => "agy",
        }
    }
}

/// An installed AI app and how to start it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub kind: Kind,
    /// What was found: `claude.exe`, or the npm shim `claude.cmd`.
    pub path: PathBuf,
    /// The program to start: the app itself, or `node.exe` for a shim.
    program: PathBuf,
    /// Arguments before EditR's own: the script a shim runs.
    prefix: Vec<OsString>,
}

impl Tool {
    pub fn name(&self) -> &'static str {
        self.kind.name()
    }
    /// A command that starts this tool with no window, for EditR's own short asks such as
    /// Settings › Usage's limits.
    pub fn command(&self) -> tokio::process::Command {
        let mut command = tokio::process::Command::new(&self.program);
        command
            .args(&self.prefix)
            .env("EDITR_EXPLAINING", "1")
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000);
        command
    }
}

/// Folders to look in: `PATH` as this process has it, the user's and the system's `PATH` from the
/// registry (an app installed after EditR started is found without restarting), and the places
/// npm, Claude Code's installer and Antigravity use.
pub fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut add = |path: PathBuf| {
        if !path.as_os_str().is_empty()
            && !dirs
                .iter()
                .any(|d| d.as_os_str().eq_ignore_ascii_case(path.as_os_str()))
        {
            dirs.push(path);
        }
    };
    if let Some(path) = std::env::var_os("PATH") {
        std::env::split_paths(&path).for_each(&mut add);
    }
    for path in registry_paths() {
        std::env::split_paths(&path).for_each(&mut add);
    }
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if let Some(appdata) = env("APPDATA") {
        add(appdata.join("npm"));
    }
    if let Some(home) = env("USERPROFILE") {
        add(home.join(".local").join("bin"));
        add(home.join(".gemini").join("bin"));
    }
    if let Some(local) = env("LOCALAPPDATA") {
        add(local.join("Programs").join("Antigravity").join("bin"));
        // Where Google's Antigravity CLI installer puts agy.exe.
        add(local.join("agy").join("bin"));
    }
    dirs
}

/// The user's and the system's `PATH`, with `%VARIABLES%` expanded.
fn registry_paths() -> Vec<OsString> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
        RegGetValueW,
    };
    use windows::core::{PCWSTR, w};
    fn read(root: HKEY, key: PCWSTR) -> Option<OsString> {
        use std::os::windows::ffi::OsStringExt;
        let mut size = 0u32;
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
        // SAFETY: the first call asks for the size; the second fills a buffer of that size.
        unsafe {
            RegGetValueW(root, key, w!("Path"), flags, None, None, Some(&mut size))
                .ok()
                .ok()?;
            let mut buffer = vec![0u16; size as usize / 2 + 1];
            RegGetValueW(
                root,
                key,
                w!("Path"),
                flags,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut size),
            )
            .ok()
            .ok()?;
            let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
            Some(OsString::from_wide(&buffer[..len]))
        }
    }
    [
        read(HKEY_CURRENT_USER, w!("Environment")),
        read(
            HKEY_LOCAL_MACHINE,
            w!("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment"),
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The installed apps, in the order Claude, Codex, Gemini.
pub fn installed_in(dirs: &[PathBuf]) -> Vec<Tool> {
    Kind::ALL
        .into_iter()
        .filter_map(|kind| find(dirs, kind))
        .collect()
}

fn find(dirs: &[PathBuf], kind: Kind) -> Option<Tool> {
    let name = kind.command();
    for dir in dirs {
        let exe = dir.join(format!("{name}.exe"));
        if exe.is_file() {
            return Some(Tool {
                kind,
                path: exe.clone(),
                program: exe,
                prefix: Vec::new(),
            });
        }
        let shim = dir.join(format!("{name}.cmd"));
        if shim.is_file()
            && let Some((program, prefix)) = resolve_shim(&shim, dirs)
        {
            return Some(Tool {
                kind,
                path: shim,
                program,
                prefix,
            });
        }
    }
    None
}

/// What an npm shim runs: its last `"%dp0%\…"` target, a script for `node` or a program. The
/// shim's own `node.exe` is used when there is one, as the shim itself does.
fn resolve_shim(shim: &Path, dirs: &[PathBuf]) -> Option<(PathBuf, Vec<OsString>)> {
    let text = std::fs::read_to_string(shim).ok()?;
    let dir = shim.parent()?;
    let target = text
        .split('"')
        .filter_map(|part| {
            let rest = part
                .strip_prefix("%dp0%\\")
                .or_else(|| part.strip_prefix("%~dp0\\"))?;
            let lower = rest.to_ascii_lowercase();
            [".js", ".mjs", ".cjs", ".exe"]
                .iter()
                .any(|ext| lower.ends_with(ext))
                .then(|| dir.join(rest))
        })
        .next_back()?;
    if !target.is_file() {
        return None;
    }
    if target
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Some((target, Vec::new()));
    }
    let node = std::iter::once(dir.to_path_buf())
        .chain(dirs.iter().cloned())
        .map(|d| d.join("node.exe"))
        .find(|p| p.is_file())?;
    Some((node, vec![target.into_os_string()]))
}

/// A conversation an AI keeps between replies: its ID in the AI's own history, and the empty
/// folder it runs in (Claude Code finds a session by the folder it started in).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub folder: PathBuf,
}

/// Claude Code's web tools, the only tools EditR gives it.
pub const SEARCH_TOOLS: &str = "WebSearch,WebFetch";
pub const SEARCH_NOTE: &str = "You can search the web. Link the sources you use.";
const GEMINI_LEAD: &str =
    "Answer in plain text in this reply. Don't create files or plans, and don't run commands.\n\n";
/// Gemini searches the web by itself; when search is off, EditR asks it not to.
const GEMINI_NO_SEARCH: &str = "Answer from what you know; don't search the web.\n\n";
/// The longest prompt put on agy's command line; longer ones go on its standard input.
const GEMINI_ARGUMENT_LIMIT: usize = 24_000;

/// What to ask and how.
#[derive(Clone, Debug, Default)]
pub struct Ask {
    pub model: String,
    pub effort: String,
    pub web_search: bool,
    pub seconds: u64,
    /// Leave out the owner's own MCP servers, EditR's memories among them.
    pub alone: bool,
}

/// One answer to a prompt, with no tools except web search when asked; nothing saved.
pub async fn ask(tool: &Tool, prompt: &str, options: &Ask) -> Result<String, String> {
    Ok(reply(tool, prompt, options, false, None).await?.0)
}

/// One turn of a conversation. With `keep`, the AI saves the conversation in its own history and
/// the returned session continues it; pass that as `resume` for the next turn.
pub async fn reply(
    tool: &Tool,
    prompt: &str,
    options: &Ask,
    keep: bool,
    resume: Option<&Session>,
) -> Result<(String, Option<Session>), String> {
    reply_with_driver(tool, prompt, options, keep, resume, None).await
}

pub(crate) struct Driver<'a> {
    pub engine: &'a Path,
    pub token: uuid::Uuid,
    pub mode: &'static str,
}

const DIRECT: [&str; 8] = [
    "list_apps",
    "open_app",
    "screenshot",
    "click",
    "type_text",
    "key",
    "scroll",
    "drag",
];
fn driver_args(kind: Kind, driver: &Driver<'_>) -> Vec<String> {
    use serde_json::json;
    let mode = driver.mode;
    let tools: &[&str] = if mode == "crew" {
        &["crew_start", "crew_wait", "list_apps", "usr_look"]
    } else if mode == "planner" {
        &["usr_do", "usr_look", "list_apps", "open_app"]
    } else {
        &DIRECT
    };
    let token = driver.token.to_string();
    let engine = driver.engine;
    match kind {
        Kind::Claude => {
            let config = json!({"mcpServers": {"editr_computer": {
                "command":engine, "args":["computer"],
                "env":{"EDITR_USR_PORT":token, "EDITR_USR_MODE":mode}
            }}});
            let allowed = tools
                .iter()
                .map(|t| format!("mcp__editr_computer__{t}"))
                .collect::<Vec<_>>()
                .join(",");
            vec![
                "--strict-mcp-config".into(),
                "--mcp-config".into(),
                config.to_string(),
                "--allowedTools".into(),
                allowed,
            ]
        }
        Kind::Codex => {
            let settings = [
                format!("command={}", json!(engine)),
                "args=[\"computer\"]".into(),
                format!("env={{EDITR_USR_PORT=\"{token}\",EDITR_USR_MODE=\"{mode}\"}}"),
                format!("enabled_tools={}", json!(tools)),
                "default_tools_approval_mode=\"approve\"".into(),
                "tool_timeout_sec=900".into(),
            ];
            settings
                .into_iter()
                .flat_map(|v| ["-c".into(), format!("mcp_servers.editr_computer.{v}")])
                .collect()
        }
        Kind::Gemini => {
            let allow: Vec<_> = tools
                .iter()
                .map(|t| format!("mcp(editr_computer/{t})"))
                .collect();
            vec![
                "--settings".into(),
                json!({"permissions":{"allow":allow}}).to_string(),
            ]
        }
    }
}

async fn register_driver(tool: &Tool, engine: &Path, folder: &Path) -> Result<(), String> {
    let path = engine.to_str().ok_or("Invalid engine path")?;
    let listed = run(tool, &["mcp".into(), "list".into()], None, folder, 20).await?;
    if let Some(line) = listed
        .lines()
        .find(|l| l.split_whitespace().next() == Some("editr_computer"))
    {
        if !line.ends_with(&format!("{path} computer")) {
            return Err("Antigravity already has a different editr_computer entry.".into());
        }
        return Ok(());
    }
    let answer = run(
        tool,
        &["mcp", "add", "editr_computer", path, "computer"].map(String::from),
        None,
        folder,
        20,
    )
    .await?;
    if !answer.contains("Added") {
        return Err("Couldn’t register Computer Use with Antigravity.".into());
    }
    Ok(())
}

pub(crate) async fn drive(
    tool: &Tool,
    prompt: &str,
    options: &Ask,
    driver: Driver<'_>,
) -> Result<String, String> {
    reply_with_driver(tool, prompt, options, false, None, Some(driver))
        .await
        .map(|x| x.0)
}

async fn reply_with_driver(
    tool: &Tool,
    prompt: &str,
    options: &Ask,
    keep: bool,
    resume: Option<&Session>,
    driver: Option<Driver<'_>>,
) -> Result<(String, Option<Session>), String> {
    // Antigravity has no switch that takes its file tools and servers away.
    if options.alone && tool.kind == Kind::Gemini {
        return Err("Gemini can't be kept away from files, so apps can't ask it.".into());
    }
    let keep = keep || resume.is_some();
    let seconds = if options.seconds == 0 {
        300
    } else {
        options.seconds
    };
    let temp = std::env::temp_dir();
    let folder = match resume {
        Some(s) => s.folder.clone(),
        None => temp.join(format!(
            "{}{}",
            if keep { "editr-chat-" } else { "editr-ai-" },
            super::uuid()
        )),
    };
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let _cleanup = (!keep).then(|| Remove(folder.clone()));
    // Codex writes its answer to a file beside the folder, so the folder stays empty.
    let answer_file = temp.join(format!("editr-answer-{}.txt", super::uuid()));
    let _answer_cleanup = Remove(answer_file.clone());
    let asked = if options.web_search {
        format!("{prompt}\n\n{SEARCH_NOTE}")
    } else {
        prompt.to_owned()
    };
    let mut args: Vec<String> = Vec::new();
    let mut new_id: Option<String> = None;
    let mut input = asked.clone();
    let model = (!options.model.is_empty()).then_some(options.model.as_str());
    let effort = (!options.effort.is_empty()).then_some(options.effort.as_str());
    match tool.kind {
        Kind::Claude => {
            // With no prompt argument, `claude -p` reads the prompt from standard input.
            args.extend([
                "-p".into(),
                "--tools".into(),
                if options.web_search {
                    SEARCH_TOOLS.into()
                } else {
                    String::new()
                },
            ]);
            if options.web_search {
                args.extend(["--allowedTools".into(), SEARCH_TOOLS.into()]);
            }
            if options.alone {
                args.push("--strict-mcp-config".into());
            }
            if let Some(resume) = resume {
                args.extend(["--resume".into(), resume.id.clone()]);
            } else if keep {
                let id = super::uuid();
                args.extend(["--session-id".into(), id.clone()]);
                new_id = Some(id);
            } else {
                args.push("--no-session-persistence".into());
            }
            if let Some(model) = model {
                args.extend(["--model".into(), model.into()]);
            }
            if let Some(effort) = effort {
                args.extend(["--effort".into(), effort.into()]);
            }
            // The stream names the model that answered, so names follow Claude Code's versions,
            // and reports the plan's limits for Settings › Usage, as on the Mac.
            args.extend([
                "--output-format".into(),
                "stream-json".into(),
                "--verbose".into(),
            ]);
        }
        Kind::Codex => {
            let answer = answer_file.to_string_lossy().into_owned();
            if options.alone {
                args.push("exec".into());
                args.extend(codex_alone());
                args.extend(["--skip-git-repo-check", "--color", "never", "-o"].map(String::from));
                args.push(answer);
                args.push("--ephemeral".into());
            } else if resume.is_some() {
                // `exec resume` has no --sandbox option; the config key does the same.
                args.extend(
                    [
                        "exec",
                        "resume",
                        "-c",
                        "sandbox_mode=\"read-only\"",
                        "--skip-git-repo-check",
                        "-o",
                    ]
                    .map(String::from),
                );
                args.push(answer);
            } else {
                args.extend(
                    [
                        "exec",
                        "--sandbox",
                        "read-only",
                        "--skip-git-repo-check",
                        "--color",
                        "never",
                        "-o",
                    ]
                    .map(String::from),
                );
                args.push(answer);
                args.push(if keep { "--json" } else { "--ephemeral" }.into());
            }
            // `exec` reads the web_search setting, not --search, so it's set on or off every time.
            args.extend(["-c".into(), codex_search(options.web_search).into()]);
            if let Some(model) = model {
                args.extend(["-m".into(), model.into()]);
            }
            if let Some(effort) = effort {
                args.extend(["-c".into(), format!("model_reasoning_effort=\"{effort}\"")]);
            }
            if let Some(resume) = resume {
                args.push(resume.id.clone());
            }
            // "-" reads the prompt from standard input.
            args.push("-".into());
        }
        Kind::Gemini => {
            args.extend([
                "--sandbox".into(),
                "--output-format".into(),
                if keep { "json" } else { "text" }.into(),
                "--print-timeout".into(),
                format!("{seconds}s"),
            ]);
            if let Some(resume) = resume {
                args.extend(["--conversation".into(), resume.id.clone()]);
            }
            if let Some(model) = model {
                args.extend(["--model".into(), model.into()]);
            }
            if let Some(effort) = effort {
                args.extend(["--effort".into(), effort.into()]);
            }
            args.push("-p".into());
            // The lead line also keeps a prompt from starting with "/", which agy reads as a command.
            let lead = if options.web_search {
                GEMINI_LEAD.to_owned()
            } else {
                format!("{GEMINI_LEAD}{GEMINI_NO_SEARCH}")
            };
            if asked.len() <= GEMINI_ARGUMENT_LIMIT {
                args.push(format!("{lead}{asked}"));
                input.clear();
            } else {
                args.push(format!("{lead}The request is the text on standard input."));
            }
        }
    }
    let mut token = None;
    if let Some(d) = driver.as_ref() {
        let at = match tool.kind {
            Kind::Claude => args.len(),
            Kind::Codex => args.len() - 1,
            Kind::Gemini => {
                register_driver(tool, d.engine, &folder).await?;
                token = Some((d.token, d.mode));
                args.len() - 2
            }
        };
        args.splice(at..at, driver_args(tool.kind, d));
    }
    let output = launch(
        tool,
        &args,
        Some(&input),
        &folder,
        seconds,
        token,
        driver.is_some(),
    )
    .await?;
    let mut text = output.clone();
    match tool.kind {
        Kind::Claude => {
            super::usage::heard_from_claude(&output);
            if let Some((answer, failed, ids)) = super::claude_models::reply(&output) {
                super::claude_models::learn(&ids);
                if failed {
                    return Err(if answer.trim().is_empty() {
                        "Claude Code couldn't answer.".into()
                    } else {
                        answer
                    });
                }
                text = answer;
            }
        }
        Kind::Codex => {
            if keep && resume.is_none() {
                new_id = codex_thread(&output);
            }
            match std::fs::read_to_string(&answer_file) {
                Ok(saved) if !saved.trim().is_empty() => text = saved,
                _ if keep => return Err("Codex didn't answer.".into()),
                _ => {}
            }
        }
        Kind::Gemini => {
            if keep {
                let (answer, conversation) = gemini_answer(&output)?;
                text = answer;
                if resume.is_none() {
                    new_id = conversation;
                }
            }
        }
    }
    if !keep {
        return Ok((text, None));
    }
    if let Some(resume) = resume {
        return Ok((text, Some(resume.clone())));
    }
    Ok((text, new_id.map(|id| Session { id, folder })))
}

/// Codex's setting for live web search, or none.
pub fn codex_search(on: bool) -> &'static str {
    if on {
        "web_search=\"live\""
    } else {
        "web_search=\"disabled\""
    }
}

/// The thread ID in Codex's JSON events.
pub fn codex_thread(jsonl: &str) -> Option<String> {
    jsonl
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|event| event["type"] == "thread.started")
        .and_then(|event| event["thread_id"].as_str().map(String::from))
}

/// Antigravity's JSON answer: the reply and the conversation to continue.
pub fn gemini_answer(json: &str) -> Result<(String, Option<String>), String> {
    let root: Value = serde_json::from_str(json.trim())
        .map_err(|_| "Gemini's answer couldn't be read.".to_owned())?;
    let status = root["status"].as_str().unwrap_or("SUCCESS");
    match root["response"].as_str() {
        Some(text) if status == "SUCCESS" => Ok((
            text.to_owned(),
            root["conversation_id"].as_str().map(String::from),
        )),
        _ => Err(match root["status"].as_str() {
            Some(s) => format!("Gemini didn't answer ({s})."),
            None => "Gemini didn't answer.".into(),
        }),
    }
}

/// A model an AI offers, with the effort levels it supports.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Model {
    pub slug: String,
    pub name: String,
    pub efforts: Vec<String>,
}

/// Codex's own list of the models it offers.
pub async fn codex_models(tool: &Tool) -> Vec<Model> {
    let Ok(json) = run(
        tool,
        &["debug".into(), "models".into()],
        None,
        &std::env::temp_dir(),
        20,
    )
    .await
    else {
        return Vec::new();
    };
    parse_codex_models(&json)
}

pub fn parse_codex_models(json: &str) -> Vec<Model> {
    let Ok(root) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    root["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["visibility"] == "list")
        .filter_map(|m| {
            let slug = m["slug"].as_str()?.to_owned();
            Some(Model {
                name: m["display_name"].as_str().unwrap_or(&slug).to_owned(),
                efforts: m["supported_reasoning_levels"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|l| l["effort"].as_str().map(String::from))
                    .collect(),
                slug,
            })
        })
        .collect()
}

/// Antigravity's models, one per Gemini model, with the effort levels it offers for each.
pub async fn gemini_models(tool: &Tool) -> Vec<Model> {
    match run(tool, &["models".into()], None, &std::env::temp_dir(), 30).await {
        Ok(text) => parse_gemini_models(&text),
        Err(_) => Vec::new(),
    }
}

pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// `agy models` prints `slug<TAB>Name (Effort)` per line, with the effort also at the end of the
/// slug, such as `gemini-4-hydrogen-high`.
pub fn parse_gemini_models(text: &str) -> Vec<Model> {
    let mut order: Vec<String> = Vec::new();
    let mut names: std::collections::HashMap<String, String> = Default::default();
    let mut efforts: std::collections::HashMap<String, Vec<String>> = Default::default();
    for line in text.lines() {
        let Some((slug, name)) = line.split_once('\t') else {
            continue;
        };
        let (mut slug, mut name) = (slug.trim().to_owned(), name.trim().to_owned());
        if !slug.contains('-') || slug.contains(' ') {
            continue;
        }
        if let Some(level) = EFFORTS.iter().find(|l| slug.ends_with(&format!("-{l}"))) {
            slug.truncate(slug.len() - level.len() - 1);
            let list = efforts.entry(slug.clone()).or_default();
            if !list.iter().any(|l| l == level) {
                list.push((*level).into());
            }
            if let Some(open) = name.rfind('(') {
                name = name[..open].trim().to_owned();
            }
        }
        if !names.contains_key(&slug) {
            order.push(slug.clone());
            names.insert(slug.clone(), name);
        }
    }
    order
        .into_iter()
        .map(|slug| Model {
            name: names.get(&slug).cloned().unwrap_or_else(|| slug.clone()),
            efforts: EFFORTS
                .iter()
                .filter(|l| {
                    efforts
                        .get(&slug)
                        .is_some_and(|e| e.iter().any(|x| x == *l))
                })
                .map(|l| (*l).to_owned())
                .collect(),
            slug,
        })
        .collect()
}

/// Codex's own settings file, or nothing when there is none.
fn codex_config() -> String {
    std::env::var_os("USERPROFILE")
        .map(|home| PathBuf::from(home).join(".codex").join("config.toml"))
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default()
}

/// Codex with nothing but the message, as the Mac's `AICommand.codexAlone`: without the owner's
/// settings, so none of their servers, plugins or rules, and without a shell, pictures, connected
/// apps or helpers. A Codex that doesn't know one of these switches stops with an error instead of
/// running without it. The profile is a second lock: read-only mode can read any file.
pub fn codex_alone() -> Vec<String> {
    let mut args = vec!["--ignore-user-config".to_owned(), "--ignore-rules".into()];
    for feature in ["shell_tool", "unified_exec", "apps", "plugins"] {
        args.extend(["--disable".into(), feature.into()]);
    }
    for feature in [
        "view_image",
        "remote_plugin",
        "multi_agent",
        "computer_use",
        "browser_use",
        "browser_use_external",
        "in_app_browser",
        "hooks",
        "image_generation",
        "goals",
    ] {
        args.extend(["-c".into(), format!("features.{feature}=false")]);
    }
    for setting in [
        "default_permissions=\"alone\"",
        "permissions.alone.filesystem={\":minimal\"=\"read\"}",
    ] {
        args.extend(["-c".into(), setting.into()]);
    }
    args
}

/// The model Codex uses by default, from its own settings.
pub fn codex_default_model() -> String {
    codex_config()
        .lines()
        .find(|l| l.starts_with("model") && !l.starts_with("model_"))
        .and_then(|l| l.split_once('='))
        .map(|(_, v)| v.trim().trim_matches('"').to_owned())
        .unwrap_or_default()
}

/// Run an app and return its output. The prompt, if any, goes on standard input; output is read
/// as it arrives, so a long answer never stalls the app. The app and everything it started are
/// stopped after `seconds`, or when the returned future is dropped (Stop).
pub async fn run(
    tool: &Tool,
    args: &[String],
    input: Option<&str>,
    folder: &Path,
    seconds: u64,
) -> Result<String, String> {
    launch(tool, args, input, folder, seconds, None, false).await
}

async fn launch(
    tool: &Tool,
    args: &[String],
    input: Option<&str>,
    folder: &Path,
    seconds: u64,
    token: Option<(uuid::Uuid, &'static str)>,
    direct: bool,
) -> Result<String, String> {
    let label = tool
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| tool.name().into());
    let mut command = tokio::process::Command::new(&tool.program);
    command
        .args(&tool.prefix)
        .args(args)
        .current_dir(folder)
        // The permission hook steps aside for EditR's own runs.
        .env("EDITR_EXPLAINING", "1")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command
        .env_remove("EDITR_USR_PORT")
        .env_remove("EDITR_USR_MODE");
    if let Some((id, mode)) = token {
        command
            .env("EDITR_USR_PORT", id.to_string())
            .env("EDITR_USR_MODE", mode);
    }
    command.creation_flags(CREATE_NO_WINDOW);
    let mut child = command
        .spawn()
        .map_err(|e| format!("{label} couldn't start: {e}"))?;
    let _job = child.raw_handle().and_then(super::job::Job::holding);
    if direct && _job.is_none() {
        return Err("Couldn’t start a stoppable driver.".into());
    }
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        let text = text.to_owned();
        tokio::spawn(async move {
            let _ = stdin.write_all(text.as_bytes()).await;
            let _ = stdin.shutdown().await;
        });
    }
    let output =
        match tokio::time::timeout(Duration::from_secs(seconds), child.wait_with_output()).await {
            Ok(Ok(output)) => output,
            Ok(Err(e)) => return Err(format!("{label} stopped unexpectedly: {e}")),
            Err(_) => return Err(format!("{label} took too long and was stopped.")),
        };
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    Err(failure(
        &label,
        &String::from_utf8_lossy(&output.stdout),
        &String::from_utf8_lossy(&output.stderr),
    ))
}

/// What to tell the owner when an AI app stops with an error: its own words, which Claude Code
/// writes as a JSON result on its output and the others as the last line of their errors. Only
/// an error about signing in says to sign in again.
fn failure(label: &str, output: &str, errors: &str) -> String {
    let result = output.lines().rev().find_map(|line| {
        let value: Value = serde_json::from_str(line.trim()).ok()?;
        (value["is_error"] == true)
            .then(|| value["result"].as_str().map(str::to_owned))
            .flatten()
    });
    let last = || {
        errors
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .map(str::to_owned)
    };
    let detail: String = result
        .or_else(last)
        .unwrap_or_default()
        .trim()
        .trim_end_matches('.')
        .chars()
        .take(200)
        .collect();
    let lower = detail.to_lowercase();
    let signed_out = [
        "auth",
        "login",
        "log in",
        "sign in",
        "signed in",
        "oauth",
        "credential",
        "api key",
        "401",
    ]
    .iter()
    .any(|word| lower.contains(word));
    match (detail.is_empty(), signed_out) {
        (true, _) => format!("{label} stopped with an error. Is it signed in?"),
        (false, true) => format!(
            "{label} isn't signed in ({detail}). Sign in to it again in a terminal, then try again."
        ),
        (false, false) => format!("{label} stopped with an error: {detail}."),
    }
}

/// Removes a file or folder when dropped.
struct Remove(PathBuf);
impl Drop for Remove {
    fn drop(&mut self) {
        if self.0.is_dir() {
            let _ = std::fs::remove_dir_all(&self.0);
        } else {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_say_what_the_app_said() {
        let claude = r#"{"type":"result","is_error":true,"result":"Failed to authenticate: OAuth session expired and could not be refreshed"}"#;
        assert_eq!(
            failure("claude.exe", claude, ""),
            "claude.exe isn't signed in (Failed to authenticate: OAuth session expired and could not be refreshed). Sign in to it again in a terminal, then try again."
        );
        assert_eq!(
            failure(
                "codex.cmd",
                "",
                "warning\nerror: the model is overloaded.\n"
            ),
            "codex.cmd stopped with an error: error: the model is overloaded."
        );
        assert_eq!(
            failure("agy.exe", "", ""),
            "agy.exe stopped with an error. Is it signed in?"
        );
    }

    #[test]
    fn shims_are_read_without_cmd() {
        let dir = tempfile::TempDir::new().unwrap();
        let d = dir.path();
        // npm's shim for a script, beside its own node.exe.
        std::fs::create_dir_all(d.join("node_modules/@anthropic-ai/claude-code")).unwrap();
        std::fs::write(d.join("node_modules/@anthropic-ai/claude-code/cli.js"), "").unwrap();
        std::fs::write(d.join("node.exe"), "").unwrap();
        std::fs::write(
            d.join("claude.cmd"),
            "@ECHO off\r\nGOTO start\r\n:find_dp0\r\nSET dp0=%~dp0\r\nEXIT /b\r\n:start\r\nSETLOCAL\r\nCALL :find_dp0\r\n\r\nIF EXIST \"%dp0%\\node.exe\" (\r\n  SET \"_prog=%dp0%\\node.exe\"\r\n) ELSE (\r\n  SET \"_prog=node\"\r\n)\r\n\r\nendLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\"  \"%dp0%\\node_modules\\@anthropic-ai\\claude-code\\cli.js\" %*\r\n",
        )
        .unwrap();
        // A shim for a program.
        std::fs::create_dir_all(d.join("node_modules/@openai/codex/bin")).unwrap();
        std::fs::write(d.join("node_modules/@openai/codex/bin/codex.exe"), "").unwrap();
        std::fs::write(
            d.join("codex.cmd"),
            "@\"%dp0%\\node_modules\\@openai\\codex\\bin\\codex.exe\" %*\r\n",
        )
        .unwrap();
        let found = installed_in(&[d.to_path_buf()]);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].kind, Kind::Claude);
        assert_eq!(found[0].program, d.join("node.exe"));
        assert_eq!(
            PathBuf::from(&found[0].prefix[0]),
            d.join("node_modules\\@anthropic-ai\\claude-code\\cli.js")
        );
        assert_eq!(found[1].kind, Kind::Codex);
        assert_eq!(
            found[1].program,
            d.join("node_modules\\@openai\\codex\\bin\\codex.exe")
        );
        assert!(found[1].prefix.is_empty());
        // A real program wins over a shim, and a shim whose script is gone is skipped.
        std::fs::write(d.join("agy.cmd"), "\"%dp0%\\missing.js\" %*").unwrap();
        assert!(
            installed_in(&[d.to_path_buf()])
                .iter()
                .all(|t| t.kind != Kind::Gemini)
        );
        std::fs::write(d.join("agy.exe"), "").unwrap();
        let gemini = installed_in(&[d.to_path_buf()]).pop().unwrap();
        assert_eq!(
            (gemini.kind, gemini.program),
            (Kind::Gemini, d.join("agy.exe"))
        );
    }

    #[test]
    fn search_covers_the_installers_places() {
        let dirs = search_dirs();
        if let Some(appdata) = std::env::var_os("APPDATA") {
            assert!(dirs.contains(&PathBuf::from(appdata).join("npm")));
        }
    }

    #[test]
    fn answers_and_models_are_read_like_the_mac() {
        assert_eq!(
            codex_thread(
                "{\"type\":\"turn\"}\n{\"type\":\"thread.started\",\"thread_id\":\"t-1\"}\n"
            ),
            Some("t-1".into())
        );
        assert_eq!(
            gemini_answer("{\"status\":\"SUCCESS\",\"response\":\"Hi\",\"conversation_id\":\"c\"}")
                .unwrap(),
            ("Hi".into(), Some("c".into()))
        );
        assert_eq!(
            gemini_answer("{\"status\":\"BLOCKED\"}").unwrap_err(),
            "Gemini didn't answer (BLOCKED)."
        );
        let models = parse_gemini_models(
            "Available models:\ngemini-4-hydrogen-high\tGemini 4 Hydrogen (High)\ngemini-4-hydrogen-low\tGemini 4 Hydrogen (Low)\ngemini-4-flash\tGemini 4 Flash\n",
        );
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].slug, "gemini-4-hydrogen");
        assert_eq!(models[0].name, "Gemini 4 Hydrogen");
        assert_eq!(models[0].efforts, ["low", "high"]);
        assert!(models[1].efforts.is_empty());
        let codex = parse_codex_models(
            r#"{"models":[{"slug":"gpt-6","display_name":"GPT-6","visibility":"list","supported_reasoning_levels":[{"effort":"low"},{"effort":"high"}]},{"slug":"x","visibility":"hide"}]}"#,
        );
        assert_eq!(
            codex,
            [Model {
                slug: "gpt-6".into(),
                name: "GPT-6".into(),
                efforts: vec!["low".into(), "high".into()]
            }]
        );
    }
}

#[cfg(test)]
#[test]
fn direct_configs_are_scoped() {
    let d = Driver {
        engine: Path::new(r"C:\Program Files\EditR\editr-engine.exe"),
        token: uuid::Uuid::new_v4(),
        mode: "direct",
    };
    for kind in Kind::ALL {
        let args = driver_args(kind, &d);
        let body = args.join(" ");
        for t in DIRECT {
            assert!(body.contains(t))
        }
        assert_eq!(body.contains(&d.token.to_string()), kind != Kind::Gemini);
        assert!(!body.contains("usr_do"));
        let crew = driver_args(kind, &Driver { mode: "crew", ..d }).join(" ");
        assert!(
            crew.contains("crew_start")
                && crew.contains("crew_wait")
                && !crew.contains("screenshot")
        );
        let delegated = driver_args(
            kind,
            &Driver {
                mode: "planner",
                ..d
            },
        )
        .join(" ");
        assert!(delegated.contains("usr_do") && delegated.contains("usr_look"));
        assert!(!delegated.contains("screenshot") && !delegated.contains("type_text"));
        if kind == Kind::Claude {
            assert!(body.contains("--strict-mcp-config"))
        }
    }
}

// Run explicitly with the locally built stand-in. No registry discovery or real AI.
#[cfg(test)]
#[tokio::test]
async fn isolated_direct_turns() {
    let Some(fake) = std::env::var_os("EDITR_TEST_DIRECT_FAKE") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    for name in ["claude.exe", "codex.exe", "agy.exe"] {
        std::fs::copy(&fake, dir.path().join(name)).unwrap();
    }
    let tools = installed_in(&[dir.path().to_path_buf()]);
    assert_eq!(tools.len(), 3);
    let engine = dir.path().join("fake engine.exe");
    for t in &tools {
        let token = uuid::Uuid::new_v4();
        let options = Ask::default();
        let answer = drive(
            t,
            "ANSWER:Direct",
            &options,
            Driver {
                engine: &engine,
                token,
                mode: "direct",
            },
        )
        .await
        .unwrap();
        assert_eq!(answer.trim(), "Direct");
        let planner = drive(
            t,
            "ANSWER:Planner",
            &options,
            Driver {
                engine: &engine,
                token: uuid::Uuid::new_v4(),
                mode: "planner",
            },
        )
        .await
        .unwrap();
        assert_eq!(planner.trim(), "Planner");
        let answer = ask(t, "ANSWER:Ordinary", &options).await.unwrap();
        assert_eq!(answer.trim(), "Ordinary");
        let log = std::fs::read_to_string(dir.path().join("calls.jsonl")).unwrap();
        let mut calls = log
            .lines()
            .rev()
            .map(|l| serde_json::from_str::<Value>(l).unwrap());
        let regular = calls.next().unwrap();
        let planner = calls.next().unwrap();
        assert!(planner["args"].to_string().contains("usr_do"));
        assert!(!planner["args"].to_string().contains("screenshot"));
        if t.kind == Kind::Gemini {
            assert_eq!(planner["direct"], "planner");
            let registration = calls.next().unwrap();
            assert_eq!(registration["args"], serde_json::json!(["mcp", "list"]));
            assert_eq!(registration["has_port"], false);
        }
        let direct = calls.next().unwrap();
        assert_eq!(regular["has_port"], false);
        assert!(!regular.to_string().contains("editr_computer"));
        assert!(direct["args"].to_string().contains("editr_computer"));
        if t.kind == Kind::Gemini {
            assert_eq!(direct["has_port"], true);
            assert_eq!(direct["direct"], "direct");
            let file = dir.path().join("registered-server");
            assert!(
                !std::fs::read_to_string(&file)
                    .unwrap()
                    .contains(&token.to_string())
            );
            std::fs::write(&file, "editr_computer different").unwrap();
            assert!(register_driver(t, &engine, dir.path()).await.is_err());
            assert_eq!(
                std::fs::read_to_string(file).unwrap(),
                "editr_computer different"
            );
        } else {
            assert!(direct["args"].to_string().contains(&token.to_string()))
        }
    }
}
