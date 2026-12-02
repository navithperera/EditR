//! What a paired phone may do through the EditR app. The app runs the engine for a phone with
//! `_client` set to `device:<id>` and, for a phone set to Suggest, `review` set to true.
mod common;
use common::*;
use serde_json::json;

/// In Direct mode, a phone's suggestions still wait in the Review Queue.
#[test]
fn phone_suggestions_wait_for_review_in_direct_mode() {
    let v = Vault::open("search", "direct");
    let result = call(
        "reconcile",
        json!({"source_ai": "phone", "review": "true", "_client": "device:test-phone", "facts": [
            {"category": "knowledge", "topic": "Sourdough", "claim": "Feeds the starter every Sunday."},
        ]}),
    );
    assert!(
        !v.root.join("knowledge/sourdough.md").exists(),
        "a phone's suggestion was written directly: {result}"
    );
    let pending = call("proposals list", json!({}));
    let staged = pending.as_array().expect("proposals").iter().any(|p| {
        p["target_path"] == "knowledge/sourdough.md" && p["source_ai"].as_str() == Some("phone")
    });
    assert!(staged, "{pending}");

    // Editing a note follows the same rule.
    let path = "knowledge/health.md";
    let before = v.read(path);
    let edited = before.replace("# ", "# Edited ");
    call(
        "upsert",
        json!({"target_path": path, "content": edited, "source_ai": "phone", "reason": "Edited on phone",
               "review": "true", "_client": "device:test-phone"}),
    );
    assert_eq!(v.read(path), before, "the note changed before review");
}

/// Without `review`, the owner's write mode decides, as for AIs.
#[test]
fn write_mode_still_applies_without_review() {
    let v = Vault::open("search", "direct");
    call(
        "reconcile",
        // As the app passes them on the command line: JSON text.
        json!({"source_ai": "phone", "_client": "device:test-phone",
               "facts": r#"[{"category": "knowledge", "topic": "Sourdough", "claim": "Feeds the starter every Sunday."}]"#}),
    );
    assert!(
        v.read("knowledge/sourdough.md")
            .contains("Feeds the starter")
    );
}

/// A phone sees only what its access level allows, like any connected AI.
#[test]
fn phone_reads_follow_its_access_level() {
    let v = Vault::open("search", "direct");
    v.write(
        "knowledge/diary.md",
        "---\ntitle: Diary\nsensitivity: private\n---\n# Diary\n\n- A private thought. _(user)_\n",
    );
    call("sync", json!({}));
    call(
        "access set",
        json!({"client": "device:test-phone", "level": "personal"}),
    );
    let listed = call("notes list", json!({"_client": "device:test-phone"}));
    assert!(
        !listed.to_string().contains("knowledge/diary.md"),
        "{listed}"
    );
    let refused = fails(
        "notes read",
        json!({"path": "knowledge/diary.md", "_client": "device:test-phone"}),
    );
    assert!(refused.contains("missing"), "{refused}");
    let hits = call(
        "search",
        json!({"query": "private thought", "_client": "device:test-phone"}),
    );
    assert!(!hits.to_string().contains("private thought"), "{hits}");
}

/// The phone's Atlas gets links and sections only for notes it may see.
#[test]
fn phone_atlas_hides_links_and_sections_of_hidden_notes() {
    let v = Vault::open("search", "direct");
    v.write(
        "knowledge/diary.md",
        "---\ntitle: Diary\nsensitivity: private\n---\n# Diary\n\n## Thoughts\n\n- A private thought. _(user)_\n\nSee [[health]].\n",
    );
    call("sync", json!({}));
    call(
        "access set",
        json!({"client": "device:test-phone", "level": "personal"}),
    );
    let owner = call("atlas links", json!({}));
    assert!(owner.to_string().contains("knowledge/diary.md"), "{owner}");
    let phone = call("atlas links", json!({"_client": "device:test-phone"}));
    assert!(!phone.to_string().contains("diary"), "{phone}");
    let sections = call("atlas sections", json!({"_client": "device:test-phone"}));
    assert!(!sections.to_string().contains("diary"), "{sections}");
    assert!(
        call("atlas sections", json!({}))
            .to_string()
            .contains("knowledge/diary.md")
    );
}

/// A phone's batched reads and one-run snapshot follow its access level like each command alone.
#[test]
fn batched_reads_and_snapshot_hide_what_the_phone_cant_see() {
    let v = Vault::open("search", "direct");
    v.write(
        "knowledge/diary.md",
        "---\ntitle: Diary\nsensitivity: private\n---\n# Diary\n\n## Thoughts\n\n- A private thought. _(user)_\n\nSee [[health]].\n",
    );
    call("sync", json!({}));
    call(
        "access set",
        json!({"client": "device:test-phone", "level": "personal"}),
    );
    let many = call(
        "notes read-many",
        json!({"paths": r#"["knowledge/health.md", "knowledge/diary.md", "knowledge/missing.md"]"#,
               "_client": "device:test-phone"}),
    );
    let read = many.as_array().expect("a list of notes");
    assert_eq!(read.len(), 1, "{many}");
    assert_eq!(read[0]["path"], "knowledge/health.md");
    assert_eq!(
        read[0]["raw"],
        call(
            "notes read",
            json!({"path": "knowledge/health.md", "_client": "device:test-phone"})
        )["raw"]
    );
    let snapshot = call("snapshot", json!({"_client": "device:test-phone"}));
    for part in ["notes", "map", "links", "sections"] {
        assert!(snapshot.get(part).is_some(), "{part} missing: {snapshot}");
    }
    assert!(!snapshot.to_string().contains("diary"), "{snapshot}");
    assert!(
        snapshot["notes"]
            .to_string()
            .contains("knowledge/health.md")
    );
    let owner = call("snapshot", json!({}));
    assert!(owner["links"].to_string().contains("knowledge/diary.md"));
}

/// Another Mac can lower what a request sees to an AI's level, never raise it.
#[test]
fn a_cap_lowers_a_clients_level_and_never_raises_it() {
    let v = Vault::open("search", "direct");
    v.write(
        "knowledge/family.md",
        "---\ntitle: Family\n---\n# Family\n\n- Sister lives in Galway. _(user · personal)_\n- Likes tea. _(user)_\n",
    );
    call("sync", json!({}));
    call(
        "access set",
        json!({"client": "device:mac", "level": "personal"}),
    );
    let full = call(
        "notes read",
        json!({"path": "knowledge/family.md", "_client": "device:mac"}),
    );
    assert!(full["raw"].as_str().unwrap().contains("Galway"));
    let capped = call(
        "notes read",
        json!({"path": "knowledge/family.md", "_client": "device:mac", "_cap": "normal"}),
    );
    assert!(
        !capped["raw"].as_str().unwrap().contains("Galway"),
        "{capped}"
    );
    assert!(capped["raw"].as_str().unwrap().contains("Likes tea"));
    v.write(
        "knowledge/diary.md",
        "---\ntitle: Diary\nsensitivity: private\n---\n# Diary\n\n- A private thought. _(user)_\n",
    );
    call("sync", json!({}));
    let raised = call(
        "notes list",
        json!({"_client": "device:mac", "_cap": "private"}),
    );
    assert!(
        !raised.to_string().contains("diary"),
        "a cap can't raise the level: {raised}"
    );
}
