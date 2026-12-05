//! Phi-4-mini on this PC, end to end: a free-text reply, a reply held to a JSON schema, and the
//! organizer filing a made-up export into a temporary vault with the real engine. Prints timings
//! and the note it writes. Needs the Phi-4-mini download and a built engine:
//!
//! ```powershell
//! $env:EDITR_SUPPORT_DIR = "$env:TEMP\editr-phi\support"
//! cargo run --example phi_check
//! ```
//!
//! `CHECK_AI=codex` (or `claude`, `gemini`) files the exports with that connected AI instead,
//! as Settings › On-Device AI › File imports with does.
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
    let connected = std::env::var("CHECK_AI")
        .ok()
        .map(connected_ai)
        .transpose()?;
    let phi = local::shared();
    let brain: &dyn Brain = match &connected {
        Some(ai) => ai,
        None => &*phi,
    };
    if connected.is_none() {
        check_phi()?;
    }
    file_exports(brain, &support)
}

/// A connected AI asked as EditR asks it: no tools, no web search, its default model.
fn connected_ai(key: String) -> Result<local::Asked, String> {
    use editr_app::ai::tools;
    let tool = tools::installed_in(&tools::search_dirs())
        .into_iter()
        .find(|t| t.kind.key() == key)
        .ok_or(format!("{key} isn't installed on this PC."))?;
    // Codex's model as the app picks it: its own setting, if this account is offered it.
    let mut setup = editr_app::ai::setup::Setup::from_settings(&Default::default());
    if tool.kind == tools::Kind::Codex {
        setup.catalog.codex = tauri::async_runtime::block_on(tools::codex_models(&tool));
    }
    let model = match tool.kind {
        tools::Kind::Codex => setup.codex_model(&tools::codex_default_model()),
        _ => String::new(),
    };
    println!("Filing with {key} {model} ({})", tool.path.display());
    Ok(local::Asked::new(key, move |prompt: String| {
        let options = tools::Ask {
            model: model.clone(),
            effort: "medium".into(),
            seconds: 300,
            ..Default::default()
        };
        tauri::async_runtime::block_on(tools::ask(&tool, &prompt, &options))
    }))
}

/// Phi-4-mini's cards, a reply, a reply with it loaded and one held to a schema.
fn check_phi() -> Result<(), String> {
    if !local::available() {
        return Err(local::unavailable());
    }
    let cards = local::gpu::adapters();
    for card in &cards {
        println!(
            "Card {}: {} ({:.1} GB of its own{})",
            card.luid,
            card.name,
            card.memory as f64 / 1e9,
            if card.discrete { ", separate" } else { "" }
        );
    }
    // PHI_ON=cpu, or a card's LUID, to compare; the fastest card otherwise.
    let choice = local::gpu::Choice::from_setting(std::env::var("PHI_ON").ok().as_deref());
    let brain = local::shared();
    brain.choose(choice.clone());
    let card = choice.card(&cards);
    println!(
        "Running on {}",
        card.map_or("the processor", |c| c.name.as_str())
    );

    let started = Instant::now();
    let hello = brain.say(
        "You are a concise assistant.",
        "In one sentence, what is a memory vault?",
        60,
    )?;
    println!("Loaded and replied in {:?}: {hello}", started.elapsed());
    match brain.running_on() {
        Some(Some(luid)) if card.is_some_and(|c| c.luid == luid) => {}
        Some(Some(luid)) => println!("Loaded on another card than chosen: {luid}"),
        Some(None) if card.is_some() => println!("DirectML failed, so the processor runs it"),
        _ => {}
    }

    let started = Instant::now();
    let again = brain.say(
        "You are a concise assistant.",
        "Name three colours, comma separated.",
        20,
    )?;
    println!(
        "Loaded already, replied in {:?}: {again}",
        started.elapsed()
    );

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
    Ok(())
}

/// The made-up exports filed into a temporary vault with the real engine.
fn file_exports(brain: &dyn Brain, support: &std::ffi::OsStr) -> Result<(), String> {
    let engine = [
        r"..\..\rust\target\release\editr-engine.exe",
        r"binaries\editr-engine-x86_64-pc-windows-msvc.exe",
    ]
    .iter()
    .map(|p| Path::new(env!("CARGO_MANIFEST_DIR")).join(p))
    .find(|p| p.is_file())
    .ok_or("Build the engine first.")?;
    // A vault may not sit inside the support folder.
    let vault_dir = PathBuf::from(support)
        .parent()
        .ok_or("EDITR_SUPPORT_DIR needs a parent folder.")?
        .join("PhiVault");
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
        brain,
        vault: &vault,
        cancel: &cancel,
        ready: true,
    };
    let export = "Memory export from ChatGPT\n\n## Profile\n- Lives in Porto.\n- Works at Lumen Studio as a product designer.\n- Studies Japanese on weekends.\n\n## Preferences & standing instructions\n- Prefers short answers with bullet points.\n\n## Projects\n- Tide gauge: a sensor network measuring the harbour's water level.\n\n## People\n- Priya is Sam's sister and lives in Lisbon.\n";
    // PHI_ROUNDS=2 files only the second export.
    let rounds = std::env::var("PHI_ROUNDS").unwrap_or_else(|_| "12".into());
    for (round, text) in [
        (1, export),
        (
            2,
            "Memory export from ChatGPT\n\n## Profile\n- Left Lumen Studio in November 2026 to go freelance.\n",
        ),
    ] {
        if !rounds.contains(&round.to_string()) {
            continue;
        }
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
