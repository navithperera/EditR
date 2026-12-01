//! Reorganizing notes with an AI keeps a backup that undoes it for one day.
mod common;
use common::{Vault, call};
use editr_core::storage::hash;
use serde_json::json;
use std::fs;

const ALEX: &str =
    "---\ntitle: Alex\ntype: profile\n---\n# Alex\n\n- Works at Lumen Studio.\n- Likes tea.\n";
const TEA: &str = "---\ntitle: Tea\ntype: knowledge\n---\n# Tea\n\n- Alex likes green tea.\n";

#[test]
fn reorganize_applies_reverts_and_expires() {
    let v = Vault::open("", "direct");
    v.write("profile/alex.md", ALEX);
    v.write("knowledge/tea.md", TEA);
    call("sync", json!({}));

    // Merge Tea into Alex, delete Tea, and add a new note whose body has no frontmatter.
    let applied = call(
        "reorganize apply",
        json!({"content": json!({
            "prompt": "Merge tea into Alex", "ai": "Claude Sonnet",
            "changes": [
                {"path": "profile/alex.md", "base_sha256": hash(ALEX.as_bytes()),
                 "content": "# Alex\n\n## Work\n- Works at Lumen Studio.\n\n## Likes\n- Green tea.\n"},
                {"path": "knowledge/tea.md", "base_sha256": hash(TEA.as_bytes()), "content": null},
                {"path": "knowledge/drinks.md", "base_sha256": "absent", "content": "# Drinks\n\n- Green tea.\n"},
            ]}).to_string()}),
    );
    let id = applied["id"].as_str().unwrap().to_owned();
    assert_eq!(applied["paths"].as_array().unwrap().len(), 3);
    let alex = v.read("profile/alex.md");
    assert!(alex.starts_with("---\n") && alex.contains("title: Alex") && alex.contains("## Likes"));
    assert!(v.read("knowledge/tea.md").is_empty());
    assert!(v.read("knowledge/drinks.md").contains("title: Drinks"));
    // The backup is outside the memory folder.
    assert!(
        !fs::read_dir(&v.root)
            .unwrap()
            .any(|e| e.unwrap().file_name() == "reorganize")
    );
    let list = call("reorganize list", json!({}));
    assert_eq!(list[0]["id"], id.as_str());
    assert_eq!(list[0]["ai"], "Claude Sonnet");

    // A note edited after applying blocks revert until forced.
    v.write(
        "knowledge/drinks.md",
        "---\ntitle: Drinks\n---\n# Drinks\n\n- Coffee too.\n",
    );
    let refused = editr_engine::commands::run("reorganize revert", &json!({"id": id})).unwrap_err();
    assert!(format!("{refused:#}").contains("knowledge/drinks.md"));
    let reverted = call("reorganize revert", json!({"id": id, "force": true}));
    assert_eq!(reverted["reverted"], 3);
    assert_eq!(v.read("profile/alex.md"), ALEX);
    assert_eq!(v.read("knowledge/tea.md"), TEA);
    assert!(v.read("knowledge/drinks.md").is_empty());
    assert!(
        call("reorganize list", json!({}))
            .as_array()
            .unwrap()
            .is_empty()
    );

    // A stale base is refused, and nothing is written.
    let stale = editr_engine::commands::run(
        "reorganize apply",
        &json!({"content": json!({"changes": [
            {"path": "profile/alex.md", "base_sha256": "0", "content": "# Alex\n"}]}).to_string()}),
    )
    .unwrap_err();
    assert!(format!("{stale:#}").contains("changed after"));
    assert_eq!(v.read("profile/alex.md"), ALEX);

    // Paths outside the memory folders are refused.
    assert!(editr_engine::commands::run(
        "reorganize apply",
        &json!({"content": json!({"changes": [{"path": "_chats/x.md", "content": "# X\n"}]}).to_string()}),
    )
    .is_err());

    // Backups are deleted after a day.
    let applied = call(
        "reorganize apply",
        json!({"content": json!({"changes": [
            {"path": "knowledge/tea.md", "content": "# Tea\n\n- Green tea.\n"}]}).to_string()}),
    );
    let id = applied["id"].as_str().unwrap();
    let support = v.root.parent().unwrap().join("Support/VaultData");
    let vault_dir = fs::read_dir(&support)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let file = vault_dir.join("reorganize").join(format!("{id}.json"));
    let mut backup: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    backup["created"] = json!((chrono::Utc::now() - chrono::Duration::hours(25)).to_rfc3339());
    fs::write(&file, backup.to_string()).unwrap();
    assert!(
        call("reorganize list", json!({}))
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(!file.exists());
    assert!(v.read("knowledge/tea.md").contains("Green tea"));

    // A dream's backup is kept for a week, not a day.
    let dream = call(
        "reorganize apply",
        json!({"content": json!({"kind": "dream", "ai": "Claude Sonnet", "changes": [
            {"path": "knowledge/tea.md", "content": "# Tea\n\n- Green tea, mornings.\n"}]}).to_string()}),
    );
    assert_eq!(dream["kind"], "dream");
    let id = dream["id"].as_str().unwrap();
    let file = vault_dir.join("reorganize").join(format!("{id}.json"));
    let mut backup: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    backup["created"] = json!((chrono::Utc::now() - chrono::Duration::hours(25)).to_rfc3339());
    fs::write(&file, backup.to_string()).unwrap();
    let list = call("reorganize list", json!({}));
    assert_eq!(list[0]["kind"], "dream");
    backup["created"] =
        json!((chrono::Utc::now() - chrono::Duration::hours(24 * 7 + 1)).to_rfc3339());
    fs::write(&file, backup.to_string()).unwrap();
    assert!(
        call("reorganize list", json!({}))
            .as_array()
            .unwrap()
            .is_empty()
    );
}
