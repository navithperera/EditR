//! Reorganize with AI and DreamR end to end: a made-up memory folder in a temporary support
//! folder, the stand-in Claude Code (examples/fake_ai.rs) proposing changes, and the real engine
//! applying them with a backup and reverting them.
mod common;

use common::{engine_path, stand_ins};
use editr_app::ai::dreamr;
use editr_app::ai::reorganize::{self, Note};
use editr_app::ai::tools::{self, Ask, Kind};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;

fn engine(path: &Path, args: &[&str], input: Option<&str>) -> Result<Value, String> {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    editr_app::engine::run(path, &args, input)
}

fn raw(exe: &Path, vault: &str, path: &str) -> Option<String> {
    engine(
        exe,
        &["note", "snapshot", "--path", path, "--vault-id", vault],
        None,
    )
    .unwrap()["raw"]
        .as_str()
        .map(str::to_owned)
}

#[tokio::test]
async fn an_ai_reorganizes_and_the_owner_reverts() {
    let root = tempfile::tempdir().unwrap();
    // SAFETY: this test binary has a single test, so nothing else reads the environment.
    unsafe { std::env::set_var("EDITR_SUPPORT_DIR", root.path().join("support")) };
    let exe = engine_path();
    let folder = root.path().join("Vault");
    let init = engine(
        &exe,
        &[
            "vault",
            "init",
            "--path",
            folder.to_str().unwrap(),
            "--name",
            "Made-up vault",
        ],
        None,
    )
    .unwrap();
    let vault = init["vault"]["id"]
        .as_str()
        .or(init["id"].as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            engine(&exe, &["config", "get"], None).unwrap()["active_vault_id"]
                .as_str()
                .unwrap()
                .to_owned()
        });
    for (path, title, body) in [
        (
            "knowledge/kettles.md",
            "Kettles",
            "- Blue kettles boil quietly.
",
        ),
        (
            "knowledge/teapots.md",
            "Teapots",
            "- Teapots like warm water.
",
        ),
        (
            "knowledge/diary.md",
            "Diary",
            "- A secret _(chatgpt · learned 2026-03 · private)_
",
        ),
    ] {
        let note = format!(
            "---
title: {title}
type: knowledge
---
{body}"
        );
        engine(
            &exe,
            &[
                "notes",
                "write",
                "--path",
                path,
                "--content-stdin",
                "--vault-id",
                &vault,
            ],
            Some(&note),
        )
        .unwrap();
    }

    // Reorganize the two chosen notes with the stand-in Claude Code.
    let (_apps, found) = stand_ins();
    let claude = found.iter().find(|t| t.kind == Kind::Claude).unwrap();
    let notes: Vec<Note> = ["knowledge/kettles.md", "knowledge/teapots.md"]
        .iter()
        .map(|p| Note {
            path: p.to_string(),
            raw: raw(&exe, &vault, p).unwrap(),
        })
        .collect();
    let prompt = reorganize::prompt("Merge the kitchen notes", &notes);
    let reply = tools::ask(claude, &prompt, &Ask::default()).await.unwrap();
    let existing: HashSet<String> = engine(&exe, &["notes", "list", "--vault-id", &vault], None)
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["path"].as_str().unwrap().to_owned())
        .collect();
    // The new folder's profile notes, and the three made up here.
    assert_eq!(existing.len(), 5);
    let plan = reorganize::parse(&reply, &notes, &existing).unwrap();
    assert_eq!(plan.summary, "Claude tidied knowledge/kettles.md.");
    assert_eq!(plan.changes.len(), 1);
    let input = reorganize::apply_input(
        &plan,
        "Merge the kitchen notes",
        "Claude Sonnet",
        "reorganize",
    );
    let applied = engine(
        &exe,
        &[
            "reorganize",
            "apply",
            "--content-stdin",
            "--vault-id",
            &vault,
        ],
        Some(&input),
    )
    .unwrap();
    let after = raw(&exe, &vault, "knowledge/kettles.md").unwrap();
    assert!(after.contains("- Tidied by Claude."));
    assert!(after.contains("Blue kettles boil quietly."));

    // A note changed after the AI saw it isn't overwritten.
    let stale = reorganize::apply_input(&plan, "Again", "Claude", "reorganize");
    let refused = engine(
        &exe,
        &[
            "reorganize",
            "apply",
            "--content-stdin",
            "--vault-id",
            &vault,
        ],
        Some(&stale),
    )
    .unwrap_err();
    assert!(refused.contains("changed after it was sent"), "{refused}");

    // The backup is listed, and reverting puts the note back.
    let list = engine(&exe, &["reorganize", "list", "--vault-id", &vault], None).unwrap();
    assert_eq!(list[0]["id"], applied["id"]);
    assert_eq!(list[0]["prompt"], "Merge the kitchen notes");
    let id = applied["id"].as_str().unwrap();
    engine(
        &exe,
        &["reorganize", "revert", "--id", id, "--vault-id", &vault],
        None,
    )
    .unwrap();
    assert_eq!(
        raw(&exe, &vault, "knowledge/kettles.md").unwrap(),
        notes[0].raw
    );

    // DreamR: the private note stays home; the rest goes in one batch.
    let all: Vec<Note> = existing
        .iter()
        .map(|p| Note {
            path: p.clone(),
            raw: raw(&exe, &vault, p).unwrap(),
        })
        .filter(|n| !dreamr::is_private(&n.raw))
        .collect();
    assert_eq!(all.len(), 4);
    let index = dreamr::index(&all);
    let batches = dreamr::batches(&all, 90_000);
    assert_eq!(batches.len(), 1);
    let reply = tools::ask(
        claude,
        &dreamr::prompt(&index, &batches[0]),
        &Ask::default(),
    )
    .await
    .unwrap();
    let plan = reorganize::parse(&reply, &batches[0], &existing).unwrap();
    let input = reorganize::apply_input(&plan, "DreamR", "Claude Sonnet", "dream");
    let applied = engine(
        &exe,
        &[
            "reorganize",
            "apply",
            "--content-stdin",
            "--vault-id",
            &vault,
        ],
        Some(&input),
    )
    .unwrap();
    assert_eq!(applied["kind"], "dream");
    assert!(!plan.changes[0].path.contains("diary"));
}
