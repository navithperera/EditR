//! Phi-4-mini on this PC, end to end: a free-text reply, a reply held to a JSON schema, and the
//! organizer filing a made-up export into a temporary vault with the real engine. Prints timings
//! and the note it writes. Needs the Phi-4-mini download and a built engine:
//!
//! ```powershell
//! $env:EDITR_SUPPORT_DIR = "$env:TEMP\editr-phi\support"
//! cargo run --example phi_check
//! ```
use editr_app::local::organizer::{Organizer, Outcome, Vault};
use editr_app::local::{self, Brain};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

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

fn main() -> Result<(), String> {
    let support = std::env::var_os("EDITR_SUPPORT_DIR")
        .ok_or("Set EDITR_SUPPORT_DIR to a temporary folder first.")?;
    if !local::available() {
        return Err(local::unavailable());
    }
    let brain = local::shared();

    let started = Instant::now();
    let hello = brain.say(
        "You are a concise assistant.",
        "In one sentence, what is a memory vault?",
        60,
    )?;
    println!("Loaded and replied in {:?}: {hello}", started.elapsed());

    let started = Instant::now();
    let schema = json!({
        "type": "object",
        "properties": {
            "city": {"type": "string", "description": "The city the person lives in"},
            "moved": {"type": "boolean", "description": "Whether they moved recently"}
        },
        "required": ["city", "moved"],
        "additionalProperties": false
    });
    let answer = brain.respond(
        "Read the note and answer about the person in it.",
        "Note: Sam moved from Leeds to Porto last spring and loves the river.",
        &schema,
    )?;
    println!("JSON in {:?}: {answer}", started.elapsed());

    let engine = [
        r"..\..\rust\target\release\editr-engine.exe",
        r"binaries\editr-engine-x86_64-pc-windows-msvc.exe",
    ]
    .iter()
    .map(|p| Path::new(env!("CARGO_MANIFEST_DIR")).join(p))
    .find(|p| p.is_file())
    .ok_or("Build the engine first.")?;
    let vault_dir = PathBuf::from(support).join("PhiVault");
    let _ = std::fs::remove_dir_all(&vault_dir);
    let init = editr_app::engine::run(
        &engine,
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
    )?;
    let id = init["vault"]["id"]
        .as_str()
        .or(init["id"].as_str())
        .unwrap()
        .to_owned();
    let vault = Engine {
        path: engine,
        scope: vec!["--vault-id".into(), id],
    };
    vault.run(
        &["config", "set", "--key", "write_mode", "--value", "direct"],
        None,
    )?;
    let cancel = AtomicBool::new(false);
    let organizer = Organizer {
        brain: &*brain as &dyn Brain,
        vault: &vault,
        cancel: &cancel,
        ready: true,
    };
    let export = "Memory export from ChatGPT\n\n## Profile\n- Lives in Porto.\n- Works at Lumen Studio as a product designer.\n- Studies Japanese on weekends.\n\n## Preferences & standing instructions\n- Prefers short answers with bullet points.\n\n## Projects\n- Tide gauge: a sensor network measuring the harbour's water level.\n\n## People\n- Priya is Sam's sister and lives in Lisbon.\n";
    for (round, text) in [
        (1, export),
        (
            2,
            "Memory export from ChatGPT\n\n## Profile\n- Left Lumen Studio in November 2026 to go freelance.\n",
        ),
    ] {
        let started = Instant::now();
        let outcome =
            organizer.organize(text, Some("chatgpt"), "", true, &|p| println!("  {p}"))?;
        match outcome {
            Outcome::Organized(summary) => {
                println!(
                    "Export {round} in {:?}: {}",
                    started.elapsed(),
                    summary.text()
                )
            }
            Outcome::SavedToInbox(message) => println!("Export {round}: {message}"),
        }
    }
    for note in ["profile/core.md", "profile/preferences.md"] {
        if let Ok(text) = std::fs::read_to_string(vault_dir.join(note)) {
            println!("\n--- {note}\n{text}");
        }
    }
    let projects = vault_dir.join("projects");
    for entry in std::fs::read_dir(&projects).into_iter().flatten().flatten() {
        println!(
            "\n--- {}\n{}",
            entry.path().display(),
            std::fs::read_to_string(entry.path()).unwrap_or_default()
        );
    }
    Ok(())
}
