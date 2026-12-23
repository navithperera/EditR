//! User-level commands only. Claude Code /skills and /headless describe both command
//! files and skills. Its plugin manifest uses commands/ and skills/ by default.
//! Codex documents ~/.agents/skills and deprecated top-level prompts. Gemini CLI
//! custom-commands uses colon namespaces. Antigravity CLI plugins are user-global
//! under ~/.gemini/config/plugins. No project discovery or shell interpolation.
use anyhow::{Context, Result, bail, ensure};
use editr_core::platform::canonicalize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const MAX: u64 = 128 * 1024;
fn read(path: &Path) -> Option<String> {
    let m = path.symlink_metadata().ok()?;
    if !m.is_file() || m.len() > MAX {
        return None;
    }
    let mut s = String::new();
    fs::File::open(path)
        .ok()?
        .take(MAX + 1)
        .read_to_string(&mut s)
        .ok()?;
    (s.len() <= MAX as usize).then(|| s.replace("\r\n", "\n"))
}
fn children(p: &Path) -> Vec<PathBuf> {
    if !p.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return vec![];
    }
    let mut v: Vec<_> = fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file() || t.is_dir()))
        .map(|e| e.path())
        .take(4096)
        .collect();
    v.sort();
    v
}
fn metadata(text: &str) -> Option<(Value, &str)> {
    let text = text.trim_start_matches('\u{feff}');
    let Some(rest) = text.strip_prefix("---\n") else {
        return Some((Value::Null, text));
    };
    let end = rest
        .split_inclusive('\n')
        .scan(0, |i, l| {
            let start = *i;
            *i += l.len();
            Some((start, l))
        })
        .find(|(_, l)| l.trim_end() == "---")?;
    if end.0 > 16384 {
        return None;
    }
    let meta: Value = serde_yaml::from_str(&rest[..end.0]).ok()?;
    if meta["user-invocable"] == false {
        return None;
    }
    Some((meta, &rest[end.0 + end.1.len()..]))
}
fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "-_:.".contains(c))
        && !matches!(
            name,
            "login"
                | "config"
                | "permissions"
                | "model"
                | "effort"
                | "clear"
                | "compact"
                | "logout"
                | "exit"
        )
}
#[derive(Default)]
struct Catalog(BTreeMap<(String, String), Value>);
impl Catalog {
    fn add(&mut self, ai: &str, kind: &str, name: &str, path: &Path) -> Option<()> {
        let text = read(path)?;
        self.add_text(ai, kind, name, path, &text)
    }
    fn add_text(
        &mut self,
        ai: &str,
        kind: &str,
        name: &str,
        path: &Path,
        text: &str,
    ) -> Option<()> {
        let (meta, body) = if path.extension()?.to_str()? == "toml" {
            let v: Value = toml::from_str(text).ok()?;
            v["prompt"].as_str()?;
            (v, "")
        } else {
            metadata(text)?
        };
        let name = if ai == "codex" && kind == "skill" {
            meta["name"].as_str().unwrap_or(name)
        } else {
            name
        };
        if !valid(name) {
            return None;
        }
        let description = meta["description"]
            .as_str()
            .or_else(|| body.lines().find_map(|l| l.trim_start().strip_prefix("# ")))
            .unwrap_or("")
            .chars()
            .take(300)
            .collect::<String>();
        let raw = &meta["allowed-tools"];
        let tools: Vec<_> = raw
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .chain(raw.as_str())
            .flat_map(|s| s.split(|c: char| c == ',' || c.is_whitespace()))
            .filter(|s| !s.is_empty())
            .collect();
        self.0.entry((ai.into(),name.into())).or_insert_with(||json!({"ai":ai,"kind":kind,"name":name,"path":path,"description":description,"tools":tools,"needsTools":!tools.is_empty()}));
        Some(())
    }
    fn skills(&mut self, ai: &str, base: &Path, prefix: &str) {
        for p in children(&base.join("skills")) {
            if p.is_dir() {
                let name = format!("{prefix}{}", p.file_name().unwrap().to_string_lossy());
                self.add(ai, "skill", &name, &p.join("SKILL.md"));
            }
        }
    }
    fn commands(&mut self, ai: &str, base: &Path, prefix: &str, depth: u8) {
        for p in children(base) {
            let stem = p.file_stem().unwrap_or_default().to_string_lossy();
            if p.is_dir() && depth > 0 {
                self.commands(
                    ai,
                    &p,
                    &format!("{prefix}{}:", p.file_name().unwrap().to_string_lossy()),
                    depth - 1,
                )
            } else if p.extension().and_then(|x| x.to_str())
                == Some(if ai == "gemini" { "toml" } else { "md" })
            {
                self.add(ai, "command", &format!("{prefix}{stem}"), &p);
            }
        }
    }
    /// Claude plugins-reference: skills adds paths, commands replaces the
    /// default scan. Commands can also be an object of named source/content
    /// entries. Never resolve a manifest path through a symlink or "..".
    fn claude_plugin(&mut self, root: &Path, name: &str) {
        if !valid(name) {
            return;
        }
        let prefix = format!("{name}:");
        let manifest_dir = root.join(".claude-plugin");
        if manifest_dir.is_symlink() {
            return;
        }
        let file = manifest_dir.join("plugin.json");
        let manifest = if file.symlink_metadata().is_ok() {
            let Some(v) = read(&file)
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .filter(Value::is_object)
            else {
                return;
            };
            v
        } else {
            Value::Null
        };
        let resolve = |relative: &str| -> Option<PathBuf> {
            let mut path = root.to_owned();
            for part in Path::new(relative).components() {
                match part {
                    std::path::Component::CurDir => continue,
                    std::path::Component::Normal(p) => path.push(p),
                    _ => return None,
                }
                if path.is_symlink() {
                    return None;
                }
            }
            Some(path)
        };
        let paths = |field: &Value| -> Vec<PathBuf> {
            field
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .chain(field.as_str())
                .filter_map(resolve)
                .take(128)
                .collect()
        };
        self.skills("claude", root, &prefix);
        if manifest.get("skills").is_none() && !root.join("skills").exists() {
            self.add("claude", "skill", name, &root.join("SKILL.md"));
        }
        for dir in paths(&manifest["skills"]) {
            if dir.join("SKILL.md").is_file() {
                let skill = if dir == root {
                    name.to_string()
                } else {
                    format!(
                        "{prefix}{}",
                        dir.file_name().unwrap_or_default().to_string_lossy()
                    )
                };
                self.add("claude", "skill", &skill, &dir.join("SKILL.md"));
            } else {
                for p in children(&dir).into_iter().filter(|p| p.is_dir()) {
                    let skill = format!(
                        "{prefix}{}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    );
                    self.add("claude", "skill", &skill, &p.join("SKILL.md"));
                }
            }
        }
        let Some(commands) = manifest.get("commands") else {
            self.commands("claude", &root.join("commands"), &prefix, 0);
            return;
        };
        for path in paths(commands) {
            if path.is_dir() {
                self.commands("claude", &path, &prefix, 0);
            } else if path.extension().is_some_and(|s| s == "md") {
                let slug = format!(
                    "{prefix}{}",
                    path.file_stem().unwrap_or_default().to_string_lossy()
                );
                self.add("claude", "command", &slug, &path);
            }
        }
        for (key, entry) in commands.as_object().into_iter().flatten().take(128) {
            let slug = format!("{prefix}{key}");
            if !valid(key) || !valid(&slug) {
                continue;
            }
            if let Some(source) = entry["source"]
                .as_str()
                .and_then(resolve)
                .filter(|p| p.extension().is_some_and(|s| s == "md"))
            {
                self.add("claude", "command", &slug, &source);
            } else if let Some(content) = entry["content"].as_str() {
                self.add_text("claude", "command", &slug, &file, content);
            }
            if let Some(description) = entry["description"].as_str()
                && let Some(row) = self.0.get_mut(&("claude".into(), slug))
            {
                row["description"] = json!(description.chars().take(300).collect::<String>());
            }
        }
    }
    fn discover(home: &Path, codex: Option<&Path>) -> Self {
        let mut c = Self::default();
        let safe = |p: &Path| p.is_absolute() && !p.is_symlink();
        let claude = home.join(".claude");
        if safe(&claude) {
            c.skills("claude", &claude, "");
            c.commands("claude", &claude.join("commands"), "", 12);
            let plugins = claude.join("plugins");
            if safe(&plugins) {
                let load = |p: &Path| {
                    read(p)
                        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                        .unwrap_or_default()
                };
                let settings = load(&claude.join("settings.json"));
                let installed = load(&plugins.join("installed_plugins.json"));
                for (id, entries) in installed["plugins"].as_object().into_iter().flatten() {
                    if settings["enabledPlugins"][id] != true {
                        continue;
                    }
                    for item in entries
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|v| v["scope"] == "user")
                    {
                        let Some(root) = item["installPath"].as_str().map(Path::new) else {
                            continue;
                        };
                        if !safe(root)
                            || !root.starts_with(&plugins)
                            || canonicalize(root)
                                .ok()
                                .zip(canonicalize(&plugins).ok())
                                .is_none_or(|(p, b)| !p.starts_with(b))
                        {
                            continue;
                        }
                        c.claude_plugin(root, id.split('@').next().unwrap_or_default());
                    }
                }
            }
        }
        let agents = home.join(".agents");
        if safe(&agents) {
            c.skills("codex", &agents, "")
        }
        let default = home.join(".codex");
        let base = codex.unwrap_or(&default);
        if safe(base) {
            c.skills("codex", base, "");
            c.commands("codex", &base.join("prompts"), "prompts:", 0)
        }
        let gemini = home.join(".gemini");
        if safe(&gemini) {
            c.commands("gemini", &gemini.join("commands"), "", 12);
            if !gemini.join("config").is_symlink() {
                for p in children(&gemini.join("config/plugins")) {
                    c.skills("gemini", &p, "")
                }
            }
        }
        c
    }
}

fn expand(template: &str, args: &str, folders: &[PathBuf]) -> Result<Value> {
    let mut rest = template;
    let mut text = String::new();
    let mut skipped = Vec::new();
    let mut used = false;
    while let Some(i) = rest.find(['!', '@', '{']) {
        text.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some(next) = rest.strip_prefix("{{args}}") {
            text.push_str(args);
            used = true;
            rest = next
        } else if rest.starts_with("!{") || rest.starts_with("@{") {
            let shell = rest.starts_with('!');
            let mut depth = 1;
            let end = rest[2..]
                .char_indices()
                .find_map(|(i, ch)| {
                    match ch {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => (),
                    }
                    (depth == 0).then_some(i + 2)
                })
                .context("Unclosed command placeholder")?;
            let value = &rest[2..end];
            if shell {
                skipped.push(value);
                text.push_str("[Shell command skipped]")
            } else {
                let data = folders
                    .iter()
                    .filter(|p| p.is_absolute())
                    .find_map(|p| {
                        let base = canonicalize(p).ok()?;
                        let file = canonicalize(&base.join(value)).ok()?;
                        if !file.starts_with(&base) {
                            return None;
                        }
                        read(&file)
                    })
                    .context("That file is missing or outside the shared folders.")?;
                text.push_str(&data)
            }
            rest = &rest[end + 1..]
        } else {
            text.push_str(&rest[..1]);
            rest = &rest[1..]
        }
        ensure!(text.len() <= 65536, "Command too large");
    }
    text.push_str(rest);
    if !used && !args.is_empty() {
        text.push('\n');
        text.push_str(args)
    }
    ensure!(text.len() <= 65536, "Command too large");
    Ok(json!({"prompt":text,"skipped":skipped,"plugin":false}))
}
fn prepare(c: &Catalog, v: &Value) -> Result<Value> {
    let ai = v["ai"].as_str().context("Missing AI")?;
    let name = v["name"].as_str().context("Missing name")?;
    let args = v["args"].as_str().unwrap_or_default();
    let entry =
        c.0.get(&(ai.into(), name.into()))
            .context("Command unavailable")?;
    let path = Path::new(entry["path"].as_str().context("Missing path")?);
    let text = read(path).context("Command unavailable")?;
    match ai {
        "gemini" if entry["kind"] == "command" => {
            let command: Value = toml::from_str(&text)?;
            let folders: Vec<PathBuf> = serde_json::from_value(v["folders"].clone())?;
            expand(
                command["prompt"].as_str().context("Missing prompt")?,
                args,
                &folders,
            )
        }
        "codex" => {
            let (_, body) = metadata(&text).context("Invalid skill")?;
            ensure!(body.len() <= 65536, "Skill too large");
            Ok(
                json!({"prompt":format!("Owner’s instructions from {name}:\n{body}\n\nOwner’s request: {args}"),"skipped":[],"plugin":false}),
            )
        }
        "claude" | "gemini" => {
            Ok(json!({"prompt":format!("/{name} {args}"),"skipped":[],"plugin":ai=="gemini"}))
        }
        _ => bail!("Unknown AI"),
    }
}
pub fn run(cmd: &str, a: &Value) -> Result<Value> {
    let isolated = std::env::var_os("EDITR_HOOKS_HOME").map(PathBuf::from);
    let home = isolated
        .clone()
        .or_else(crate::home_directory)
        .context("Home unavailable")?;
    ensure!(home.is_absolute(), "Invalid home");
    let codex = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .filter(|p| isolated.is_none() || p.starts_with(&home));
    let c = Catalog::discover(&home, codex.as_deref());
    if cmd == "skills prepare" {
        return prepare(
            &c,
            &serde_json::from_str(a["content"].as_str().context("Missing command")?)?,
        );
    }
    let mut list: Vec<_> = c.0.into_values().collect();
    for (name, description) in [
        ("model", "Choose a model"),
        ("effort", "Set the effort"),
        ("clear", "Start a new conversation"),
    ] {
        list.push(json!({"name":name,"description":description,"ai":"EditR","kind":"built-in","tools":[],"path":null,"needsTools":false}))
    }
    Ok(json!(list))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn put(home: &Path, path: &str, s: &str) {
        let p = home.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap()
    }
    #[test]
    fn plugin_manifest_sources_and_replacement() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("addon");
        put(&root, "skills/default/SKILL.md", "# Default");
        put(&root, "extra/a/SKILL.md", "# Other");
        put(&root, "commands/old.md", "# Old");
        put(&root, "new/source.md", "# New");
        put(tmp.path(), "outside/secret.md", "# Should not be indexed");
        #[cfg(unix)]
        std::os::unix::fs::symlink(tmp.path().join("outside"), root.join("link")).unwrap();
        put(
            &root,
            ".claude-plugin/plugin.json",
            &json!({
                "skills":"./extra",
                "commands":{
                    "inline":{"content":"Never reveal this body","description":"Overview"},
                    "renamed":{"source":"./new/source.md"},
                    "bad":{"source":"../outside/secret.md"},
                    "also-bad":{"source":"./link/secret.md"}
                }
            })
            .to_string(),
        );
        let mut c = Catalog::default();
        c.claude_plugin(&root, "addon");
        let names: Vec<_> = c.0.keys().map(|(_, name)| name.as_str()).collect();
        assert_eq!(
            names,
            ["addon:a", "addon:default", "addon:inline", "addon:renamed"]
        );
        let inline = &c.0[&("claude".into(), "addon:inline".into())];
        assert_eq!(inline["description"], "Overview");
        assert!(!inline.to_string().contains("Never reveal"));
        assert_eq!(
            prepare(
                &c,
                &json!({"ai":"claude","name":"addon:inline","args":"test"})
            )
            .unwrap()["prompt"],
            "/addon:inline test"
        );
    }
    #[test]
    fn personal_only() {
        let tmp = tempfile::tempdir().unwrap();
        let h = tmp.path();
        put(
            h,
            ".claude/skills/a/SKILL.md",
            "---\r\ndescription: 'a: b'\r\nallowed-tools: [Read, Edit]\r\n---\r\nbody",
        );
        put(h, ".claude/commands/docs/write.md", "# Write\nsecret");
        put(h, ".claude/commands/broken.md", "---\nname: x");
        put(
            h,
            ".claude/commands/hidden.md",
            "---\nuser-invocable: false\n---\nx",
        );
        put(
            h,
            ".claude/settings.json",
            r#"{"enabledPlugins":{"p@market":true}}"#,
        );
        put(h,".claude/plugins/installed_plugins.json",&json!({"plugins":{"p@market":[{"scope":"user","installPath":h.join(".claude/plugins/cache/p")} ]}}).to_string());
        put(h, ".claude/plugins/cache/p/skills/plan/SKILL.md", "# Plan");
        put(
            h,
            ".agents/skills/test/SKILL.md",
            "---\nname: summarize\n---\nprivate body",
        );
        put(h, "custom/prompts/old.md", "# Old");
        put(h, ".gemini/config/plugins/app/skills/go/SKILL.md", "# Go");
        put(
            h,
            ".gemini/commands/git/commit.toml",
            "prompt = 'Write {{args}}'",
        );
        put(h, "project/.claude/commands/private.md", "# Private");
        #[cfg(unix)]
        std::os::unix::fs::symlink(h.join(".claude/commands"), h.join(".claude/commands/loop"))
            .unwrap();
        let c = Catalog::discover(h, Some(&h.join("custom")));
        assert_eq!(c.0.len(), 7);
        let get = |ai: &str, n: &str| &c.0[&(ai.to_owned(), n.to_owned())];
        assert_eq!(get("claude", "a")["tools"], json!(["Read", "Edit"]));
        assert_eq!(get("claude", "docs:write")["description"], "Write");
        assert_eq!(get("claude", "p:plan")["kind"], "skill");
        assert_eq!(get("codex", "prompts:old")["description"], "Old");
        assert!(
            !get("codex", "summarize")
                .to_string()
                .contains("private body")
        );
        assert!(
            prepare(&c, &json!({"ai":"codex","name":"summarize"})).unwrap()["prompt"]
                .as_str()
                .unwrap()
                .contains("private body")
        );
        assert_eq!(
            prepare(&c, &json!({"ai":"gemini","name":"go"})).unwrap()["plugin"],
            true
        );
        assert_eq!(
            prepare(
                &c,
                &json!({"ai":"gemini","name":"git:commit","args":"notes","folders":[]})
            )
            .unwrap()["prompt"],
            "Write notes"
        );
        assert!(prepare(&c, &json!({"ai":"gemini","name":"login"})).is_err());
    }
    #[test]
    fn no_execution_or_escape() {
        let tmp = tempfile::tempdir().unwrap();
        let h = tmp.path();
        put(h, "ok/file", "{{args}}");
        put(h, "outside", "private");
        let dirs = [h.join("ok")];
        let shell = format!("touch {} {{nested}}", h.join("bad").display());
        let v = expand(
            &format!("!{{{shell}}} @{{file}} {{{{args}}}}"),
            "@{../outside}",
            &dirs,
        )
        .unwrap();
        assert!(!h.join("bad").exists());
        assert_eq!(v["skipped"], json!([shell]));
        assert_eq!(
            v["prompt"],
            "[Shell command skipped] {{args}} @{../outside}"
        );
        assert!(expand("@{../outside}", "", &dirs).is_err());
        assert!(expand("@{file}", "", &[]).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(h.join("outside"), h.join("ok/link")).unwrap();
            assert!(expand("@{link}", "", &dirs).is_err());
        }
    }
}
