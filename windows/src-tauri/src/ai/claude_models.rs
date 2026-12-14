//! Claude's models and their versions, the Windows side of the Mac's `ClaudeVersions` and
//! `ClaudeCatalog`. EditR asks Claude Code for "opus" or "haiku", which it takes to its newest
//! model of that name; its replies say which model that was, such as claude-opus-5-5, and the
//! version is kept from there, so names read "Opus 5.5" and follow Claude Code to newer models.
//! Claude Code's own model list, with each model's note and effort levels, is read from its cache
//! when it's there. Versions are kept in `claude-versions.json` in EditR's support folder.
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

pub const FAMILIES: [&str; 4] = ["fable", "opus", "sonnet", "haiku"];
/// The versions current when this was written, until Claude Code has answered once.
const FALLBACK: [(&str, &str); 4] = [
    ("fable", "5.2"),
    ("opus", "5.5"),
    ("sonnet", "5.5"),
    ("haiku", "5.5"),
];
/// Older models Claude Code answered with when this was written; the ones it replaces later are
/// added as it reports newer ones.
const KNOWN_OLDER: [&str; 6] = [
    "claude-opus-5",
    "claude-sonnet-5",
    "claude-fable-5-1",
    "claude-fable-5",
    "claude-opus-4-5",
    "claude-haiku-4-5",
];
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// The family and version in a model id: ("opus", "5.5") for claude-opus-5-5 or
/// claude-opus-5-5-20261001, ("opus", "5") for claude-opus-5. Older ids such as
/// claude-3-5-sonnet name the version first and aren't read.
pub fn parse(id: &str) -> Option<(String, String)> {
    let lower = id.to_lowercase();
    let base = lower.split('[').next().unwrap_or_default();
    let parts: Vec<&str> = base.split('-').collect();
    let number = |p: &str| p.len() <= 2 && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if parts.len() < 3 || parts[0] != "claude" || !FAMILIES.contains(&parts[1]) || !number(parts[2])
    {
        return None;
    }
    let mut version = parts[2].to_owned();
    if parts.len() > 3 && number(parts[3]) {
        version = format!("{version}.{}", parts[3]);
    }
    Some((parts[1].to_owned(), version))
}

/// Whether `version` is newer than `old` (any version is newer than none).
pub fn newer(version: &str, old: Option<&str>) -> bool {
    let Some(old) = old else { return true };
    let numbers = |v: &str| {
        v.split('.')
            .filter_map(|n| n.parse::<u32>().ok())
            .collect::<Vec<_>>()
    };
    let (a, b) = (numbers(version), numbers(old));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return x > y;
        }
    }
    false
}

fn capital(family: &str) -> String {
    let mut chars = family.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

/// The id for a family and version: claude-opus-4-5 for ("opus", "4.5").
fn id(family: &str, version: &str) -> String {
    format!("claude-{family}-{}", version.replace('.', "-"))
}

/// The versions Claude Code has reported, and the models they replaced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Versions {
    current: HashMap<String, String>,
    older: Vec<String>,
}

impl Versions {
    fn file(dir: &Path) -> PathBuf {
        dir.join("claude-versions.json")
    }
    pub fn load(dir: &Path) -> Versions {
        let Some(v) = std::fs::read(Self::file(dir))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            return Versions::default();
        };
        let current = v["current"]
            .as_object()
            .map(|m| {
                m.iter()
                    .filter(|(k, v)| {
                        FAMILIES.contains(&k.as_str()) && v.as_str().is_some_and(|s| s.len() <= 8)
                    })
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_owned()))
                    .collect()
            })
            .unwrap_or_default();
        let older = v["older"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .filter(|s| parse(s).is_some())
                    .map(String::from)
                    .take(64)
                    .collect()
            })
            .unwrap_or_default();
        Versions { current, older }
    }
    fn save(&self, dir: &Path) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(
            Self::file(dir),
            json!({"current": self.current, "older": self.older}).to_string(),
        );
    }

    /// The newest version of a family Claude Code has reported, or the fallback.
    pub fn current(&self, family: &str) -> String {
        self.current
            .get(family)
            .cloned()
            .or_else(|| {
                FALLBACK
                    .iter()
                    .find(|(f, _)| *f == family)
                    .map(|(_, v)| v.to_string())
            })
            .unwrap_or_default()
    }

    /// Keeps the newest version seen for each family; the version it replaces moves to More
    /// Models. Returns whether anything changed.
    pub fn learn(&mut self, ids: &[String]) -> bool {
        let mut changed = false;
        for (family, version) in ids.iter().filter_map(|i| parse(i)) {
            let saved = self.current.get(&family).cloned();
            if !newer(&version, saved.as_deref()) {
                continue;
            }
            // The first report is believed, even if it's older than the fallback.
            let replaced = saved.unwrap_or_else(|| self.current(&family));
            if newer(&version, Some(&replaced)) && !self.older.contains(&id(&family, &replaced)) {
                self.older.push(id(&family, &replaced));
            }
            self.current.insert(family, version);
            changed = true;
        }
        changed
    }

    /// Model ids older than the newest of each family, newest first within each family.
    pub fn older(&self) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let ids: Vec<String> = self
            .older
            .iter()
            .map(String::as_str)
            .chain(KNOWN_OLDER)
            .filter(|i| seen.insert(i.to_string()))
            .filter(|i| parse(i).is_some_and(|(f, v)| newer(&self.current(&f), Some(&v))))
            .map(String::from)
            .collect();
        FAMILIES
            .iter()
            .flat_map(|family| {
                let mut of: Vec<&String> = ids
                    .iter()
                    .filter(|i| parse(i).is_some_and(|(f, _)| f == *family))
                    .collect();
                of.sort_by(|a, b| {
                    let (va, vb) = (parse(a).unwrap().1, parse(b).unwrap().1);
                    if newer(&va, Some(&vb)) {
                        std::cmp::Ordering::Less
                    } else {
                        std::cmp::Ordering::Greater
                    }
                });
                of.into_iter().cloned().collect::<Vec<_>>()
            })
            .collect()
    }

    /// "Opus 5.5" for "opus"; "Opus 4.5" for claude-opus-4-5; anything else as given.
    pub fn title(&self, model: &str) -> String {
        if FAMILIES.contains(&model) {
            let version = self.current(model);
            return format!("{} {version}", capital(model)).trim().to_owned();
        }
        match parse(model) {
            Some((family, version)) => format!("{} {version}", capital(&family)),
            None => model.to_owned(),
        }
    }
}

/// Claude Code's own model list, as its model picker shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct CatalogModel {
    /// What EditR passes to --model: the family for a main model, the full id for an older one.
    pub slug: String,
    pub name: String,
    pub note: Option<String>,
    pub efforts: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Catalog {
    pub main: Vec<CatalogModel>,
    pub overflow: Vec<CatalogModel>,
}

impl Catalog {
    /// Claude Code keeps its list in ~/.claude/cache/model-catalog and refreshes it itself;
    /// EditR only reads its newest `-cc.json` (the desktop app's end in `-ccd.json`).
    pub fn load(folder: &Path) -> Option<Catalog> {
        let newest = std::fs::read_dir(folder)
            .ok()?
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with("-cc.json"))
            .filter_map(|e| {
                let meta = e.metadata().ok()?;
                (meta.is_file() && meta.len() < 4 << 20)
                    .then(|| (meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), e.path()))
            })
            .max_by_key(|(t, _)| *t)?
            .1;
        Self::parse(&std::fs::read(newest).ok()?)
    }

    pub fn parse(data: &[u8]) -> Option<Catalog> {
        let root: Value = serde_json::from_slice(data).ok()?;
        let models = root["catalog"]["config"]["models"].as_array()?;
        let (mut main, mut overflow) = (vec![], vec![]);
        for m in models {
            let (Some(id), Some(name)) = (m["id"].as_str(), m["name"].as_str()) else {
                continue;
            };
            let runtime = &m["runtime"];
            let efforts = runtime["effort_levels"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            let note = m["badge"]["message"].as_str().map(String::from);
            if m["section"].as_str() == Some("main") {
                // Chosen by family, so it follows Claude Code's newest of that family.
                let family = runtime["family"]
                    .as_str()
                    .map(String::from)
                    .or_else(|| parse(id).map(|p| p.0));
                let slug = family
                    .filter(|f| FAMILIES.contains(&f.as_str()))
                    .unwrap_or_else(|| id.to_owned());
                main.push(CatalogModel {
                    slug,
                    name: name.into(),
                    note,
                    efforts,
                });
            } else {
                overflow.push(CatalogModel {
                    slug: id.into(),
                    name: name.into(),
                    note,
                    efforts,
                });
            }
        }
        (!main.is_empty()).then_some(Catalog { main, overflow })
    }
}

/// What a Claude Code reply says, in `json` or `stream-json` output: its text, whether it
/// failed, and the model ids it used. In a stream the result is the last `result` event, and
/// the model is named by the `system` event that starts it.
pub fn reply(output: &str) -> Option<(String, bool, Vec<String>)> {
    let output = output.trim();
    let mut ids = vec![];
    let v: Value = match serde_json::from_str(output) {
        Ok(v) => v,
        Err(_) => {
            let events: Vec<Value> = output
                .lines()
                .filter_map(|l| serde_json::from_str::<Value>(l).ok())
                .collect();
            ids.extend(
                events
                    .iter()
                    .filter(|e| e["type"] == "system")
                    .filter_map(|e| e["model"].as_str().map(str::to_owned)),
            );
            events.into_iter().rev().find(|e| e["type"] == "result")?
        }
    };
    let text = v["result"].as_str()?.to_owned();
    if let Some(model) = v["model"].as_str() {
        ids.push(model.to_owned());
    }
    if let Some(usage) = v["modelUsage"].as_object() {
        let mut keys: Vec<String> = usage.keys().cloned().collect();
        keys.sort();
        ids.extend(keys);
    }
    Some((text, v["is_error"] == true, ids))
}

struct Shared {
    versions: Option<Versions>,
    catalog: Option<(Instant, Option<Catalog>)>,
}
static SHARED: Mutex<Shared> = Mutex::new(Shared {
    versions: None,
    catalog: None,
});

fn versions_now(s: &mut Shared) -> &mut Versions {
    // Tests use the built-in versions, whatever this PC has learned.
    s.versions.get_or_insert_with(|| {
        if cfg!(test) {
            Versions::default()
        } else {
            Versions::load(&crate::settings::support_dir())
        }
    })
}

/// Claude Code's list, read again at most every 30 seconds.
fn catalog_now(s: &mut Shared) -> Option<Catalog> {
    if let Some((read, catalog)) = &s.catalog
        && read.elapsed() < Duration::from_secs(30)
    {
        return catalog.clone();
    }
    // Claude Code's home: the stand-in tests and development use (as the engine's hooks do), else
    // this PC's user folder.
    let folder = std::env::var_os("EDITR_HOOKS_HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|h| {
            PathBuf::from(h)
                .join(".claude")
                .join("cache")
                .join("model-catalog")
        });
    // Tests don't read this PC's list.
    let catalog = folder
        .filter(|_| !cfg!(test))
        .and_then(|f| Catalog::load(&f));
    s.catalog = Some((Instant::now(), catalog.clone()));
    catalog
}

/// Learns versions from the model ids in a reply.
pub fn learn(ids: &[String]) {
    let mut s = SHARED.lock().unwrap();
    let versions = versions_now(&mut s);
    if versions.learn(ids) && !cfg!(test) {
        versions.save(&crate::settings::support_dir());
    }
}

/// Claude's main models, newest of each family, as the picker names them.
pub fn main_models() -> Vec<(String, String)> {
    let mut s = SHARED.lock().unwrap();
    let mut out = vec![(String::new(), "Default".to_owned())];
    if let Some(c) = catalog_now(&mut s) {
        out.extend(c.main.into_iter().map(|m| (m.slug, m.name)));
        return out;
    }
    let v = versions_now(&mut s);
    out.extend(FAMILIES.iter().map(|f| (f.to_string(), v.title(f))));
    out
}

/// Claude's models before the newest of each, for a More Models menu.
pub fn older_models() -> Vec<(String, String)> {
    let mut s = SHARED.lock().unwrap();
    if let Some(c) = catalog_now(&mut s) {
        return c.overflow.into_iter().map(|m| (m.slug, m.name)).collect();
    }
    let v = versions_now(&mut s);
    v.older()
        .into_iter()
        .map(|i| (i.clone(), v.title(&i)))
        .collect()
}

/// A model's name with its version: "Opus 5.5" for "opus".
pub fn title(model: &str) -> String {
    let mut s = SHARED.lock().unwrap();
    if let Some(c) = catalog_now(&mut s)
        && let Some(m) = c.main.iter().chain(&c.overflow).find(|m| m.slug == model)
    {
        return m.name.clone();
    }
    versions_now(&mut s).title(model)
}

/// What Claude Code notes beside a model, such as "Requires usage credits".
pub fn note(model: &str) -> Option<String> {
    let mut s = SHARED.lock().unwrap();
    let c = catalog_now(&mut s)?;
    c.main
        .into_iter()
        .chain(c.overflow)
        .find(|m| m.slug == model)?
        .note
}

/// The effort levels a model offers.
pub fn efforts(model: &str) -> Vec<String> {
    let mut s = SHARED.lock().unwrap();
    catalog_now(&mut s)
        .and_then(|c| {
            c.main
                .into_iter()
                .chain(c.overflow)
                .find(|m| m.slug == model)
        })
        .map(|m| m.efforts)
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| EFFORTS.iter().map(|e| e.to_string()).collect())
}

/// Splits models into the newest of each line and the older ones, keeping their order. A line is
/// the slug without its version: gpt-6.2-sol and gpt-6.1-sol are both gpt-*-sol.
pub fn newest_first<M: Clone>(models: &[M], slug: impl Fn(&M) -> &str) -> (Vec<M>, Vec<M>) {
    let parts = |s: &str| {
        let version = |t: &&str| {
            t.starts_with(|c: char| c.is_ascii_digit())
                && t.chars().all(|c| c.is_ascii_digit() || c == '.')
        };
        let tokens: Vec<&str> = s.split('-').collect();
        let line = tokens
            .iter()
            .map(|t| if version(t) { "*" } else { t })
            .collect::<Vec<_>>()
            .join("-");
        (
            line,
            tokens
                .iter()
                .find(|t| version(t))
                .map(|t| t.to_string())
                .unwrap_or_default(),
        )
    };
    let mut best: HashMap<String, String> = HashMap::new();
    for m in models {
        let (line, version) = parts(slug(m));
        if best.get(&line).is_none_or(|b| newer(&version, Some(b))) {
            best.insert(line, version);
        }
    }
    let (mut newest, mut older, mut kept) = (vec![], vec![], std::collections::HashSet::new());
    for m in models {
        let (line, version) = parts(slug(m));
        if best.get(&line) == Some(&version) && kept.insert(line) {
            newest.push(m.clone());
        } else {
            older.push(m.clone());
        }
    }
    (newest, older)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_read_by_family_and_version() {
        assert_eq!(
            parse("claude-opus-5-5"),
            Some(("opus".into(), "5.5".into()))
        );
        assert_eq!(
            parse("claude-opus-5-5-20261001"),
            Some(("opus".into(), "5.5".into()))
        );
        assert_eq!(
            parse("claude-haiku-5[1m]"),
            Some(("haiku".into(), "5".into()))
        );
        assert_eq!(parse("claude-3-5-sonnet"), None);
        assert_eq!(parse("gpt-6"), None);
        assert!(
            newer("5.10", Some("5.9")) && newer("6", Some("5.5")) && !newer("5.5", Some("5.5"))
        );
        assert!(newer("1", None));
    }

    #[test]
    fn newer_versions_are_learned_and_the_old_one_moves_to_more_models() {
        let dir = tempfile::tempdir().unwrap();
        let mut v = Versions::default();
        assert_eq!(v.title("opus"), "Opus 5.5");
        assert_eq!(v.title("claude-opus-4-5"), "Opus 4.5");
        assert_eq!(v.title("lm-model"), "lm-model");
        // The first report is believed; the same again changes nothing.
        assert!(v.learn(&["claude-opus-5-5".into(), "claude-haiku-4-5".into()]));
        assert_eq!(v.title("haiku"), "Haiku 4.5");
        assert!(!v.learn(&["claude-opus-5-5".into(), "claude-opus-5".into()]));
        assert!(v.learn(&[
            "claude-opus-6".into(),
            "nonsense".into(),
            "claude-haiku-5-5".into()
        ]));
        assert_eq!(v.title("opus"), "Opus 6");
        let older = v.older();
        assert_eq!(
            older
                .iter()
                .filter(|i| i.starts_with("claude-opus"))
                .collect::<Vec<_>>(),
            ["claude-opus-5-5", "claude-opus-5", "claude-opus-4-5"]
        );
        assert!(older.contains(&"claude-haiku-4-5".to_owned()));
        v.save(dir.path());
        assert_eq!(Versions::load(dir.path()), v);
        // A damaged file falls back to the defaults.
        std::fs::write(Versions::file(dir.path()), "{").unwrap();
        assert_eq!(Versions::load(dir.path()), Versions::default());
    }

    #[test]
    fn claude_codes_list_is_read_and_its_json_replies_too() {
        let data = json!({"catalog":{"config":{"models":[
            {"id":"claude-opus-5-5","name":"Opus 5.5","section":"main","runtime":{"family":"opus","effort_levels":["low","high","max"]}},
            {"id":"claude-haiku-5-5","name":"Haiku 5.5","section":"main","badge":{"message":"Fast"}},
            {"id":"claude-opus-5","name":"Opus 5","section":"more","badge":{"message":"Requires usage credits"}},
            {"name":"no id"}
        ]}}});
        let c = Catalog::parse(data.to_string().as_bytes()).unwrap();
        assert_eq!(
            c.main.iter().map(|m| m.slug.as_str()).collect::<Vec<_>>(),
            ["opus", "haiku"]
        );
        assert_eq!(c.main[0].efforts, ["low", "high", "max"]);
        assert_eq!(c.overflow[0].slug, "claude-opus-5");
        assert_eq!(
            c.overflow[0].note.as_deref(),
            Some("Requires usage credits")
        );
        assert!(Catalog::parse(b"{\"catalog\":{}}").is_none());

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a-ccd.json"), "{}").unwrap();
        assert!(Catalog::load(dir.path()).is_none());
        std::fs::write(dir.path().join("b-cc.json"), data.to_string()).unwrap();
        assert_eq!(Catalog::load(dir.path()), Some(c));

        let out = json!({"type":"result","result":"Hi.","is_error":false,"modelUsage":{"claude-opus-5-5":{},"claude-haiku-5-5":{}}});
        let (text, failed, ids) = reply(&out.to_string()).unwrap();
        assert_eq!((text.as_str(), failed), ("Hi.", false));
        assert_eq!(ids, ["claude-haiku-5-5", "claude-opus-5-5"]);
        assert!(reply("plain text").is_none());
        let stream = [
            json!({"type":"system","subtype":"init","model":"claude-sonnet-5-5"}).to_string(),
            json!({"type":"rate_limit_event","rate_limit_info":{}}).to_string(),
            json!({"type":"result","result":"Yes.","is_error":true}).to_string(),
        ]
        .join("\n");
        let (text, failed, ids) = reply(&stream).unwrap();
        assert_eq!((text.as_str(), failed), ("Yes.", true));
        assert_eq!(ids, ["claude-sonnet-5-5"]);
    }

    #[test]
    fn the_newest_of_each_line_comes_first() {
        let slugs = [
            "gpt-6.1-sol",
            "gpt-6.2-sol",
            "gpt-6.2-luna",
            "o9-mini",
            "gpt-6.2-sol",
        ];
        let (newest, older) = newest_first(&slugs, |s| s);
        assert_eq!(newest, ["gpt-6.2-sol", "gpt-6.2-luna", "o9-mini"]);
        assert_eq!(older, ["gpt-6.1-sol", "gpt-6.2-sol"]);
    }
}
