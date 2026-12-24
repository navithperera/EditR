//! MixR's shared setup, as on the Mac (`MixRSeats.swift`): the member list (`mixrRoster`), the
//! council's budget and leadership, and the AIs on this PC. DreamR and Reorganize use its
//! members; new chats start with the ones that are on.
use super::council::{Budget, Leadership, Reply, Seat};
use super::lmstudio;
use super::tools::{self, Ask, Kind, Model, Tool};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::Arc;

/// The AI behind a member. The on-device model joins in Phase 6.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Engine {
    #[serde(rename = "claude")]
    Claude,
    #[serde(rename = "codex")]
    Codex,
    #[serde(rename = "gemini")]
    Gemini,
    #[serde(rename = "lmStudio")]
    LmStudio,
}

impl Engine {
    pub fn kind(self) -> Option<Kind> {
        match self {
            Engine::Claude => Some(Kind::Claude),
            Engine::Codex => Some(Kind::Codex),
            Engine::Gemini => Some(Kind::Gemini),
            Engine::LmStudio => None,
        }
    }
}

/// A council member as the owner sets it up: which AI, model and effort, and whether it takes part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub engine: Engine,
    /// Empty means the AI's own default.
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// None for the first seat of an AI; 2, 3… for the extra copies the owner adds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<u32>,
    /// Lets Claude Code, Codex or Gemini search the web. None follows the default in Settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<bool>,
}

fn yes() -> bool {
    true
}

impl Member {
    pub fn new(engine: Engine, model: &str, effort: &str) -> Member {
        Member {
            engine,
            model: model.into(),
            effort: effort.into(),
            enabled: true,
            copy: None,
            search: None,
        }
    }
    pub fn id(&self) -> String {
        let base = match self.engine {
            Engine::LmStudio => format!("lmstudio:{}", self.model),
            Engine::Claude => "claude".into(),
            Engine::Codex => "codex".into(),
            Engine::Gemini => "gemini".into(),
        };
        match self.copy {
            Some(n) => format!("{base}#{n}"),
            None => base,
        }
    }
    pub fn can_search(&self) -> bool {
        self.engine != Engine::LmStudio
    }
    pub fn searches(&self, by_default: bool) -> bool {
        self.search.unwrap_or(self.can_search() && by_default)
    }
}

/// The models and effort levels each kind of member offers.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub codex: Vec<Model>,
    pub gemini: Vec<Model>,
}

pub const CLAUDE_MODELS: [(&str, &str); 5] = [
    ("", "Default"),
    ("fable", "Fable"),
    ("opus", "Opus"),
    ("sonnet", "Sonnet"),
    ("haiku", "Haiku"),
];

impl Catalog {
    pub fn codex_name(&self, slug: &str) -> String {
        self.codex
            .iter()
            .find(|m| m.slug == slug)
            .map_or_else(|| slug.to_owned(), |m| m.name.clone())
    }
    pub fn gemini_name(&self, slug: &str) -> String {
        if let Some(m) = self.gemini.iter().find(|m| m.slug == slug) {
            return m.name.clone();
        }
        // Until Antigravity's list loads: "gemini-4-hydrogen" reads as "Gemini 4 Hydrogen".
        slug.split('-')
            .map(|part| {
                let mut chars = part.chars();
                chars
                    .next()
                    .map(|c| c.to_uppercase().chain(chars).collect())
                    .unwrap_or_default()
            })
            .collect::<Vec<String>>()
            .join(" ")
    }
    /// The AI's name without the copy number.
    pub fn base_name(&self, m: &Member) -> String {
        match m.engine {
            Engine::Claude if m.model.is_empty() => "Claude".into(),
            Engine::Claude => format!("Claude {}", super::claude_models::title(&m.model)),
            Engine::Codex if m.model.is_empty() => "Codex".into(),
            Engine::Codex => self.codex_name(&m.model),
            Engine::Gemini if m.model.is_empty() => "Gemini".into(),
            Engine::Gemini => self.gemini_name(&m.model),
            Engine::LmStudio => lmstudio::short_name(&m.model),
        }
    }
    pub fn name(&self, m: &Member) -> String {
        match m.copy {
            Some(n) => format!("{} #{n}", self.base_name(m)),
            None => self.base_name(m),
        }
    }
    pub fn efforts(&self, m: &Member) -> Vec<String> {
        let all = || tools::EFFORTS.iter().map(|e| e.to_string()).collect();
        match m.engine {
            Engine::Claude => super::claude_models::efforts(&m.model),
            Engine::Codex => self
                .codex
                .iter()
                .find(|x| x.slug == m.model)
                .map_or_else(all, |x| x.efforts.clone()),
            Engine::Gemini => self
                .gemini
                .iter()
                .find(|x| x.slug == m.model)
                .or(self.gemini.first())
                .map(|x| x.efforts.clone())
                .filter(|e| !e.is_empty())
                .unwrap_or_else(all),
            Engine::LmStudio => Vec::new(),
        }
    }
}

/// Claude Code, Codex or Gemini, run by EditR with the member's model and effort.
pub struct CommandSeat {
    pub name: String,
    pub tool: Tool,
    pub ask: Ask,
}

impl Seat for CommandSeat {
    fn name(&self) -> &str {
        &self.name
    }
    fn reply(&self, prompt: String) -> Reply<'_> {
        Box::pin(async move { tools::ask(&self.tool, &prompt, &self.ask).await })
    }
}

pub const LOCAL_SYSTEM: &str = "You are a careful, concise assistant working in a council of AIs.";

/// A model served by LM Studio or Ollama on this PC.
pub struct LmStudioSeat {
    pub name: String,
    pub model: String,
    pub servers: lmstudio::Servers,
}

impl Seat for LmStudioSeat {
    fn name(&self) -> &str {
        &self.name
    }
    fn reply(&self, prompt: String) -> Reply<'_> {
        Box::pin(
            async move { lmstudio::reply(&self.servers, &self.model, LOCAL_SYSTEM, &prompt).await },
        )
    }
}

/// The most seats one AI can have in the council.
pub const MAX_SEATS: usize = 6;

/// Whether two members are seats of the same AI: the same app, or the same local model.
pub fn same_ai(a: &Member, b: &Member) -> bool {
    a.engine == b.engine && (a.engine != Engine::LmStudio || a.model == b.model)
}

#[derive(Clone, Debug)]
pub struct Setup {
    pub roster: Vec<Member>,
    pub budget: Budget,
    pub leadership: Leadership,
    pub tools: Vec<Tool>,
    pub lm_models: Vec<String>,
    pub catalog: Catalog,
    /// Where LM Studio and Ollama listen.
    pub servers: lmstudio::Servers,
}

impl Setup {
    /// The saved setup from the app's settings.
    pub fn from_settings(settings: &Map<String, Value>) -> Setup {
        fn read<T: serde::de::DeserializeOwned + Default>(s: &Map<String, Value>, key: &str) -> T {
            s.get(key)
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default()
        }
        Setup {
            roster: read(settings, "mixrRoster"),
            budget: read(settings, "mixrBudget"),
            leadership: read(settings, "mixrLeadership"),
            tools: Vec::new(),
            lm_models: Vec::new(),
            catalog: Catalog::default(),
            servers: lmstudio::Servers::default(),
        }
    }

    /// The settings to save for the roster, budget and leadership.
    pub fn to_settings(&self) -> [(&'static str, Value); 3] {
        [
            ("mixrRoster", serde_json::to_value(&self.roster).unwrap()),
            ("mixrBudget", serde_json::to_value(&self.budget).unwrap()),
            (
                "mixrLeadership",
                serde_json::to_value(&self.leadership).unwrap(),
            ),
        ]
    }

    /// Find the AIs on this PC, their models, and build the member list the first time.
    pub async fn discover(&mut self, dirs: &[std::path::PathBuf], codex_default: &str) {
        let dirs = dirs.to_vec();
        let found = tokio::task::spawn_blocking(move || tools::installed_in(&dirs))
            .await
            .unwrap_or_default();
        let mut catalog = Catalog::default();
        if let Some(codex) = found.iter().find(|t| t.kind == Kind::Codex) {
            catalog.codex = tools::codex_models(codex).await;
        }
        if let Some(gemini) = found.iter().find(|t| t.kind == Kind::Gemini) {
            catalog.gemini = tools::gemini_models(gemini).await;
        }
        let lm_models = lmstudio::all_models(&self.servers).await;
        self.found(found, catalog, lm_models, codex_default);
    }

    /// Take in what was found: the starting roster when there is none, and any command-line AI
    /// added when it arrived after the roster was made.
    pub fn found(
        &mut self,
        tools: Vec<Tool>,
        catalog: Catalog,
        lm_models: Vec<String>,
        codex_default: &str,
    ) {
        self.tools = tools;
        self.catalog = catalog;
        self.lm_models = lm_models;
        let has = |kind: Kind| self.tools.iter().any(|t| t.kind == kind);
        let codex_default = &self.codex_model(codex_default);
        if self.roster.is_empty() {
            // A starting leader order, strongest first. Reorder it to match the benchmarks you trust.
            let mut start = Vec::new();
            if has(Kind::Claude) {
                start.push(Member::new(Engine::Claude, "opus", "high"));
            }
            if has(Kind::Codex) {
                start.push(Member::new(Engine::Codex, codex_default, "high"));
            }
            if has(Kind::Gemini) {
                start.push(self.new_gemini());
            }
            for model in self.lm_models.iter().take(2) {
                let mut m = Member::new(Engine::LmStudio, model, "");
                m.enabled = false;
                start.push(m);
            }
            self.roster = start;
        } else {
            // An AI installed after the member list was made joins it where it would have
            // started: Claude first, then Codex, then Gemini, before LM Studio's models.
            let order = [Engine::Claude, Engine::Codex, Engine::Gemini];
            for (rank, engine) in order.into_iter().enumerate() {
                let Some(kind) = engine.kind() else { continue };
                if !has(kind) || self.roster.iter().any(|m| m.engine == engine) {
                    continue;
                }
                let after = self
                    .roster
                    .iter()
                    .rposition(|m| order[..rank].contains(&m.engine))
                    .map_or(0, |i| i + 1);
                let member = match engine {
                    Engine::Claude => Member::new(Engine::Claude, "opus", "high"),
                    Engine::Codex => Member::new(Engine::Codex, codex_default, "high"),
                    _ => self.new_gemini(),
                };
                self.roster.insert(after, member);
            }
        }
    }

    /// The model a new Codex member uses: the one in Codex's own settings, unless Codex lists
    /// models for this account and that isn't one of them (a ChatGPT account can't use every
    /// model), when the first listed is used instead. Empty means Codex's own default.
    pub fn codex_model(&self, configured: &str) -> String {
        let listed = &self.catalog.codex;
        match listed.first() {
            Some(first) if !listed.iter().any(|m| m.slug == configured) => first.slug.clone(),
            _ => configured.to_owned(),
        }
    }

    /// Gemini's default seat: the first model Antigravity lists, at high effort.
    pub fn new_gemini(&self) -> Member {
        let model = self
            .catalog
            .gemini
            .first()
            .map(|m| m.slug.clone())
            .unwrap_or_default();
        Member::new(Engine::Gemini, &model, "high")
    }

    pub fn name(&self, m: &Member) -> String {
        self.catalog.name(m)
    }

    /// The models each command-line AI offers, for choosing one in a chat.
    pub fn models(&self, kind: Kind) -> Vec<(String, String)> {
        let default = || ("".to_owned(), "Default".to_owned());
        let listed = |list: &[Model]| {
            list.iter()
                .map(|m| (m.slug.clone(), m.name.clone()))
                .collect::<Vec<_>>()
        };
        match kind {
            Kind::Claude => super::claude_models::main_models()
                .into_iter()
                .chain(super::claude_models::older_models())
                .collect(),
            Kind::Codex => {
                let (newest, older) =
                    super::claude_models::newest_first(&self.catalog.codex, |m| &m.slug);
                std::iter::once(default())
                    .chain(listed(&newest))
                    .chain(listed(&older))
                    .collect()
            }
            Kind::Gemini if self.catalog.gemini.is_empty() => vec![default()],
            Kind::Gemini => listed(&self.catalog.gemini),
        }
    }

    /// Models listed under More Models: Claude's older ones, and Codex's before the newest of
    /// each line, as on the Mac.
    pub fn is_older(&self, kind: Kind, slug: &str) -> bool {
        match kind {
            Kind::Claude => super::claude_models::older_models()
                .iter()
                .any(|(s, _)| s == slug),
            Kind::Codex => super::claude_models::newest_first(&self.catalog.codex, |m| &m.slug)
                .1
                .iter()
                .any(|m| m.slug == slug),
            Kind::Gemini => false,
        }
    }

    /// Each model as the window lists it: slug, name, any note, and whether it's under More Models.
    pub fn model_choices(&self, kind: Kind) -> Vec<Value> {
        let older: Vec<String> = match kind {
            Kind::Claude => super::claude_models::older_models()
                .into_iter()
                .map(|m| m.0)
                .collect(),
            Kind::Codex => super::claude_models::newest_first(&self.catalog.codex, |m| &m.slug)
                .1
                .into_iter()
                .map(|m| m.slug)
                .collect(),
            Kind::Gemini => vec![],
        };
        self.models(kind)
            .into_iter()
            .map(|(slug, name)| {
                let mut v = serde_json::json!({"slug": slug, "name": name});
                if older.contains(&slug) {
                    v["older"] = true.into();
                }
                if kind == Kind::Claude
                    && let Some(note) = super::claude_models::note(&slug)
                {
                    v["note"] = note.into();
                }
                v
            })
            .collect()
    }

    /// The roster as the window shows it in Set Up AIs: each member with its name, models and
    /// efforts.
    pub fn view(&self, search_by_default: bool) -> serde_json::Value {
        use serde_json::json;
        let roster: Vec<Value> = self
            .roster
            .iter()
            .map(|m| {
                let models: Vec<Value> = match m.engine.kind() {
                    Some(kind) => self.model_choices(kind),
                    None => self.lm_models.iter().map(|x| json!({"slug": x, "name": lmstudio::short_name(x)})).collect(),
                };
                json!({
                    "member": m, "id": m.id(), "name": self.name(m), "baseName": self.catalog.base_name(m),
                    "searches": m.searches(search_by_default), "canSearch": m.can_search(),
                    "efforts": self.catalog.efforts(m), "models": models, "seats": self.seat_count(m),
                })
            })
            .collect();
        json!({
            "roster": roster,
            "budget": self.budget,
            "leadership": self.leadership,
            "summary": self.budget.summary(),
            "levelName": self.budget.level_name(),
            "tools": self.tools.iter().map(|t| t.kind.key()).collect::<Vec<_>>(),
            "lmModels": self.lm_models,
        })
    }

    /// The seat that runs one member, if its AI is on this PC.
    pub fn seat(&self, m: &Member, search_by_default: bool) -> Option<Arc<dyn Seat>> {
        let name = self.name(m);
        match m.engine.kind() {
            Some(kind) => {
                let tool = self.tools.iter().find(|t| t.kind == kind)?.clone();
                Some(Arc::new(CommandSeat {
                    name,
                    tool,
                    ask: Ask {
                        model: m.model.clone(),
                        effort: m.effort.clone(),
                        web_search: m.searches(search_by_default),
                        seconds: 600,
                        alone: false,
                    },
                }))
            }
            None if !self.lm_models.contains(&m.model) => None,
            None => Some(Arc::new(LmStudioSeat {
                name,
                model: m.model.clone(),
                servers: self.servers.clone(),
            })),
        }
    }

    /// The seats for the members that are on, in leader order.
    pub fn seats(&self, search_by_default: bool) -> Vec<Arc<dyn Seat>> {
        self.roster
            .iter()
            .filter(|m| m.enabled)
            .filter_map(|m| self.seat(m, search_by_default))
            .collect()
    }

    /// A new copy of a member, numbered after every seat of the same AI already in the roster.
    pub fn copy_of(member: &Member, roster: &[Member]) -> Member {
        let mut twin = member.clone();
        let highest = roster
            .iter()
            .filter(|m| m.engine == member.engine)
            .map(|m| m.copy.unwrap_or(1))
            .max()
            .unwrap_or(1);
        twin.copy = Some(highest + 1);
        twin.enabled = true;
        twin
    }

    /// How many seats this member's AI has, copies included.
    pub fn seat_count(&self, member: &Member) -> usize {
        self.roster.iter().filter(|m| same_ai(m, member)).count()
    }

    /// Give an AI this many seats: copies join after the AI's last seat, or the newest copies
    /// leave. Its first seat always stays.
    pub fn seated(roster: &[Member], member: &Member, count: usize) -> Vec<Member> {
        let mut roster = roster.to_vec();
        let count = count.clamp(1, MAX_SEATS);
        let source = roster
            .iter()
            .find(|m| m.id() == member.id())
            .cloned()
            .unwrap_or_else(|| member.clone());
        while roster.iter().filter(|m| same_ai(m, member)).count() < count {
            let Some(last) = roster.iter().rposition(|m| same_ai(m, member)) else {
                break;
            };
            let twin = Self::copy_of(&source, &roster);
            roster.insert(last + 1, twin);
        }
        while roster.iter().filter(|m| same_ai(m, member)).count() > count {
            let Some(newest) = (0..roster.len())
                .filter(|&i| same_ai(&roster[i], member) && roster[i].copy.is_some())
                .max_by_key(|&i| roster[i].copy)
            else {
                break;
            };
            roster.remove(newest);
        }
        roster
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn model(slug: &str, name: &str) -> Model {
        Model {
            slug: slug.into(),
            name: name.into(),
            efforts: vec!["low".into(), "high".into()],
        }
    }

    #[test]
    fn members_read_and_write_as_the_mac_saves_them() {
        let saved = json!([
            {"engine": "claude", "model": "opus", "effort": "high", "enabled": true},
            {"engine": "lmStudio", "model": "qwen/qwen3-8b", "effort": "", "enabled": false, "copy": 2, "search": false}
        ]);
        let mut settings = Map::new();
        settings.insert("mixrRoster".into(), saved.clone());
        settings.insert(
            "mixrBudget".into(),
            json!({"mode": "rounds", "level": 0.4, "rounds": 5, "minutes": 4, "tokens": 120000}),
        );
        let setup = Setup::from_settings(&settings);
        assert_eq!(setup.roster.len(), 2);
        assert_eq!(setup.budget.max_rounds(), 5);
        assert_eq!(setup.leadership, Leadership::default());
        assert_eq!(setup.roster[1].id(), "lmstudio:qwen/qwen3-8b#2");
        assert_eq!(setup.name(&setup.roster[0]), "Claude Opus 5.5");
        assert_eq!(setup.name(&setup.roster[1]), "qwen3-8b #2");
        assert_eq!(setup.to_settings()[0].1, saved);
        // Damaged settings start fresh rather than failing.
        let mut broken = Map::new();
        broken.insert("mixrRoster".into(), json!("nonsense"));
        assert!(Setup::from_settings(&broken).roster.is_empty());
    }

    #[test]
    fn codex_starts_on_a_model_this_account_can_use() {
        let mut setup = Setup::from_settings(&Map::new());
        // Nothing listed: Codex's own setting, whatever it is.
        assert_eq!(setup.codex_model("gpt-6.2-astra"), "gpt-6.2-astra");
        setup.catalog = Catalog {
            codex: vec![
                model("gpt-6-luna", "GPT-6-Luna"),
                model("gpt-5.6-luna", "GPT-5.6-Luna"),
            ],
            gemini: vec![],
        };
        assert_eq!(setup.codex_model("gpt-5.6-luna"), "gpt-5.6-luna");
        // Set in config.toml but not offered to a ChatGPT account, or not set at all.
        assert_eq!(setup.codex_model("gpt-6.2-astra"), "gpt-6-luna");
        assert_eq!(setup.codex_model(""), "gpt-6-luna");
    }

    #[test]
    fn names_follow_each_catalog() {
        let catalog = Catalog {
            codex: vec![model("gpt-x", "GPT X")],
            gemini: vec![],
        };
        assert_eq!(
            catalog.base_name(&Member::new(Engine::Codex, "gpt-x", "")),
            "GPT X"
        );
        assert_eq!(
            catalog.base_name(&Member::new(Engine::Codex, "other", "")),
            "other"
        );
        assert_eq!(
            catalog.base_name(&Member::new(Engine::Codex, "", "")),
            "Codex"
        );
        assert_eq!(
            catalog.base_name(&Member::new(Engine::Gemini, "gemini-4-hydrogen", "")),
            "Gemini 4 Hydrogen"
        );
        assert_eq!(
            catalog.efforts(&Member::new(Engine::Codex, "gpt-x", "")),
            ["low", "high"]
        );
        assert_eq!(
            catalog.efforts(&Member::new(Engine::Claude, "", "")).len(),
            5
        );
        assert!(
            catalog
                .efforts(&Member::new(Engine::LmStudio, "m", ""))
                .is_empty()
        );
        let mut m = Member::new(Engine::Claude, "", "");
        assert!(m.searches(true) && !m.searches(false));
        m.search = Some(false);
        assert!(!m.searches(true));
        assert!(!Member::new(Engine::LmStudio, "m", "").searches(true));
    }

    #[test]
    fn the_starting_roster_and_a_late_gemini() {
        let tool = |kind| {
            let dir = tempfile::tempdir().unwrap();
            let name = match kind {
                Kind::Claude => "claude.exe",
                Kind::Codex => "codex.exe",
                Kind::Gemini => "agy.exe",
            };
            std::fs::write(dir.path().join(name), b"").unwrap();
            tools::installed_in(&[dir.path().to_path_buf()]).remove(0)
        };
        let mut setup = Setup::from_settings(&Map::new());
        setup.found(
            vec![tool(Kind::Claude), tool(Kind::Codex)],
            Catalog::default(),
            vec!["a".into(), "b".into(), "c".into()],
            "gpt-default",
        );
        let ids: Vec<String> = setup.roster.iter().map(Member::id).collect();
        assert_eq!(ids, ["claude", "codex", "lmstudio:a", "lmstudio:b"]);
        assert_eq!(setup.roster[1].model, "gpt-default");
        assert!(!setup.roster[2].enabled);
        assert_eq!(setup.seats(true).len(), 2, "LM Studio members start off");

        let catalog = Catalog {
            codex: vec![],
            gemini: vec![model("gemini-test", "Gemini Test")],
        };
        setup.found(vec![tool(Kind::Gemini)], catalog, Vec::new(), "");
        let ids: Vec<String> = setup.roster.iter().map(Member::id).collect();
        assert_eq!(
            ids,
            ["claude", "codex", "gemini", "lmstudio:a", "lmstudio:b"]
        );
        assert_eq!(setup.roster[2].model, "gemini-test");
        // Only Gemini is installed now: its seat runs, Claude's and Codex's don't.
        let names: Vec<String> = setup
            .seats(true)
            .iter()
            .map(|s| s.name().to_owned())
            .collect();
        assert_eq!(names, ["Gemini Test"]);

        // Codex and Claude installed after a roster that had only Gemini join where they'd
        // have started, and a second look adds nothing.
        let mut late = Setup::from_settings(&Map::new());
        late.found(
            vec![tool(Kind::Gemini)],
            Catalog::default(),
            vec!["a".into()],
            "",
        );
        let all = || vec![tool(Kind::Claude), tool(Kind::Codex), tool(Kind::Gemini)];
        late.found(all(), Catalog::default(), vec!["a".into()], "gpt-late");
        late.found(all(), Catalog::default(), vec!["a".into()], "gpt-late");
        let ids: Vec<String> = late.roster.iter().map(Member::id).collect();
        assert_eq!(ids, ["claude", "codex", "gemini", "lmstudio:a"]);
        assert_eq!(late.roster[1].model, "gpt-late");
    }

    #[test]
    fn seats_are_added_and_removed_as_copies() {
        let claude = Member::new(Engine::Claude, "opus", "high");
        let roster = vec![claude.clone(), Member::new(Engine::Codex, "", "")];
        let three = Setup::seated(&roster, &claude, 3);
        let ids: Vec<String> = three.iter().map(Member::id).collect();
        assert_eq!(ids, ["claude", "claude#2", "claude#3", "codex"]);
        let catalog = Catalog::default();
        assert_eq!(catalog.name(&three[2]), "Claude Opus 5.5 #3");
        assert_eq!(Setup::seated(&three, &claude, 99).len(), MAX_SEATS + 1);
        let back = Setup::seated(&three, &claude, 0);
        let ids: Vec<String> = back.iter().map(Member::id).collect();
        assert_eq!(ids, ["claude", "codex"], "the first seat always stays");
        // LM Studio models are separate AIs.
        let a = Member::new(Engine::LmStudio, "a", "");
        let b = Member::new(Engine::LmStudio, "b", "");
        assert!(!same_ai(&a, &b));
        assert_eq!(Setup::copy_of(&a, &[a.clone(), b.clone()]).copy, Some(2));
    }
}
