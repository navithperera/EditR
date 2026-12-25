//! The on-device organizer end to end, with the real engine on a temporary vault and a stand-in
//! for Phi-4-mini that answers from a script: an export is filed into notes, a later change
//! replaces the line it supersedes, a missing model leaves the export in the Inbox, and changes get titles.
use editr_app::local::Brain;
use editr_app::local::organizer::{self, EXTRACTION_INSTRUCTIONS, Organizer, Outcome, Vault};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

fn engine_path() -> PathBuf {
    if let Some(path) = std::env::var_os("EDITR_ENGINE") {
        return PathBuf::from(path);
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    [
        here.join(r"..\..\rust\target\release\editr-engine.exe"),
        here.join(r"binaries\editr-engine-x86_64-pc-windows-msvc.exe"),
        here.join(r"..\..\rust\target\debug\editr-engine.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .expect("Build the engine first: cargo build --release -p editr-engine in rust/")
}

struct Engine {
    path: PathBuf,
    scope: Vec<String>,
}
impl Vault for Engine {
    fn run(&self, args: &[&str], input: Option<&str>) -> Result<Value, String> {
        let mut all: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        all.extend(self.scope.iter().cloned());
        editr_app::engine::run(&self.path, &all, input)
    }
}

/// Answers the organizer's questions the way the model should, from what each prompt holds.
#[derive(Default)]
struct StandIn {
    asked: Mutex<Vec<String>>,
    prompts: Mutex<Vec<String>>,
}

impl Brain for StandIn {
    fn respond(&self, instructions: &str, prompt: &str, schema: &Value) -> Result<Value, String> {
        self.prompts.lock().unwrap().push(prompt.to_owned());
        let fields = schema["properties"].as_object().unwrap();
        // Keys come back sorted, so name the question by its telling key.
        let first = ["verdict", "title", "name", "field"]
            .into_iter()
            .find(|k| fields.contains_key(*k))
            .map(str::to_owned)
            .unwrap_or_else(|| fields.keys().next().unwrap().clone());
        self.asked.lock().unwrap().push(first.clone());
        if instructions == EXTRACTION_INSTRUCTIONS {
            let mut facts = Vec::new();
            for line in prompt.lines().skip(1) {
                let (number, rest) = line.split_once(". ").unwrap();
                let (section, text) = rest
                    .strip_prefix('[')
                    .and_then(|r| r.split_once("] "))
                    .unwrap_or(("", rest));
                let text = text.rsplit(") ").next().unwrap_or(text);
                let fact = |kind: &str, subject: &str, claim: &str, topic: &str| {
                    json!({"itemNumber": number.parse::<usize>().unwrap(), "kind": kind, "subject": subject,
                           "claim": claim, "section": topic, "date": "", "related": []})
                };
                facts.push(match section {
                    "Projects" => {
                        let (name, what) = text.split_once(": ").unwrap();
                        fact(
                            "project",
                            name,
                            &format!("{}.", what.trim_end_matches('.')),
                            "other",
                        )
                    }
                    "People" => fact("person", text.split(' ').next().unwrap(), text, "other"),
                    _ if text.contains("Studies") => fact("profile", "Profile", text, "education"),
                    _ => fact("profile", "Profile", text, "identity"),
                });
            }
            return Ok(json!({ "facts": facts }));
        }
        Ok(match first.as_str() {
            "field" => json!({"field": "work"}),
            "name" => json!({"name": "Tide gauge"}),
            "verdict" => {
                // Leaving a job replaces it; anything else is new.
                let job = prompt
                    .lines()
                    .find(|l| l.contains("Works at Lumen"))
                    .and_then(|l| l.split('.').next())
                    .and_then(|n| n.trim().parse::<i64>().ok());
                match job {
                    Some(n) if prompt.contains("Left Lumen") => {
                        json!({"verdict": "update", "statement": n})
                    }
                    _ => json!({"verdict": "new", "statement": 0}),
                }
            }
            "bEndsA" => json!({"bEndsA": true}),
            "bothTrue" => json!({"bothTrue": true}),
            "title" => json!({"title": "Added memories from ChatGPT."}),
            "assignments" => json!({"assignments": []}),
            _ => json!({"items": []}),
        })
    }
    fn say(&self, _: &str, _: &str, _: usize) -> Result<String, String> {
        Ok("A made-up reply.".into())
    }
}

#[test]
fn an_export_is_filed_updated_titled_or_kept_for_later() {
    let root = tempfile::TempDir::new().unwrap();
    // SAFETY: this test binary has a single test, so nothing else reads the environment.
    unsafe { std::env::set_var("EDITR_SUPPORT_DIR", root.path().join("support")) };
    let path = engine_path();
    let vault_dir = root.path().join("Vault");
    let init = editr_app::engine::run(
        &path,
        &[
            "vault",
            "init",
            "--path",
            vault_dir.to_str().unwrap(),
            "--name",
            "Made-up vault",
        ]
        .map(String::from),
        None,
    )
    .unwrap();
    let id = init["vault"]["id"]
        .as_str()
        .or(init["id"].as_str())
        .unwrap()
        .to_owned();
    let vault = Engine {
        path,
        scope: vec!["--vault-id".into(), id],
    };
    // Notes are saved straight away, so the test can read them.
    vault
        .run(
            &["config", "set", "--key", "write_mode", "--value", "direct"],
            None,
        )
        .unwrap();
    let brain = StandIn::default();
    let cancel = AtomicBool::new(false);
    let organizer = Organizer {
        brain: &brain,
        vault: &vault,
        cancel: &cancel,
        ready: true,
    };
    let progress = Mutex::new(Vec::new());
    let note = |text: &str| progress.lock().unwrap().push(text.to_owned());

    let export = "Memory export from ChatGPT\n\n## Identity\n- Lives in Porto.\n- Works at Lumen Studio.\n- Studies marine biology at Riverside University.\n\n## Projects\n- Tide gauge: built a sensor network for the harbour.\n\n## People\n- Priya is the owner's sister.\n";
    let Outcome::Organized(summary) = organizer.organize(export, None, "", true, &note).unwrap()
    else {
        panic!("not organized");
    };
    assert_eq!(summary.facts, 5, "{summary:?}");
    assert_eq!(summary.new, 5, "{summary:?}");
    assert!(
        summary.text().starts_with("Organized 5 memories: 5 new."),
        "{}",
        summary.text()
    );
    let text = std::fs::read_to_string(vault_dir.join("profile").join("core.md")).unwrap();
    assert!(text.contains("Lives in Porto."), "{text}");
    assert!(
        text.contains("ChatGPT") || text.contains("chatgpt"),
        "the source is kept: {text}"
    );
    let asked = brain.asked.lock().unwrap().clone();
    assert!(
        asked.contains(&"field".to_owned()),
        "project facts get their field: {asked:?}"
    );
    assert!(
        progress
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.starts_with("Reading part 1 of"))
    );

    // A later export: leaving the job replaces it instead of adding a second line.
    let Outcome::Organized(summary) = organizer
        .organize(
            "Memory export from ChatGPT\n\n## Identity\n- Left Lumen Studio to go freelance.\n",
            Some("chatgpt"),
            "",
            true,
            &note,
        )
        .unwrap()
    else {
        panic!("not organized");
    };
    assert_eq!(summary.updated, 1, "{summary:?}");
    let text = std::fs::read_to_string(vault_dir.join("profile").join("core.md")).unwrap();
    assert!(
        text.contains("Left Lumen Studio to go freelance."),
        "{text}"
    );
    let (current, history) = text.split_once("## History").expect("a History section");
    assert!(!current.contains("Works at Lumen Studio."), "{text}");
    assert!(history.contains("Works at Lumen Studio."), "{text}");

    // Passwords and keys are left out before the model reads anything, and are never saved.
    let token = concat!("ghp_", "9aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uV3wX4");
    let outcome = organizer
        .organize(
            &format!(
                "Memory export from ChatGPT\n\n## Identity\n- Grew up in Faro.\n- GitHub token {token}\n"
            ),
            None,
            "",
            true,
            &note,
        )
        .unwrap();
    let Outcome::Organized(summary) = outcome else {
        panic!("not organized");
    };
    assert_eq!((summary.facts, summary.left_out), (1, 1), "{summary:?}");
    assert!(
        summary.text().ends_with("card number was left out."),
        "{}",
        summary.text()
    );
    // Nothing but a secret: nothing to file, and nothing kept.
    let Outcome::Organized(summary) = organizer.organize(token, None, "", true, &note).unwrap()
    else {
        panic!("not organized");
    };
    assert_eq!((summary.facts, summary.left_out), (0, 1), "{summary:?}");
    assert!(
        brain
            .prompts
            .lock()
            .unwrap()
            .iter()
            .all(|p| !p.contains(token))
    );

    // Without the model the export waits in the Inbox, untouched.
    let offline = Organizer {
        ready: false,
        ..organizer
    };
    let Outcome::SavedToInbox(message) = offline
        .organize("- Likes tea.", None, "", true, &note)
        .unwrap()
    else {
        panic!("filed without a model");
    };
    assert!(message.contains("Inbox"), "{message}");
    let dumps = std::fs::read_dir(vault_dir.join("_inbox").join("dumps"))
        .unwrap()
        .count();
    assert_eq!(dumps, 1);

    // A readable title for a change, from its diff.
    let title =
        organizer::title_for_change(&brain, &cancel, "+- Lives in Braga.\n", "organize").unwrap();
    assert_eq!(title.as_deref(), Some("Added memories from ChatGPT"));
}
