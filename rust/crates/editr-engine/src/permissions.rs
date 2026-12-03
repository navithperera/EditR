//! Permission requests from AI coding apps, answered in EditR.
//!
//! Claude Code and Codex run a `PermissionRequest` hook when they are about to ask the owner
//! to approve something; Antigravity runs a `PreToolUse` hook before every tool, so EditR only
//! steps in for terminal commands there. The hook is `editr-engine permission-hook --app <app>`.
//! It hands the request to the EditR app, waits for Allow or Deny, and prints the answer in
//! that app's format. With no answer, because EditR is closed or the owner did not decide in
//! time, the app shows its own prompt as usual.
//!
//! Turning a hook on adds one entry, marked by its command, to the app's own hooks file, and
//! keeps a copy of the file as it was before EditR first changed it.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const APPS: [&str; 3] = ["claude", "codex", "antigravity"];
/// Marks EditR's entries in other apps' hooks files.
const MARK: &str = "permission-hook --app";

/// A request as EditR shows it.
#[derive(Debug, PartialEq)]
pub struct Request {
    pub app: String,
    pub tool: String,
    /// What the AI wants to do, in a few words.
    pub title: String,
    /// The exact command, file or arguments.
    pub detail: String,
    pub cwd: String,
    pub session: String,
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => serde_json::to_string_pretty(other).unwrap_or_default(),
    }
}

/// The request in a hook's input, or None when EditR should not step in.
pub fn normalize(app: &str, input: &Value) -> Option<Request> {
    let cut = |s: String| s.chars().take(8000).collect::<String>();
    if app == "antigravity" {
        let call = &input["toolCall"];
        if call["name"].as_str() != Some("run_command") {
            return None;
        }
        let args = &call["args"];
        return Some(Request {
            app: app.into(),
            tool: "run_command".into(),
            title: "Run a terminal command".into(),
            detail: cut(text(&args["CommandLine"])),
            cwd: args["Cwd"]
                .as_str()
                .or_else(|| input["workspacePaths"][0].as_str())
                .unwrap_or("")
                .into(),
            session: text(&input["conversationId"]),
        });
    }
    let tool = input["tool_name"].as_str()?.to_owned();
    let args = &input["tool_input"];
    let (title, detail) = match tool.as_str() {
        "Bash" | "shell" | "exec_command" | "local_shell" => {
            ("Run a terminal command".to_owned(), text(&args["command"]))
        }
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => (
            format!(
                "{} a file",
                if tool == "Write" {
                    "Create or replace"
                } else {
                    "Edit"
                }
            ),
            args["file_path"]
                .as_str()
                .or(args["notebook_path"].as_str())
                .unwrap_or("")
                .to_owned(),
        ),
        "apply_patch" => ("Change files".to_owned(), text(&args["command"])),
        "WebFetch" => ("Open a web page".to_owned(), text(&args["url"])),
        "WebSearch" => ("Search the web".to_owned(), text(&args["query"])),
        t if t.starts_with("mcp__") => {
            let mut parts = t.splitn(3, "__").skip(1);
            let server = parts.next().unwrap_or("");
            let name = parts.next().unwrap_or("");
            (format!("Use {name} from {server}"), text(args))
        }
        _ => (format!("Use {tool}"), text(args)),
    };
    let description = args["description"].as_str().unwrap_or("");
    Some(Request {
        app: app.into(),
        title: if description.is_empty() {
            title
        } else {
            format!("{title}: {description}")
        },
        detail: cut(detail),
        cwd: text(&input["cwd"]),
        session: text(&input["session_id"]),
        tool,
    })
}

/// What a hook prints for a tool EditR does not handle, if anything.
pub fn passthrough(app: &str) -> Option<String> {
    // Antigravity requires a decision; "allow" hands the call to its own rules.
    (app == "antigravity").then(|| json!({"decision": "allow"}).to_string())
}

/// What a hook prints for the owner's answer. None prints nothing, so the app asks as usual.
pub fn output(app: &str, answer: Option<(bool, &str)>) -> Option<String> {
    if app == "antigravity" {
        return Some(
            match answer {
                Some((true, _)) => json!({"decision": "auto_approve"}),
                Some((false, note)) => json!({"decision": "deny", "reason": denial(note)}),
                // Its own prompt, honouring the owner's Always Allow rules.
                None => json!({"decision": "ask"}),
            }
            .to_string(),
        );
    }
    let decision = match answer? {
        (true, _) => json!({"behavior": "allow"}),
        (false, note) => json!({"behavior": "deny", "message": denial(note)}),
    };
    Some(
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": decision}})
            .to_string(),
    )
}
fn denial(note: &str) -> String {
    let note = note.trim();
    if note.is_empty() {
        "The owner declined this in EditR.".into()
    } else {
        format!("The owner declined this in EditR: {note}")
    }
}

/// The hooks file each app reads, under a home folder.
pub fn hooks_file(home: &Path, app: &str) -> Result<PathBuf> {
    Ok(match app {
        "claude" => home.join(".claude/settings.json"),
        "codex" => home.join(".codex/hooks.json"),
        "antigravity" => home.join(".gemini/config/hooks.json"),
        _ => anyhow::bail!("Unknown app: {app}"),
    })
}
/// The hook's command line. macOS: the helper's path in single quotes, for the shell the apps
/// run hooks in.
#[cfg(not(windows))]
fn command(exe: &Path, app: &str) -> Result<String> {
    Ok(format!(
        "'{}' {MARK} {app}",
        exe.display().to_string().replace('\'', "'\\''")
    ))
}
/// The hook's command line. Windows: the apps may run it through Git Bash, cmd or PowerShell.
/// A path with forward slashes works in all three when bare, and in Git Bash and cmd when
/// double-quoted, which a path with spaces needs. `$`, a backtick or `%` would be expanded by one
/// of those shells, so such a path is refused rather than quoted wrongly.
#[cfg(windows)]
fn command(exe: &Path, app: &str) -> Result<String> {
    let path = exe.display().to_string().replace('\\', "/");
    ensure!(
        !path.contains(['$', '`', '%', '"']),
        "EditR's folder name has a character AI apps' shells would change ($, `, % or \"). \
         Move EditR to another folder, then turn this on again."
    );
    Ok(
        if path.contains(|c: char| !(c.is_alphanumeric() || "/:._-".contains(c))) {
            format!("\"{path}\" {MARK} {app}")
        } else {
            format!("{path} {MARK} {app}")
        },
    )
}
fn entry(exe: &Path, app: &str) -> Result<Value> {
    // Longer than EditR's longest wait, so the hook answers before the app gives up on it.
    Ok(
        json!({"matcher": if app == "antigravity" { "run_command" } else { "*" },
        "hooks": [{"type": "command", "command": command(exe, app)?, "timeout": 330}]}),
    )
}
fn read(path: &Path) -> Result<Value> {
    match std::fs::read_to_string(path) {
        Ok(t) if t.trim().is_empty() => Ok(json!({})),
        Ok(t) => serde_json::from_str(&t).with_context(|| {
            format!(
                "{} is not valid JSON, so EditR left it alone",
                path.display()
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e.into()),
    }
}
/// The event list EditR's entry lives in: (group, event) inside the file.
fn events<'a>(root: &'a mut Value, app: &str) -> Result<&'a mut Vec<Value>> {
    ensure!(
        root.is_object(),
        "The hooks file does not hold a JSON object"
    );
    let (group, event) = match app {
        "antigravity" => ("editr-permissions", "PreToolUse"),
        _ => ("hooks", "PermissionRequest"),
    };
    let group = root
        .as_object_mut()
        .unwrap()
        .entry(group)
        .or_insert_with(|| json!({}));
    ensure!(group.is_object(), "Unexpected hooks layout");
    let list = group
        .as_object_mut()
        .unwrap()
        .entry(event)
        .or_insert_with(|| json!([]));
    ensure!(list.is_array(), "Unexpected hooks layout");
    Ok(list.as_array_mut().unwrap())
}
fn ours(v: &Value) -> bool {
    v["hooks"].as_array().is_some_and(|h| {
        h.iter()
            .any(|h| h["command"].as_str().is_some_and(|c| c.contains(MARK)))
    })
}
fn save(path: &Path, root: &Value) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Keep the file as it was before EditR first changed it.
    let backup = path.with_extension("json.before-editr");
    if path.exists() && !backup.exists() {
        std::fs::copy(path, &backup)?;
    }
    editr_core::storage::atomic(
        path,
        (serde_json::to_string_pretty(root)? + "\n").as_bytes(),
        0o600,
    )
}

/// Whether each app's hooks file sends its permission requests to EditR.
pub fn status(home: &Path) -> Value {
    let mut out = serde_json::Map::new();
    for app in APPS {
        let on = hooks_file(home, app)
            .ok()
            .and_then(|p| read(&p).ok())
            .is_some_and(|mut root| events(&mut root, app).is_ok_and(|list| list.iter().any(ours)));
        out.insert(app.into(), json!(on));
    }
    Value::Object(out)
}
/// Add EditR's hook to an app's hooks file, replacing an older EditR entry.
pub fn install(home: &Path, app: &str, exe: &Path) -> Result<PathBuf> {
    let path = hooks_file(home, app)?;
    let mut root = read(&path)?;
    let list = events(&mut root, app)?;
    list.retain(|v| !ours(v));
    list.push(entry(exe, app)?);
    save(&path, &root)?;
    Ok(path)
}
/// Remove EditR's hook from an app's hooks file, leaving everything else as it was.
pub fn remove(home: &Path, app: &str) -> Result<PathBuf> {
    let path = hooks_file(home, app)?;
    if !path.exists() {
        return Ok(path);
    }
    let mut root = read(&path)?;
    let list = events(&mut root, app)?;
    let before = list.len();
    list.retain(|v| !ours(v));
    if list.len() != before {
        // Drop the containers EditR created if nothing else is in them.
        let (group, event) = if app == "antigravity" {
            ("editr-permissions", "PreToolUse")
        } else {
            ("hooks", "PermissionRequest")
        };
        let obj = root.as_object_mut().unwrap();
        if obj[group][event].as_array().is_some_and(Vec::is_empty) {
            obj[group].as_object_mut().unwrap().remove(event);
        }
        if obj[group]
            .as_object()
            .is_some_and(serde_json::Map::is_empty)
        {
            obj.remove(group);
        }
        save(&path, &root)?;
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requests_from_each_app() {
        let claude = json!({"session_id": "s1", "cwd": "/tmp/p", "hook_event_name": "PermissionRequest",
            "tool_name": "Bash", "tool_input": {"command": "rm -rf build", "description": "Clean the build"}});
        let r = normalize("claude", &claude).unwrap();
        assert_eq!(r.title, "Run a terminal command: Clean the build");
        assert_eq!(
            (r.detail.as_str(), r.cwd.as_str()),
            ("rm -rf build", "/tmp/p")
        );
        let mcp = json!({"tool_name": "mcp__editr__upsert_memory", "tool_input": {"target_path": "x.md"}});
        assert_eq!(
            normalize("codex", &mcp).unwrap().title,
            "Use upsert_memory from editr"
        );
        let agy = json!({"conversationId": "c", "toolCall": {"name": "run_command",
            "args": {"CommandLine": "npm test", "Cwd": "/w"}}});
        let r = normalize("antigravity", &agy).unwrap();
        assert_eq!((r.detail.as_str(), r.cwd.as_str()), ("npm test", "/w"));
        let read = json!({"toolCall": {"name": "view_file", "args": {}}});
        assert_eq!(normalize("antigravity", &read), None);
        assert_eq!(
            passthrough("antigravity").unwrap(),
            r#"{"decision":"allow"}"#
        );
        assert_eq!(passthrough("claude"), None);
    }
    #[test]
    fn answers_in_each_apps_format() {
        assert_eq!(
            output("claude", Some((true, ""))).unwrap(),
            r#"{"hookSpecificOutput":{"decision":{"behavior":"allow"},"hookEventName":"PermissionRequest"}}"#
        );
        let deny: Value =
            serde_json::from_str(&output("codex", Some((false, "use a dry run"))).unwrap())
                .unwrap();
        assert_eq!(deny["hookSpecificOutput"]["decision"]["behavior"], "deny");
        assert!(
            deny["hookSpecificOutput"]["decision"]["message"]
                .as_str()
                .unwrap()
                .ends_with("use a dry run")
        );
        assert_eq!(
            output("claude", None),
            None,
            "no answer: the app asks as usual"
        );
        assert_eq!(
            output("antigravity", Some((true, ""))).unwrap(),
            r#"{"decision":"auto_approve"}"#
        );
        assert_eq!(
            output("antigravity", None).unwrap(),
            r#"{"decision":"ask"}"#
        );
    }
    #[test]
    fn hooks_are_added_and_removed_without_touching_the_rest() {
        let home = tempfile::TempDir::new().unwrap();
        let settings = home.path().join(".claude/settings.json");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, r#"{"model": "opus", "hooks": {"PermissionRequest": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "other"}]}]}}"#).unwrap();
        let exe = Path::new("/Applications/EditR.app/Contents/Helpers/editr-engine");
        for app in APPS {
            install(home.path(), app, exe).unwrap();
        }
        install(home.path(), "claude", exe).unwrap();
        assert_eq!(
            status(home.path()),
            json!({"claude": true, "codex": true, "antigravity": true})
        );
        let after: Value =
            serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
        assert_eq!(after["model"], "opus");
        let list = after["hooks"]["PermissionRequest"].as_array().unwrap();
        assert_eq!(
            list.len(),
            2,
            "one EditR entry, and the owner's own hook kept"
        );
        assert_eq!(
            list[1]["hooks"][0]["command"],
            command(exe, "claude").unwrap()
        );
        assert!(settings.with_extension("json.before-editr").exists());
        let agy: Value = serde_json::from_str(
            &std::fs::read_to_string(home.path().join(".gemini/config/hooks.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            agy["editr-permissions"]["PreToolUse"][0]["matcher"],
            "run_command"
        );
        for app in APPS {
            remove(home.path(), app).unwrap();
        }
        assert_eq!(
            status(home.path()),
            json!({"claude": false, "codex": false, "antigravity": false})
        );
        let restored: Value =
            serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
        assert_eq!(
            restored["hooks"]["PermissionRequest"][0]["hooks"][0]["command"],
            "other"
        );
        let agy: Value = serde_json::from_str(
            &std::fs::read_to_string(home.path().join(".gemini/config/hooks.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(agy, json!({}));
        std::fs::write(&settings, "{ not json").unwrap();
        assert!(
            install(home.path(), "claude", exe).is_err(),
            "a broken file is left alone"
        );
    }
    #[cfg(not(windows))]
    #[test]
    fn mac_hook_commands_are_single_quoted() {
        let exe = Path::new("/Applications/EditR.app/Contents/Helpers/editr-engine");
        assert_eq!(
            command(exe, "claude").unwrap(),
            "'/Applications/EditR.app/Contents/Helpers/editr-engine' permission-hook --app claude"
        );
    }
    #[cfg(windows)]
    #[test]
    fn windows_hook_commands_work_in_bash_cmd_and_powershell() {
        let bare = Path::new(r"C:\Users\ana\AppData\Local\Programs\EditR\editr-engine.exe");
        assert_eq!(
            command(bare, "codex").unwrap(),
            "C:/Users/ana/AppData/Local/Programs/EditR/editr-engine.exe permission-hook --app codex"
        );
        let spaced = Path::new(r"C:\Users\Ana Lee\AppData\Local\Programs\EditR\editr-engine.exe");
        assert_eq!(
            command(spaced, "claude").unwrap(),
            "\"C:/Users/Ana Lee/AppData/Local/Programs/EditR/editr-engine.exe\" permission-hook --app claude"
        );
        assert!(command(Path::new(r"C:\100%\editr-engine.exe"), "claude").is_err());
        assert!(command(Path::new(r"C:\$x\editr-engine.exe"), "claude").is_err());
    }
}
