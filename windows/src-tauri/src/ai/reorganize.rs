//! Reorganize with AI, as on the Mac (`Reorganizer.swift`, `Reorganize.swift`): the owner picks
//! memories and says how to reorganize them, an AI (or the MixR council) proposes new versions,
//! and nothing is written until the owner applies them. The engine writes the notes and keeps a
//! backup to revert for a day (`editr-engine reorganize apply/revert/list/discard`).
//!
//! The session lives here rather than in the window so a long AI request keeps going while the
//! window is hidden; the window shows it and is told `reorganize-changed` after each change.
use super::app::Chats;
use super::council::{Council, Role};
use super::setup::{Engine, Member, Setup};
use super::tools::{self, Kind};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

/// Where memories live in a memory folder; the AI writes only there.
pub const FOLDERS: [&str; 4] = ["profile/", "projects/", "knowledge/", "journal/"];

/// Which AI does a job: one AI with its model and effort, or the MixR council. Saved as the
/// Mac saves it, `{"member": {...}, "council": false}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub member: Member,
    #[serde(default)]
    pub council: bool,
}

impl Choice {
    pub fn one(member: Member) -> Choice {
        Choice {
            member,
            council: false,
        }
    }
    pub fn name(&self, setup: &Setup) -> String {
        if self.council {
            "MixR council".into()
        } else {
            setup.name(&self.member)
        }
    }
}

/// A note as the AI is shown it.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub path: String,
    pub raw: String,
}

/// One proposed change: `before` is None for a new note, `after` None for a deleted one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// What the AI proposes for the chosen notes, shown before anything is written.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub changes: Vec<Change>,
    pub summary: String,
    /// Changes the AI suggested outside the chosen notes, which are left alone.
    #[serde(default)]
    pub skipped: Vec<String>,
}

/// A name that is only a date, such as 2026-11-28, 2026-03 or 2026. Matches the engine's rule
/// (`^\d{4}([-_./]\d{1,2}){0,2}$`).
pub fn is_date_like(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.len() < 4 || !bytes[..4].iter().all(u8::is_ascii_digit) {
        return false;
    }
    let mut rest = &bytes[4..];
    let mut parts = 0;
    while !rest.is_empty() {
        if parts == 2 || !b"-_./".contains(&rest[0]) {
            return false;
        }
        let digits = rest[1..].iter().take_while(|b| b.is_ascii_digit()).count();
        if !(1..=2).contains(&digits) {
            return false;
        }
        rest = &rest[1 + digits..];
        parts += 1;
    }
    true
}

/// SHA-256 in hex, as the engine checks a note hasn't changed since the AI saw it.
pub fn hash(text: &str) -> String {
    ring::digest::digest(&ring::digest::SHA256, text.as_bytes())
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn prompt(instruction: &str, notes: &[Note]) -> String {
    let files = notes
        .iter()
        .map(|n| format!("=== {} ===\n{}", n.path, n.raw))
        .collect::<Vec<_>>()
        .join("\n\n");
    format!(
        "You are reorganizing notes in the owner's memory folder, following the owner's instruction.

The owner's instruction:
{instruction}

Rules:
- Keep every fact unless the instruction says to remove it. Don't add facts that aren't in the notes.
- Each note is Markdown with YAML frontmatter between --- lines. Keep its frontmatter fields (title, type, sensitivity, dates and so on) unless the instruction asks to change them.
- Some facts end with a tag in italics such as _(chatgpt · learned 2026-03 · personal)_. Keep each tag exactly as written, on the same line as its fact.
- Notes live in profile/, projects/, knowledge/ or journal/ with lowercase-hyphenated .md names. New notes go in those folders too. Link related notes with [[note name]] where it helps.
- A date is never a category, branch, heading or note name; keep dates in each fact's tag.
- Change, create or delete only these notes.

Reply with one JSON object and nothing else:
{{\"summary\": \"one or two sentences on what you changed\", \"notes\": [{{\"path\": \"folder/name.md\", \"content\": \"the complete new file\"}}], \"delete\": [\"folder/name.md\"]}}
List only notes that change or are new.

The notes:
{files}"
    )
}

/// Whether the AI may write this path: a Markdown note in a memory folder, not hidden.
fn valid(path: &str) -> bool {
    FOLDERS.iter().any(|f| path.starts_with(f))
        && path.ends_with(".md")
        && !path.contains("..")
        && !path.contains('\\')
        && !path
            .split('/')
            .any(|part| part.starts_with('.') || part.starts_with('_'))
}

pub const FORMAT_FAILURE: &str =
    "The AI didn't reply in the expected format. Try again, or choose another AI in More.";

/// Read the AI's JSON, keeping only changes to valid memory paths and deletions of chosen notes.
pub fn parse(reply: &str, notes: &[Note], existing: &HashSet<String>) -> Result<Plan, String> {
    let object = match (reply.find('{'), reply.rfind('}')) {
        (Some(start), Some(end)) if start < end => {
            serde_json::from_str::<Value>(&reply[start..=end]).ok()
        }
        _ => None,
    }
    .filter(Value::is_object)
    .ok_or(FORMAT_FAILURE)?;
    let mut chosen: HashMap<&str, &str> = HashMap::new();
    for n in notes {
        chosen.entry(&n.path).or_insert(&n.raw);
    }
    let mut changes = Vec::new();
    let mut skipped = Vec::new();
    let mut seen = HashSet::new();
    for item in object["notes"].as_array().into_iter().flatten() {
        let (Some(path), Some(content)) = (item["path"].as_str(), item["content"].as_str()) else {
            continue;
        };
        let path = path.trim();
        if seen.contains(path) {
            continue;
        }
        // Overwriting a note the AI wasn't shown would lose what's in it, and a new note is
        // never named for a date.
        let before = chosen.get(path).copied();
        let stem = path.rsplit('/').next().unwrap_or(path).replace(".md", "");
        let dated = before.is_none() && is_date_like(&stem);
        if !valid(path) || dated || (before.is_none() && existing.contains(path)) {
            skipped.push(path.to_owned());
            continue;
        }
        seen.insert(path.to_owned());
        if before == Some(content) {
            continue;
        }
        changes.push(Change {
            path: path.to_owned(),
            before: before.map(str::to_owned),
            after: Some(content.to_owned()),
        });
    }
    for path in object["delete"].as_array().into_iter().flatten() {
        let Some(path) = path.as_str() else { continue };
        if seen.contains(path) {
            continue;
        }
        let Some(before) = chosen.get(path) else {
            skipped.push(path.to_owned());
            continue;
        };
        seen.insert(path.to_owned());
        changes.push(Change {
            path: path.to_owned(),
            before: Some((*before).to_owned()),
            after: None,
        });
    }
    Ok(Plan {
        changes,
        summary: object["summary"].as_str().unwrap_or("").trim().to_owned(),
        skipped,
    })
}

/// The engine's input for a plan: each note's new content, checked against what the AI was shown.
pub fn apply_input(plan: &Plan, instruction: &str, ai: &str, kind: &str) -> String {
    let changes: Vec<Value> = plan
        .changes
        .iter()
        .map(|c| {
            json!({
                "path": c.path,
                "base_sha256": c.before.as_deref().map_or_else(|| "absent".to_owned(), hash),
                "content": c.after,
            })
        })
        .collect();
    json!({"prompt": instruction, "ai": ai, "kind": kind, "changes": changes}).to_string()
}

// MARK: Choosing the AI

/// A mid-level AI by default: Claude Sonnet, else Codex at medium effort, else Gemini, else a
/// local model, Phi-4-mini first. None when no AI is on this PC.
pub fn default_choice(setup: &Setup, codex_default: &str) -> Option<Choice> {
    let has = |kind: Kind| setup.tools.iter().any(|t| t.kind == kind);
    let member = if has(Kind::Claude) {
        Member::new(Engine::Claude, "sonnet", "medium")
    } else if has(Kind::Codex) {
        Member::new(Engine::Codex, &setup.codex_model(codex_default), "medium")
    } else if has(Kind::Gemini) {
        let mut m = setup.new_gemini();
        m.effort = "medium".into();
        m
    } else {
        Member::new(Engine::LmStudio, setup.lm_models.first()?, "")
    };
    Some(Choice::one(member))
}

/// The AIs a job can use, with the chosen one's models and efforts, for the window's picker
/// (the Mac's `AIChoiceRows`).
pub fn options(setup: &Setup, choice: Option<&Choice>, recommended: Option<&Choice>) -> Value {
    let current = choice.filter(|c| !c.council).map(|c| &c.member);
    let keep = |engine: Engine, fresh: Member| match current {
        Some(m) if m.engine == engine => m.clone(),
        _ => fresh,
    };
    let has = |kind: Kind| setup.tools.iter().any(|t| t.kind == kind);
    let mut list: Vec<(Member, String)> = Vec::new();
    if has(Kind::Claude) {
        let m = keep(
            Engine::Claude,
            Member::new(Engine::Claude, "sonnet", "medium"),
        );
        list.push((m, "Claude".into()));
    }
    if has(Kind::Codex) {
        let fresh = Member::new(
            Engine::Codex,
            &setup.codex_model(&tools::codex_default_model()),
            "medium",
        );
        list.push((keep(Engine::Codex, fresh), "Codex (ChatGPT)".into()));
    }
    if has(Kind::Gemini) {
        let mut fresh = setup.new_gemini();
        fresh.effort = "medium".into();
        list.push((keep(Engine::Gemini, fresh), "Gemini (Antigravity)".into()));
    }
    for model in &setup.lm_models {
        let m = Member::new(Engine::LmStudio, model, "");
        let name = setup.name(&m);
        let place = match super::lmstudio::server_name(model) {
            "EditR" => "EditR's AI on this PC",
            server => server,
        };
        list.push((m, format!("{name} ({place})")));
    }
    let (models, efforts) = match current {
        Some(m) => {
            let mut models: Vec<(String, String)> = match m.engine.kind() {
                Some(kind) => setup.models(kind),
                None => Vec::new(),
            };
            if m.engine == Engine::Gemini && !models.iter().any(|(s, _)| s.is_empty()) {
                models.insert(0, (String::new(), "Default".into()));
            }
            if !m.model.is_empty()
                && !models.iter().any(|(s, _)| *s == m.model)
                && !models.is_empty()
            {
                models.push((m.model.clone(), m.model.clone()));
            }
            (models, setup.catalog.efforts(m))
        }
        None => (Vec::new(), Vec::new()),
    };
    json!({
        "options": list.iter().map(|(m, label)| json!({"id": m.id(), "label": label, "member": m})).collect::<Vec<_>>(),
        "models": models.iter().map(|(slug, name)| {
            let mut v = json!({"slug": slug, "name": name});
            if current.and_then(|m| m.engine.kind()).is_some_and(|k| setup.is_older(k, slug)) {
                v["older"] = true.into();
            }
            v
        }).collect::<Vec<_>>(),
        "efforts": efforts,
        "recommended": recommended,
        "recommendedName": recommended.map(|c| c.name(setup)),
        "name": choice.map(|c| c.name(setup)),
    })
}

/// Ask the chosen AI. The council works with the members that are on in Set Up AIs; `progress`
/// hears each step. With `room`, the council's question and steps are posted in that chat, as
/// Reorganize does on the Mac.
pub async fn ask(
    chats: &Chats,
    choice: &Choice,
    prompt: &str,
    progress: Arc<dyn Fn(String) + Send + Sync>,
    room: Option<(Arc<super::room::Room>, String)>,
) -> Result<String, String> {
    let setup = chats.hub.shared.setup.read().unwrap().clone();
    if choice.council {
        // The council's members answer without searching the web: they're shown the notes.
        let seats = setup.seats(false);
        if seats.is_empty() {
            return Err("Turn on at least one AI in Set Up AIs first.".into());
        }
        let room = room.map(|(room, question)| {
            if !room.live() {
                room.new_chat(Vec::new(), true, chats.starts_on_air());
            }
            room.council_post("", &question, true);
            room
        });
        let outcome = Council::new(seats, setup.budget.clone(), setup.leadership.clone())
            .on_event(move |event| {
                progress(if event.role == Role::System {
                    event.text.clone()
                } else {
                    format!("{} · round {}", event.speaker, event.round)
                });
                if let Some(room) = &room {
                    let sender = if event.role == Role::System {
                        "MixR".to_owned()
                    } else {
                        format!("{} · MixR", event.speaker)
                    };
                    room.council_post(&sender, &event.text, false);
                }
            })
            .run(prompt, "")
            .await;
        return Ok(outcome.answer);
    }
    let mut member = choice.member.clone();
    member.search = Some(false);
    let Some(seat) = setup.seat(&member, false) else {
        return Err(format!(
            "{} isn't available on this PC. Choose another AI in More.",
            choice.name(&setup)
        ));
    };
    seat.reply(prompt.to_owned()).await
}

// MARK: The session

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "phase", rename_all = "camelCase")]
pub enum Phase {
    Choosing,
    /// Since when, in milliseconds since 1970.
    Working {
        since: u64,
    },
    Preview {
        plan: Plan,
    },
    Applied {
        backup: Value,
    },
}

struct Session {
    phase: Phase,
    selected: BTreeSet<String>,
    instruction: String,
    choice: Option<Choice>,
    backups: Vec<Value>,
    issue: String,
    progress: String,
    /// Bumped by each start and stop, so a stopped request's reply is dropped.
    generation: u64,
}

/// Reorganize's state, kept while the window is hidden.
pub struct Reorganize {
    state: Mutex<Session>,
    task: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    handle: AppHandle,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The note's text now, or None when it doesn't exist.
pub async fn snapshot(chats: &Chats, path: &str) -> Result<Option<String>, String> {
    let data = chats
        .engine(
            vec![
                "note".into(),
                "snapshot".into(),
                "--path".into(),
                path.into(),
            ],
            None,
        )
        .await?;
    Ok(data["raw"].as_str().map(str::to_owned))
}

/// Every note's path in the open memory folder.
pub async fn note_paths(chats: &Chats) -> Result<Vec<String>, String> {
    let rows = chats
        .engine(vec!["notes".into(), "list".into()], None)
        .await?;
    Ok(rows
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["path"].as_str().map(str::to_owned))
        .collect())
}

impl Reorganize {
    pub fn new(handle: &AppHandle, settings: &serde_json::Map<String, Value>) -> Reorganize {
        let choice = settings
            .get("reorganizeAI")
            .and_then(|v| serde_json::from_value(v.clone()).ok());
        Reorganize {
            state: Mutex::new(Session {
                phase: Phase::Choosing,
                selected: BTreeSet::new(),
                instruction: String::new(),
                choice,
                backups: Vec::new(),
                issue: String::new(),
                progress: String::new(),
                generation: 0,
            }),
            task: Mutex::new(None),
            handle: handle.clone(),
        }
    }

    fn chats(&self) -> State<'_, Chats> {
        self.handle.state::<Chats>()
    }

    fn changed(&self) {
        let _ = self.handle.emit("reorganize-changed", ());
    }

    pub fn view(&self) -> Value {
        let s = self.state.lock().unwrap();
        let setup = self.chats().hub.shared.setup.read().unwrap().clone();
        let recommended = default_choice(&setup, &tools::codex_default_model());
        // The phase's fields sit beside the rest: {"phase": "preview", "plan": …, "selected": …}.
        let mut view = serde_json::to_value(&s.phase).unwrap_or_else(|_| json!({}));
        view.as_object_mut().unwrap().extend(
            json!({
            "selected": s.selected,
            "instruction": s.instruction,
            "choice": s.choice,
            "ai": options(&setup, s.choice.as_ref(), recommended.as_ref()),
            "backups": s.backups,
            "issue": s.issue,
            "progress": s.progress,
            })
            .as_object()
            .unwrap()
            .clone(),
        );
        view
    }

    /// Reload what can be undone; listing also deletes backups past their time.
    pub async fn load_backups(&self) {
        let list = self
            .chats()
            .engine(vec!["reorganize".into(), "list".into()], None)
            .await
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        self.state.lock().unwrap().backups = list;
        self.changed();
    }

    /// Before the sheet shows: the default AI the first time, and the backups.
    pub async fn prepare(&self) {
        if self.state.lock().unwrap().choice.is_none() {
            let setup = self.chats().hub.shared.setup.read().unwrap().clone();
            if let Some(choice) = default_choice(&setup, &tools::codex_default_model()) {
                self.set_choice(Some(choice));
            }
        }
        self.load_backups().await;
    }

    pub fn set_choice(&self, choice: Option<Choice>) {
        self.state.lock().unwrap().choice = choice.clone();
        crate::set_setting(
            &self.handle,
            "reorganizeAI",
            serde_json::to_value(choice).unwrap_or(Value::Null),
        );
        self.changed();
    }

    /// Change what the owner chose, typed or the phase they went back to.
    pub fn set(&self, params: &Value) {
        {
            let mut s = self.state.lock().unwrap();
            if let Some(paths) = params["selected"].as_array() {
                s.selected = paths
                    .iter()
                    .filter_map(|p| p.as_str().map(str::to_owned))
                    .collect();
            }
            if let Some(text) = params["instruction"].as_str() {
                s.instruction = text.to_owned();
            }
            if params["choosing"] == true && !matches!(s.phase, Phase::Working { .. }) {
                s.phase = Phase::Choosing;
            }
            if params["dismissIssue"] == true {
                s.issue.clear();
            }
        }
        if let Some(choice) = params.get("choice") {
            self.set_choice(serde_json::from_value(choice.clone()).ok());
        }
        self.changed();
    }

    /// Open Reorganize with these notes chosen, unless it's busy with others.
    pub fn open_with(&self, paths: Vec<String>) {
        let mut s = self.state.lock().unwrap();
        if matches!(s.phase, Phase::Choosing) && !paths.is_empty() {
            s.selected = paths.into_iter().collect();
        }
        drop(s);
        self.changed();
    }

    pub fn start(self: &Arc<Self>) {
        let (paths, instruction, choice, generation) = {
            let mut s = self.state.lock().unwrap();
            let Some(choice) = s.choice.clone() else {
                return;
            };
            if s.selected.is_empty() || s.instruction.trim().is_empty() {
                return;
            }
            s.issue.clear();
            s.progress.clear();
            s.generation += 1;
            s.phase = Phase::Working { since: now_ms() };
            (
                s.selected.iter().cloned().collect::<Vec<_>>(),
                s.instruction.clone(),
                choice,
                s.generation,
            )
        };
        self.changed();
        let me = self.clone();
        let task = tauri::async_runtime::spawn(async move {
            let result = me.work(&paths, &instruction, &choice, generation).await;
            let mut s = me.state.lock().unwrap();
            if s.generation != generation {
                return;
            }
            match result {
                Ok(plan) => s.phase = Phase::Preview { plan },
                Err(e) => {
                    s.issue = e;
                    s.phase = Phase::Choosing;
                }
            }
            drop(s);
            me.changed();
        });
        *self.task.lock().unwrap() = Some(task);
    }

    async fn work(
        self: &Arc<Self>,
        paths: &[String],
        instruction: &str,
        choice: &Choice,
        generation: u64,
    ) -> Result<Plan, String> {
        let chats = self.chats();
        let mut notes = Vec::new();
        for path in paths {
            if let Some(raw) = snapshot(&chats, path).await? {
                notes.push(Note {
                    path: path.clone(),
                    raw,
                });
            }
        }
        let prompt = prompt(instruction, &notes);
        let me = self.clone();
        let progress = Arc::new(move |step: String| {
            let mut s = me.state.lock().unwrap();
            if s.generation == generation {
                s.progress = step;
                drop(s);
                me.changed();
            }
        });
        let question = format!("Reorganize {} notes: {instruction}", notes.len());
        let reply = ask(
            &chats,
            choice,
            &prompt,
            progress,
            Some((chats.hub.room(), question)),
        )
        .await?;
        let existing: HashSet<String> = note_paths(&chats).await?.into_iter().collect();
        let plan = parse(&reply, &notes, &existing)?;
        if plan.changes.is_empty() {
            return Err(if plan.summary.is_empty() {
                "The AI didn't suggest any changes.".into()
            } else {
                plan.summary
            });
        }
        Ok(plan)
    }

    pub fn cancel(&self) {
        if let Some(task) = self.task.lock().unwrap().take() {
            task.abort();
        }
        let mut s = self.state.lock().unwrap();
        s.generation += 1;
        s.phase = Phase::Choosing;
        drop(s);
        self.changed();
    }

    pub async fn apply(&self) {
        let (plan, instruction, ai) = {
            let mut s = self.state.lock().unwrap();
            let Phase::Preview { plan } = &s.phase else {
                return;
            };
            let plan = plan.clone();
            s.issue.clear();
            let setup = self.chats().hub.shared.setup.read().unwrap().clone();
            let ai = s
                .choice
                .as_ref()
                .map_or_else(|| "AI".to_owned(), |c| c.name(&setup));
            (plan, s.instruction.clone(), ai)
        };
        let input = apply_input(&plan, &instruction, &ai, "reorganize");
        let applied = self
            .chats()
            .engine(
                vec![
                    "reorganize".into(),
                    "apply".into(),
                    "--content-stdin".into(),
                ],
                Some(input),
            )
            .await;
        match applied {
            Ok(backup) => {
                rewritten(&self.handle, &plan.changes);
                self.load_backups().await;
                let mut s = self.state.lock().unwrap();
                let listed = s.backups.iter().find(|b| b["id"] == backup["id"]).cloned();
                let mut backup = listed.unwrap_or(backup);
                backup["prompt"] = json!(instruction);
                backup["ai"] = json!(ai);
                s.phase = Phase::Applied { backup };
                s.selected.clear();
                s.instruction.clear();
            }
            Err(e) => self.state.lock().unwrap().issue = e,
        }
        self.changed();
    }

    /// Put the notes back. Returns the engine's message when notes changed since, to ask first;
    /// `force` reverts anyway.
    pub async fn revert(&self, id: &str, force: bool) -> Option<String> {
        self.state.lock().unwrap().issue.clear();
        let mut args = vec![
            "reorganize".to_owned(),
            "revert".into(),
            "--id".into(),
            id.into(),
        ];
        if force {
            args.extend(["--force".into(), "true".into()]);
        }
        let paths: Vec<String> = {
            let s = self.state.lock().unwrap();
            s.backups
                .iter()
                .find(|b| b["id"] == id)
                .and_then(|b| b["paths"].as_array())
                .into_iter()
                .flatten()
                .filter_map(|p| p.as_str().map(str::to_owned))
                .collect()
        };
        let result = self.chats().engine(args, None).await;
        let ask = match result {
            Ok(_) => {
                let changes: Vec<Change> = paths
                    .into_iter()
                    .map(|path| Change {
                        path,
                        before: None,
                        after: None,
                    })
                    .collect();
                rewritten(&self.handle, &changes);
                self.load_backups().await;
                let mut s = self.state.lock().unwrap();
                if matches!(&s.phase, Phase::Applied { backup } if backup["id"] == id) {
                    s.phase = Phase::Choosing;
                }
                None
            }
            Err(e) if e.contains("Changed since") => Some(e),
            Err(e) => {
                self.state.lock().unwrap().issue = e;
                None
            }
        };
        self.changed();
        ask
    }

    /// Keep the changes: delete the backup now instead of in a day.
    pub async fn keep(&self, id: &str) {
        let _ = self
            .chats()
            .engine(
                vec![
                    "reorganize".into(),
                    "discard".into(),
                    "--id".into(),
                    id.into(),
                ],
                None,
            )
            .await;
        self.state.lock().unwrap().phase = Phase::Choosing;
        self.load_backups().await;
    }
}

/// Tell the window which notes were rewritten, so it closes one that's open rather than saving
/// over the new version, and reads the vault again.
pub fn rewritten(handle: &AppHandle, changes: &[Change]) {
    let paths: Vec<&str> = changes.iter().map(|c| c.path.as_str()).collect();
    let _ = handle.emit("memories-rewritten", paths);
    let _ = handle.emit("vault-changed", ());
}

// MARK: Commands

#[tauri::command]
pub fn reorganize_view(reorganize: State<'_, Arc<Reorganize>>) -> Value {
    reorganize.view()
}

#[tauri::command]
pub async fn reorganize_prepare(handle: AppHandle) -> Result<Value, String> {
    let reorganize = handle.state::<Arc<Reorganize>>().inner().clone();
    reorganize.prepare().await;
    Ok(reorganize.view())
}

/// Reload the backups (Settings › DreamR lists the dreams that can be reverted).
#[tauri::command]
pub async fn reorganize_backups(handle: AppHandle) -> Result<Value, String> {
    let reorganize = handle.state::<Arc<Reorganize>>().inner().clone();
    reorganize.load_backups().await;
    Ok(reorganize.view())
}

#[tauri::command]
pub fn reorganize_set(reorganize: State<'_, Arc<Reorganize>>, params: Value) {
    reorganize.set(&params);
}

#[tauri::command]
pub fn reorganize_open(reorganize: State<'_, Arc<Reorganize>>, paths: Vec<String>) {
    reorganize.open_with(paths);
}

#[tauri::command]
pub fn reorganize_start(reorganize: State<'_, Arc<Reorganize>>) {
    reorganize.start();
}

#[tauri::command]
pub fn reorganize_cancel(reorganize: State<'_, Arc<Reorganize>>) {
    reorganize.cancel();
}

#[tauri::command]
pub async fn reorganize_apply(handle: AppHandle) -> Result<(), String> {
    let reorganize = handle.state::<Arc<Reorganize>>().inner().clone();
    reorganize.apply().await;
    Ok(())
}

#[tauri::command]
pub async fn reorganize_revert(
    handle: AppHandle,
    id: String,
    force: bool,
) -> Result<Option<String>, String> {
    let reorganize = handle.state::<Arc<Reorganize>>().inner().clone();
    Ok(reorganize.revert(&id, force).await)
}

#[tauri::command]
pub async fn reorganize_keep(handle: AppHandle, id: String) -> Result<(), String> {
    let reorganize = handle.state::<Arc<Reorganize>>().inner().clone();
    reorganize.keep(&id).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(path: &str, raw: &str) -> Note {
        Note {
            path: path.into(),
            raw: raw.into(),
        }
    }

    #[test]
    fn dates_are_recognised() {
        for yes in ["2026", "2026-11", "2026-11-28", "2026_3_1", "2026.11"] {
            assert!(is_date_like(yes), "{yes}");
        }
        for no in [
            "2026-",
            "202",
            "2026-111",
            "2026-11-28-1",
            "notes-2026",
            "x2026",
        ] {
            assert!(!is_date_like(no), "{no}");
        }
    }

    #[test]
    fn the_hash_matches_the_engines() {
        assert_eq!(
            hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn replies_keep_only_allowed_changes() {
        let notes = vec![
            note("profile/core.md", "---\ntitle: Core\n---\nA"),
            note("projects/old.md", "---\ntitle: Old\n---\nB"),
        ];
        let existing: HashSet<String> =
            ["profile/core.md", "projects/old.md", "knowledge/other.md"]
                .iter()
                .map(|s| s.to_string())
                .collect();
        let reply = r##"Here you go:
{"summary": " Merged. ",
 "notes": [
   {"path": "profile/core.md", "content": "---\ntitle: Core\n---\nA and B"},
   {"path": "knowledge/other.md", "content": "overwrite"},
   {"path": "journal/2026-11-28.md", "content": "dated"},
   {"path": "../escape.md", "content": "x"},
   {"path": "knowledge/_hidden.md", "content": "x"},
   {"path": "knowledge/new-topic.md", "content": "# New"},
   {"path": "profile/core.md", "content": "twice"}
 ],
 "delete": ["projects/old.md", "knowledge/other.md"]}
Thanks"##;
        let plan = parse(reply, &notes, &existing).unwrap();
        assert_eq!(plan.summary, "Merged.");
        let paths: Vec<&str> = plan.changes.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "profile/core.md",
                "knowledge/new-topic.md",
                "projects/old.md"
            ]
        );
        assert!(plan.changes[1].before.is_none());
        assert!(plan.changes[2].after.is_none());
        assert_eq!(
            plan.skipped,
            [
                "knowledge/other.md",
                "journal/2026-11-28.md",
                "../escape.md",
                "knowledge/_hidden.md",
                "knowledge/other.md"
            ]
        );
        assert_eq!(
            parse("no json here", &notes, &existing).unwrap_err(),
            FORMAT_FAILURE
        );
    }

    #[test]
    fn unchanged_notes_are_left_out() {
        let notes = vec![note("profile/core.md", "same")];
        let plan = parse(
            r#"{"notes": [{"path": "profile/core.md", "content": "same"}]}"#,
            &notes,
            &HashSet::new(),
        )
        .unwrap();
        assert!(plan.changes.is_empty());
    }

    #[test]
    fn the_apply_input_names_each_base() {
        let plan = Plan {
            changes: vec![
                Change {
                    path: "a/x.md".into(),
                    before: Some("abc".into()),
                    after: None,
                },
                Change {
                    path: "a/y.md".into(),
                    before: None,
                    after: Some("new".into()),
                },
            ],
            ..Default::default()
        };
        let input: Value =
            serde_json::from_str(&apply_input(&plan, "Tidy", "Claude", "dream")).unwrap();
        assert_eq!(input["kind"], "dream");
        assert_eq!(input["changes"][0]["content"], Value::Null);
        assert_eq!(
            input["changes"][0]["base_sha256"],
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(input["changes"][1]["base_sha256"], "absent");
    }

    #[test]
    fn choices_are_saved_as_on_the_mac() {
        let choice: Choice = serde_json::from_str(
            r#"{"member": {"engine": "claude", "model": "sonnet", "effort": "medium", "enabled": true}, "council": false}"#,
        )
        .unwrap();
        assert_eq!(choice.member.engine, Engine::Claude);
        assert_eq!(
            choice.name(&Setup::from_settings(&Default::default())),
            "Claude Sonnet 5.5"
        );
    }
}
