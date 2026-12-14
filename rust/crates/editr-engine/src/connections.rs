//! Connecting AI apps to EditR's MCP server, `editr-engine mcp`.
//!
//! Each app keeps its MCP servers in its own settings file. EditR adds one server named
//! `editr` and leaves everything else as it was. Before EditR first changes a file it keeps a
//! copy beside it, ending `.before-editr`.
//!
//! - Claude Code keeps user servers in `~/.claude.json`, a file it rewrites while it runs, so
//!   EditR changes it only through `claude mcp add --scope user` and `claude mcp remove`.
//! - Claude Desktop reads `~/Library/Application Support/Claude/claude_desktop_config.json` on a
//!   Mac and `%APPDATA%\Claude\claude_desktop_config.json` on Windows.
//! - Codex, in the terminal and in ChatGPT, reads `[mcp_servers.editr]` in `~/.codex/config.toml`.
//! - Antigravity, its CLI and its editor, reads `~/.gemini/config/mcp_config.json`.
//!
//! A server counts as EditR's when its command is an `editr-engine` and its arguments are
//! `mcp`, whatever it is called. It is current when that command is this engine.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const APPS: [&str; 4] = ["claude", "claude-desktop", "codex", "antigravity"];
/// The name EditR gives its server in each app.
pub const NAME: &str = "editr";

/// The settings file each app keeps its MCP servers in, under a home folder.
pub fn config_file(home: &Path, app: &str) -> Result<PathBuf> {
    Ok(match app {
        "claude" => home.join(".claude.json"),
        "claude-desktop" if cfg!(windows) => {
            home.join("AppData/Roaming/Claude/claude_desktop_config.json")
        }
        "claude-desktop" => {
            home.join("Library/Application Support/Claude/claude_desktop_config.json")
        }
        "codex" => home.join(".codex/config.toml"),
        "antigravity" => home.join(".gemini/config/mcp_config.json"),
        _ => bail!("Unknown app: {app}"),
    })
}

/// An app's EditR server as its settings file holds it.
#[derive(Debug, PartialEq)]
pub struct Found {
    /// The server's name in the app.
    pub name: String,
    /// The helper it runs.
    pub command: String,
}

/// `editr-engine`, or `editr-engine.exe` on Windows.
fn is_engine(command: &str) -> bool {
    if cfg!(windows) {
        Path::new(command)
            .file_stem()
            .is_some_and(|n| n.eq_ignore_ascii_case("editr-engine"))
    } else {
        Path::new(command)
            .file_name()
            .is_some_and(|n| n == "editr-engine")
    }
}
/// Whether a server's command is this engine. Windows paths ignore case.
fn same_exe(command: &str, exe: &Path) -> bool {
    if cfg!(windows) {
        command
            .replace('/', "\\")
            .eq_ignore_ascii_case(&exe.display().to_string().replace('/', "\\"))
    } else {
        Path::new(command) == exe
    }
}
fn is_ours(server: &Value) -> bool {
    server["command"].as_str().is_some_and(is_engine)
        && server["args"]
            .as_array()
            .is_some_and(|a| a.len() == 1 && a[0] == "mcp")
}

fn read_json(path: &Path) -> Result<Value> {
    match std::fs::read_to_string(path) {
        Ok(t) if t.trim().is_empty() => Ok(json!({})),
        Ok(t) => {
            let v: Value = serde_json::from_str(&t).with_context(|| {
                format!(
                    "{} is not valid JSON, so EditR left it alone",
                    path.display()
                )
            })?;
            ensure!(
                v.is_object(),
                "{} does not hold a JSON object, so EditR left it alone",
                path.display()
            );
            Ok(v)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e.into()),
    }
}
fn read_text(path: &Path) -> Result<String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e.into()),
    }
}

/// Keep the file as it was before EditR first changed it.
fn back_up(path: &Path) -> Result<()> {
    let mut name = path.file_name().context("No file name")?.to_os_string();
    name.push(".before-editr");
    let backup = path.with_file_name(name);
    if path.exists() && !backup.exists() {
        std::fs::copy(path, &backup)
            .with_context(|| format!("Couldn't keep a copy of {}", path.display()))?;
    }
    Ok(())
}
fn write(path: &Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    back_up(path)?;
    editr_core::storage::atomic(path, text.as_bytes(), 0o600)
}

/// EditR's server in a JSON file with an `mcpServers` object.
fn find_json(root: &Value) -> Option<Found> {
    let servers = root["mcpServers"].as_object()?;
    // The usual name first, then any other entry that runs EditR.
    let named = servers.get(NAME).filter(|s| is_ours(s)).map(|s| (NAME, s));
    named
        .or_else(|| {
            servers
                .iter()
                .find(|(_, s)| is_ours(s))
                .map(|(k, s)| (k.as_str(), s))
        })
        .map(|(name, s)| Found {
            name: name.into(),
            command: s["command"].as_str().unwrap_or_default().into(),
        })
}
fn set_json(root: &mut Value, exe: Option<&Path>) -> Result<()> {
    let obj = root.as_object_mut().context("Not a JSON object")?;
    let servers = obj.entry("mcpServers").or_insert_with(|| json!({}));
    let servers = servers
        .as_object_mut()
        .context("mcpServers is not a JSON object, so EditR left it alone")?;
    // Drop every older EditR entry, and anything else called editr only when replacing it.
    servers.retain(|k, s| !is_ours(s) && (exe.is_none() || k != NAME));
    if let Some(exe) = exe {
        servers.insert(
            NAME.into(),
            json!({"command": exe.display().to_string(), "args": ["mcp"]}),
        );
    } else if servers.is_empty() {
        obj.remove("mcpServers");
    }
    Ok(())
}

// Codex's TOML. EditR reads and writes only its own table, as lines, so comments and the
// layout of everything else stay as the owner left them.
const TABLE: &str = "[mcp_servers.editr]";
fn table_name(line: &str) -> Option<&str> {
    let t = line.trim();
    let t = t.strip_prefix("[[").or_else(|| t.strip_prefix('['))?;
    let end = t.find(']')?;
    Some(t[..end].trim())
}
fn is_editr_table(name: &str) -> bool {
    let n = name.replace(['"', ' '], "");
    n == "mcp_servers.editr" || n.starts_with("mcp_servers.editr.")
}
fn toml_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}
fn toml_unquote(value: &str) -> Option<String> {
    let v = value.trim();
    if let Some(inner) = v.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        return Some(inner.into());
    }
    let inner = v.strip_prefix('"')?.strip_suffix('"')?;
    Some(inner.replace("\\\"", "\"").replace("\\\\", "\\"))
}
fn find_toml(text: &str) -> Result<Option<Found>> {
    let mut inside = false;
    let mut command = None;
    for line in text.lines() {
        if let Some(name) = table_name(line) {
            inside = name.replace(['"', ' '], "") == "mcp_servers.editr";
            continue;
        }
        let t = line.trim();
        if !inside {
            // An editr server written another way, which EditR can't change safely.
            let key = t
                .split('=')
                .next()
                .unwrap_or_default()
                .replace(['"', ' '], "");
            if key.starts_with("mcp_servers.editr") || (key == "editr" && t.contains("command")) {
                bail!(
                    "Codex's config.toml sets up editr in a form EditR doesn't change. Remove it there, then connect again."
                );
            }
            continue;
        }
        if let Some((key, value)) = t.split_once('=')
            && key.trim() == "command"
        {
            command = toml_unquote(value.split(" #").next().unwrap_or(value));
        }
    }
    Ok(command.map(|command| Found {
        name: NAME.into(),
        command,
    }))
}
fn set_toml(text: &str, exe: Option<&Path>) -> Result<String> {
    find_toml(text)?;
    let mut kept: Vec<&str> = Vec::new();
    let mut skipping = false;
    for line in text.lines() {
        if let Some(name) = table_name(line) {
            skipping = is_editr_table(name);
        }
        if !skipping {
            kept.push(line);
        }
    }
    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }
    let mut out = kept.join("\n");
    if let Some(exe) = exe {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&format!(
            "{TABLE}\ncommand = {}\nargs = [\"mcp\"]",
            toml_string(&exe.display().to_string())
        ));
    }
    if !out.is_empty() {
        out.push('\n');
    }
    Ok(out)
}

/// EditR's server in an app, if it has one.
pub fn find(home: &Path, app: &str) -> Result<Option<Found>> {
    let path = config_file(home, app)?;
    if app == "codex" {
        find_toml(&read_text(&path)?)
    } else {
        Ok(find_json(&read_json(&path)?))
    }
}

/// Whether each app runs EditR's server, and whether it runs this engine.
pub fn status(home: &Path, exe: &Path) -> Value {
    let mut out = serde_json::Map::new();
    for app in APPS {
        let file = config_file(home, app)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let entry = match find(home, app) {
            Ok(found) => json!({
                "file": file,
                "connected": found.is_some(),
                "current": found.as_ref().is_some_and(|f| same_exe(&f.command, exe)),
                "command": found.map(|f| f.command),
            }),
            Err(e) => {
                json!({"file": file, "connected": false, "current": false, "error": e.to_string()})
            }
        };
        out.insert(app.into(), entry);
    }
    Value::Object(out)
}

/// Run Claude Code's own `mcp` command, so it changes the file it keeps rewriting.
fn claude(cli: &Path, args: &[&str]) -> Result<()> {
    // An npm install runs `claude` with the node beside it, which an app's PATH lacks.
    #[cfg(windows)]
    let path = {
        let mut dirs: Vec<PathBuf> = cli.parent().map(Path::to_path_buf).into_iter().collect();
        if let Some(rest) = std::env::var_os("PATH") {
            dirs.extend(std::env::split_paths(&rest));
        }
        std::env::join_paths(dirs).unwrap_or_default()
    };
    #[cfg(not(windows))]
    let path = {
        let mut path = cli
            .parent()
            .map(|d| d.as_os_str().to_owned())
            .unwrap_or_default();
        if let Some(rest) = std::env::var_os("PATH") {
            path.push(":");
            path.push(rest);
        }
        path
    };
    let out = Command::new(cli)
        .args(args)
        .env("PATH", path)
        .env("EDITR_EXPLAINING", "1")
        .stdin(std::process::Stdio::null())
        .output()
        .with_context(|| format!("Couldn't run {}", cli.display()))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let detail = err
            .lines()
            .rfind(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        bail!(
            "Claude Code couldn't change its settings{}",
            if detail.is_empty() {
                String::new()
            } else {
                format!(": {detail}")
            }
        );
    }
    Ok(())
}

/// Connect an app to this engine, replacing an older EditR server. Claude Code needs its
/// command-line tool, `cli`.
pub fn add(home: &Path, app: &str, exe: &Path, cli: Option<&Path>) -> Result<()> {
    let path = config_file(home, app)?;
    match app {
        "claude" => {
            let old = find(home, app)?;
            if old
                .as_ref()
                .is_some_and(|o| same_exe(&o.command, exe) && o.name == NAME)
            {
                return Ok(());
            }
            let cli = cli.context("Claude Code's command-line tool wasn't found")?;
            if let Some(old) = old {
                back_up(&path)?;
                claude(cli, &["mcp", "remove", "--scope", "user", &old.name])?;
            }
            back_up(&path)?;
            let exe = exe.display().to_string();
            claude(
                cli,
                &["mcp", "add", "--scope", "user", NAME, "--", &exe, "mcp"],
            )?;
            ensure!(
                find(home, app)?.is_some(),
                "Claude Code said it added EditR, but its settings don't show it"
            );
        }
        "codex" => {
            let text = read_text(&path)?;
            write(&path, &set_toml(&text, Some(exe))?)?;
        }
        _ => {
            let mut root = read_json(&path)?;
            set_json(&mut root, Some(exe))?;
            write(&path, &(serde_json::to_string_pretty(&root)? + "\n"))?;
        }
    }
    Ok(())
}

/// Disconnect an app from EditR, leaving its other servers as they were.
pub fn remove(home: &Path, app: &str, cli: Option<&Path>) -> Result<()> {
    let path = config_file(home, app)?;
    let Some(found) = find(home, app)? else {
        return Ok(());
    };
    match app {
        "claude" => {
            let cli = cli.context("Claude Code's command-line tool wasn't found")?;
            back_up(&path)?;
            claude(cli, &["mcp", "remove", "--scope", "user", &found.name])?;
        }
        "codex" => write(&path, &set_toml(&read_text(&path)?, None)?)?,
        _ => {
            let mut root = read_json(&path)?;
            set_json(&mut root, None)?;
            write(&path, &(serde_json::to_string_pretty(&root)? + "\n"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn windows_engines_and_claude_desktop() {
        assert!(is_engine(r"C:\Program Files\EditR\editr-engine.exe"));
        assert!(is_engine("C:/x/EDITR-ENGINE.EXE"));
        assert!(!is_engine(r"C:\x\editr-engine-old.exe"));
        let exe = Path::new(r"C:\Program Files\EditR\editr-engine.exe");
        assert!(same_exe("c:/program files/editr/editr-engine.exe", exe));
        assert!(!same_exe(r"D:\EditR\editr-engine.exe", exe));
        let home = Path::new(r"C:\Users\me");
        assert!(
            config_file(home, "claude-desktop")
                .unwrap()
                .ends_with("AppData/Roaming/Claude/claude_desktop_config.json")
        );
    }

    #[test]
    fn json_apps_keep_their_other_servers() {
        let home = tempfile::tempdir().unwrap();
        let exe = Path::new("/Applications/EditR.app/Contents/MacOS/editr-engine");
        let file = config_file(home.path(), "antigravity").unwrap();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let before = r#"{"mcpServers": {"github": {"command": "npx", "args": ["gh"]},
            "old": {"command": "/Users/me/Downloads/EditR.app/Contents/MacOS/editr-engine", "args": ["mcp"]},
            "editr_computer": {"command": "/x/editr-engine", "args": ["computer"]}}, "other": 1}"#;
        std::fs::write(&file, before).unwrap();

        let s = status(home.path(), exe);
        assert_eq!(s["antigravity"]["connected"], true);
        assert_eq!(s["antigravity"]["current"], false);

        add(home.path(), "antigravity", exe, None).unwrap();
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let servers = after["mcpServers"].as_object().unwrap();
        assert_eq!(servers.len(), 3, "the old EditR entry is replaced");
        assert_eq!(servers["editr"]["command"], exe.display().to_string());
        assert_eq!(servers["github"]["command"], "npx");
        assert_eq!(servers["editr_computer"]["args"][0], "computer");
        assert_eq!(after["other"], 1);
        assert_eq!(status(home.path(), exe)["antigravity"]["current"], true);
        // The file as it was is kept, and a second change keeps the first copy.
        let backup = file.with_file_name("mcp_config.json.before-editr");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), before);
        remove(home.path(), "antigravity", None).unwrap();
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), before);
        let removed: Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert!(removed["mcpServers"].get("editr").is_none());
        assert_eq!(removed["mcpServers"].as_object().unwrap().len(), 2);
    }

    #[test]
    fn a_new_file_is_created_and_emptied_cleanly() {
        let home = tempfile::tempdir().unwrap();
        let exe = Path::new("/A/editr-engine");
        add(home.path(), "claude-desktop", exe, None).unwrap();
        let file = config_file(home.path(), "claude-desktop").unwrap();
        assert!(
            !file
                .with_file_name("claude_desktop_config.json.before-editr")
                .exists()
        );
        assert_eq!(
            find(home.path(), "claude-desktop")
                .unwrap()
                .unwrap()
                .command,
            "/A/editr-engine"
        );
        remove(home.path(), "claude-desktop", None).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{}\n");
    }

    #[test]
    fn broken_json_is_left_alone() {
        let home = tempfile::tempdir().unwrap();
        let file = config_file(home.path(), "antigravity").unwrap();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "{ not json").unwrap();
        assert!(
            add(
                home.path(),
                "antigravity",
                Path::new("/A/editr-engine"),
                None
            )
            .is_err()
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ not json");
        let s = status(home.path(), Path::new("/A/editr-engine"));
        assert!(
            s["antigravity"]["error"]
                .as_str()
                .unwrap()
                .contains("not valid JSON")
        );
    }

    #[test]
    fn codex_toml_changes_only_editrs_table() {
        let home = tempfile::tempdir().unwrap();
        let file = config_file(home.path(), "codex").unwrap();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let before = "model = \"gpt-5\" # mine\n\n[mcp_servers.editr]\ncommand = \"/old/editr-engine\"\nargs = [\"mcp\"]\n\n[mcp_servers.editr.env]\nA = \"1\"\n\n[mcp_servers.github]\ncommand = \"npx\"\n";
        std::fs::write(&file, before).unwrap();
        let exe = Path::new("/Apps/Edit \"R\"/editr-engine");
        let s = status(home.path(), exe);
        assert_eq!(
            (
                s["codex"]["connected"].as_bool(),
                s["codex"]["current"].as_bool()
            ),
            (Some(true), Some(false))
        );

        add(home.path(), "codex", exe, None).unwrap();
        let after = std::fs::read_to_string(&file).unwrap();
        assert_eq!(
            after,
            "model = \"gpt-5\" # mine\n\n[mcp_servers.github]\ncommand = \"npx\"\n\n[mcp_servers.editr]\ncommand = \"/Apps/Edit \\\"R\\\"/editr-engine\"\nargs = [\"mcp\"]\n"
        );
        assert_eq!(status(home.path(), exe)["codex"]["current"], true);
        remove(home.path(), "codex", None).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "model = \"gpt-5\" # mine\n\n[mcp_servers.github]\ncommand = \"npx\"\n"
        );
        assert_eq!(
            std::fs::read_to_string(file.with_file_name("config.toml.before-editr")).unwrap(),
            before
        );
    }

    #[test]
    fn codex_inline_editr_is_refused() {
        let text = "[mcp_servers]\neditr = { command = \"/x/editr-engine\", args = [\"mcp\"] }\n";
        assert!(set_toml(text, Some(Path::new("/y/editr-engine"))).is_err());
        let dotted = "mcp_servers.editr.command = \"/x/editr-engine\"\n";
        assert!(find_toml(dotted).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn claude_code_is_changed_through_its_own_command() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let file = config_file(home.path(), "claude").unwrap();
        std::fs::write(&file, r#"{"mcpServers": {"EditR": {"type": "stdio", "command": "/old/editr-engine", "args": ["mcp"]}}, "numStartups": 4}"#).unwrap();
        // A stand-in for `claude` that records its arguments and edits the file as Claude Code would.
        let cli = home.path().join("claude");
        let log = home.path().join("log");
        std::fs::write(
            &cli,
            format!(
                "#!/bin/sh\necho \"$@\" >> '{log}'\nif [ \"$2\" = add ]; then printf '%s' '{{\"mcpServers\": {{\"editr\": {{\"type\": \"stdio\", \"command\": \"'\"$7\"'\", \"args\": [\"mcp\"]}}}}}}' > '{file}'; fi\nif [ \"$2\" = remove ]; then printf '{{}}' > '{file}'; fi\n",
                log = log.display(),
                file = file.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
        let exe = Path::new("/New/editr-engine");
        add(home.path(), "claude", exe, Some(&cli)).unwrap();
        assert_eq!(
            std::fs::read_to_string(&log).unwrap(),
            "mcp remove --scope user EditR\nmcp add --scope user editr -- /New/editr-engine mcp\n"
        );
        assert!(file.with_file_name(".claude.json.before-editr").exists());
        assert_eq!(status(home.path(), exe)["claude"]["current"], true);
        // Already current: nothing runs.
        add(home.path(), "claude", exe, Some(&cli)).unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap().lines().count(), 2);
        assert!(
            add(home.path(), "claude", exe, None).is_ok(),
            "nothing to do needs no tool"
        );
        remove(home.path(), "claude", Some(&cli)).unwrap();
        assert!(find(home.path(), "claude").unwrap().is_none());
    }
}
