//! A file EditR can't read is left out, hidden from AIs and reported, and everything else works.
mod common;
use common::*;
use serde_json::{Value, json};
use std::fs;

const BROKEN: &str = "---\ntitle: Clinic: visits: 2026\nsensitivity: private\n---\n# Clinic\n\n- Zebra surgery in May.\n";

fn unreadable() -> Vec<String> {
    call("sync", json!({}))["unreadable"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|u| u["path"].as_str().unwrap().to_owned())
        .collect()
}
fn check(result: &Value) -> Option<&Value> {
    result["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "unreadable")
}

#[test]
fn damaged_files_are_left_out_and_reported() {
    let v = Vault::open("", "approval");
    v.write("knowledge/tide.md", "# Tide\n\n- Zebra crossings flood.\n");
    v.write(
        "knowledge/clinic.md",
        "---\ntitle: Clinic\nsensitivity: private\n---\n# Clinic\n\n- Zebra surgery in May.\n",
    );
    reconcile(
        "claude",
        json!([{"topic": "Tide", "claim": "Peaks twice a day.", "category": "knowledge"}]),
    );
    assert!(check(&call("doctor", json!({}))).is_none());

    // A readable note breaks, and files that never were notes turn up.
    v.write("knowledge/clinic.md", BROKEN);
    fs::write(
        v.root.join("knowledge/latin.md"),
        b"# Caf\xe9\n\n- Zebra caf\xe9.\n",
    )
    .unwrap();
    v.write("_inbox/proposals/notes.md", "hello");
    let conflicts = v.read("_inbox/conflicts.md");
    v.write(
        "_inbox/conflicts.md",
        &format!("{conflicts}\n<!-- editr-conflict {{oops -->\n"),
    );
    fs::create_dir_all(v.root.join("_chats")).unwrap();
    fs::write(v.root.join("_chats/x.md"), b"\xff").unwrap();
    let bad = [
        "_chats/x.md",
        "_inbox/conflicts.md",
        "_inbox/proposals/notes.md",
        "knowledge/clinic.md",
        "knowledge/latin.md",
    ];
    assert_eq!(unreadable(), bad);
    // Still known when nothing has changed since.
    assert_eq!(unreadable(), bad);
    assert_eq!(call("sync", json!({}))["proposals"], 1);

    let hits = call("search", json!({"query": "zebra"}));
    assert_eq!(hits.as_array().unwrap().len(), 1, "{hits}");
    let board = call("dashboard", json!({"include_links": "true"}));
    assert_eq!(board["proposals"].as_array().unwrap().len(), 1, "{board}");
    call("chats list", json!({}));
    call("audit", json!({}));
    assert!(!v.read("INDEX.md").contains("clinic"));

    // No client learns of them or can write over them, whatever the note said before.
    let overview = call("overview", json!({"_client": "claude"})).to_string();
    assert!(!overview.contains("linic"), "{overview}");
    for path in ["knowledge/clinic.md", "knowledge/latin.md"] {
        fails("notes read", json!({"path": path, "_client": "claude"}));
        fails(
            "upsert",
            json!({"target_path": path, "content": "# New\n", "source_ai": "claude",
                "reason": "r", "_client": "claude"}),
        );
    }
    let filed = reconcile(
        "claude",
        json!([{"topic": "Clinic", "claim": "Opens at nine on weekdays.", "category": "knowledge"}]),
    );
    assert_eq!(filed["skipped"].as_array().unwrap().len(), 1, "{filed}");
    assert_eq!(v.read("knowledge/clinic.md"), BROKEN);

    let doctor = call("doctor", json!({}));
    let found = check(&doctor).unwrap();
    assert_eq!(found["status"], "warn");
    let detail = found["detail"].as_str().unwrap();
    assert!(
        detail.contains("knowledge/clinic.md") && !detail.contains("visits"),
        "{detail}"
    );

    // Fixed or removed, they're back or gone.
    v.write(
        "knowledge/clinic.md",
        &BROKEN.replace("Clinic: visits: 2026", "Clinic"),
    );
    for path in &bad[..3] {
        fs::remove_file(v.root.join(path)).unwrap();
    }
    v.write("_inbox/conflicts.md", &conflicts);
    fs::write(v.root.join("knowledge/latin.md"), "# Café\n").unwrap();
    assert!(unreadable().is_empty());
    let hits = call("search", json!({"query": "surgery"}));
    assert_eq!(hits.as_array().unwrap().len(), 1, "{hits}");
}

#[test]
fn broken_preferences_dont_stop_the_overview() {
    let v = Vault::open("", "direct");
    v.write("profile/preferences.md", BROKEN);
    call(
        "access set",
        json!({"client": "claude", "level": "private"}),
    );
    for args in [
        json!({}),
        json!({"_client": "claude"}),
        json!({"_client": "codex"}),
    ] {
        assert_eq!(call("overview", args)["preferences"], Value::Null);
    }
}

#[test]
fn restoring_every_note_skips_one_that_was_unreadable_then() {
    let v = Vault::open("", "direct");
    v.write("knowledge/tide.md", "# Tide\n\n- Old.\n");
    v.write("knowledge/clinic.md", BROKEN);
    call("sync", json!({}));
    let then = call("timeline list", json!({}))[0]["commit"].clone();
    v.write("knowledge/tide.md", "# Tide\n\n- New.\n");
    v.write("knowledge/clinic.md", "# Clinic\n\n- Fixed.\n");
    call("sync", json!({}));
    call("timeline revert", json!({"commit": then}));
    assert!(v.read("knowledge/tide.md").contains("Old."));
    assert!(v.read("knowledge/clinic.md").contains("Fixed."));
}
