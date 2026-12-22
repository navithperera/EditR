//! Declarative packages only. Never enumerate or execute files in the source folder.
use anyhow::{Context, Result, ensure};
use editr_core::storage::hash;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::Path,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Prompt {
    name: String,
    text: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Workflow {
    name: String,
    steps: Vec<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    id: String,
    name: String,
    version: u32,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    references: Vec<Prompt>,
    #[serde(default)]
    snippets: Vec<Prompt>,
    #[serde(default)]
    skills: Vec<Prompt>,
    #[serde(default)]
    jobs: Vec<Prompt>,
    #[serde(default)]
    workflows: Vec<Workflow>,
}
const LIMIT: usize = 65536;
fn slug(s: &str) -> bool {
    (1..=30).contains(&s.len())
        && s.as_bytes()[0].is_ascii_lowercase()
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
fn parse(bytes: &[u8]) -> Result<Manifest> {
    ensure!(bytes.len() <= LIMIT, "Plugin too large");
    let m: Manifest = serde_json::from_slice(bytes)?;
    ensure!(
        slug(&m.id)
            && m.version == 1
            && !m.name.trim().is_empty()
            && m.name.len() <= 80
            && !m.name.contains(char::is_control),
        "Invalid plugin name, ID or version"
    );
    let mut names = HashSet::new();
    for p in m
        .snippets
        .iter()
        .chain(&m.skills)
        .chain(&m.jobs)
        .chain(&m.references)
    {
        ensure!(
            slug(&p.name)
                && names.insert(&p.name)
                && !p.text.trim().is_empty()
                && p.text.len() <= 3800
                && !p.text.contains('\0'),
            "Invalid or duplicate plugin prompt"
        );
    }
    for w in &m.workflows {
        ensure!(
            slug(&w.name) && names.insert(&w.name) && (1..=80).contains(&w.steps.len()),
            "Invalid workflow"
        );
        for s in &w.steps {
            ensure!(
                s.len() <= 160
                    && !s.contains(char::is_control)
                    && (s == "Type {{text}}"
                        || ["Click ", "Open ", "Wait "].iter().any(|prefix| s
                            .strip_prefix(prefix)
                            .is_some_and(|v| !v.trim().is_empty()))),
                "Invalid workflow step"
            );
        }
    }
    ensure!(
        (1..=48).contains(&names.len()),
        "Include 1 to 48 unique entries"
    );
    Ok(m)
}
fn directory(dir: &Path) -> Result<()> {
    ensure!(
        dir.is_absolute() && dir.symlink_metadata()?.is_dir(),
        "Choose a plugin folder without links"
    );
    Ok(())
}
fn read(path: &Path) -> Result<Vec<u8>> {
    let meta = path.symlink_metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= LIMIT as u64,
        "Expected a small file without links"
    );
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut data)?;
    Ok(data)
}
fn package(dir: &Path) -> Result<(Manifest, String)> {
    directory(dir)?;
    let manifest = parse(&read(&dir.join("plugin.json"))?)?;
    let digest = hash(&serde_json::to_vec(&manifest)?);
    Ok((manifest, digest))
}
fn create(path: &Path, data: &[u8]) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(data)?;
    Ok(())
}
fn list(root: &Path) -> Result<Value> {
    if !root.try_exists()? {
        return Ok(json!([]));
    }
    directory(root)?;
    let mut entries = Vec::new();
    for entry in fs::read_dir(root)?.flatten() {
        let dir = entry.path();
        let Some(id) = dir
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("plugin-"))
            .filter(|s| slug(s))
        else {
            continue;
        };
        let Ok((manifest, digest)) = package(&dir) else {
            continue;
        };
        if manifest.id != id {
            continue;
        }
        let enabled = read(&dir.join("enabled")).is_ok_and(|data| data == digest.as_bytes());
        entries.push(json!({"manifest":manifest,"digest":digest,"enabled":enabled}));
    }
    entries.sort_by(|a, b| {
        a["manifest"]["id"]
            .as_str()
            .cmp(&b["manifest"]["id"].as_str())
    });
    Ok(Value::Array(entries))
}
pub fn run(root: &Path, cmd: &str, args: &Value) -> Result<Value> {
    ensure!(
        args.get("_client").is_none(),
        "Manage plugins on the computer"
    );
    if cmd == "plugins list" {
        return list(root);
    }
    if matches!(cmd, "plugins review" | "plugins install") {
        let (manifest, digest) =
            package(Path::new(args["path"].as_str().context("Choose a folder")?))?;
        if cmd == "plugins review" {
            return Ok(json!({"manifest":manifest,"digest":digest,"enabled":false}));
        }
        ensure!(
            args["digest"] == digest,
            "Review this plugin again. It changed."
        );
        fs::create_dir_all(root)?;
        directory(root)?;
        let dir = root.join(format!("plugin-{}", manifest.id));
        // Left by an install that was interrupted. Only an empty folder goes.
        if !dir.join("plugin.json").try_exists()? {
            let _ = fs::remove_dir(&dir);
        }
        fs::create_dir(&dir).context("Remove the existing plugin first")?;
        if let Err(error) = create(&dir.join("plugin.json"), &serde_json::to_vec(&manifest)?) {
            // A folder without its manifest can't be listed or removed later.
            let _ = fs::remove_file(dir.join("plugin.json"));
            let _ = fs::remove_dir(&dir);
            return Err(error);
        }
        return list(root);
    }
    let id = args["id"]
        .as_str()
        .filter(|s| slug(s))
        .context("Invalid plugin ID")?;
    directory(root)?;
    let dir = root.join(format!("plugin-{id}"));
    let (manifest, digest) = package(&dir)?;
    ensure!(
        id == manifest.id && args["digest"] == digest,
        "Review this plugin again"
    );
    let marker = dir.join("enabled");
    match cmd {
        "plugins enable" => {
            if marker.symlink_metadata().is_ok() {
                fs::remove_file(&marker)?;
            }
            create(&marker, digest.as_bytes())?
        }
        "plugins disable" | "plugins remove" => {
            if marker.symlink_metadata().is_ok() {
                fs::remove_file(marker)?
            }
            if cmd == "plugins remove" {
                fs::remove_file(dir.join("plugin.json"))?;
                // Do not recursively delete unrelated files.
                let _ = fs::remove_dir(dir);
            }
        }
        _ => anyhow::bail!("Unknown plugin command"),
    }
    list(root)
}
#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = include_str!("../../../../scripts/example-plugin/plugin.json");
    #[test]
    fn strict_manifest() {
        for invalid in [
            "{}",
            &SAMPLE.replace("agenda", "../agenda"),
            &SAMPLE.replace("meeting", "../escape"),
            &SAMPLE.replace("agenda", "minutes"),
            &SAMPLE.replace("Type {{text}}", "Type password"),
            &SAMPLE.replace("\"version\"", "\"run\":\"test\",\"version\""),
            &SAMPLE.replace("\"text\"", "\"file\""),
        ] {
            assert!(parse(invalid.as_bytes()).is_err());
        }
    }
    #[test]
    fn review_install_and_revoke() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Plugins");
        let source = tmp.path().join("plugin.json");
        fs::write(&source, SAMPLE).unwrap();
        let mut a = json!({"path":tmp.path(),"id":"meeting"});
        let invoke = |cmd: &str, opts: &Value| run(&root, &format!("plugins {cmd}"), opts);
        let r = invoke("review", &a).unwrap();
        a["digest"] = r["digest"].clone();
        fs::write(&source, SAMPLE.replace("agenda", "plans")).unwrap();
        assert!(invoke("install", &a).is_err());
        fs::write(&source, SAMPLE).unwrap();
        fs::create_dir_all(root.join("plugin-meeting")).unwrap();
        assert_eq!(invoke("install", &a).unwrap()[0]["enabled"], false);
        assert!(invoke("install", &a).is_err());
        assert_eq!(invoke("enable", &a).unwrap()[0]["enabled"], true);
        assert_eq!(invoke("disable", &a).unwrap()[0]["enabled"], false);
        invoke("enable", &a).unwrap();
        fs::write(
            root.join("plugin-meeting/plugin.json"),
            SAMPLE.replace("agenda", "plans"),
        )
        .unwrap();
        assert_eq!(invoke("list", &a).unwrap()[0]["enabled"], false);
        fs::write(root.join("plugin-meeting/plugin.json"), SAMPLE).unwrap();
        assert_eq!(invoke("remove", &a).unwrap(), json!([]));
        assert!(invoke("list", &json!({"_client":"device:x"})).is_err());
        #[cfg(unix)]
        {
            let link = tmp.path().join("link");
            std::os::unix::fs::symlink(tmp.path(), &link).unwrap();
            assert!(package(&link).is_err());
            std::os::unix::fs::symlink(&source, root.join("plugin.json")).unwrap();
            assert!(package(&root).is_err());
        }
    }
}
