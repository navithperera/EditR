//! Bringing memories over from another Mac: adding what this Mac lacks, or replacing them all,
//! always after a preview, with review or a backup.
mod common;
use common::*;
use editr_engine::transfer::merge;
use serde_json::{Value, json};

fn content(notes: Value) -> String {
    json!({"source": "Studio Mac", "notes": notes}).to_string()
}

#[test]
fn merge_adds_only_missing_statements_under_their_headings() {
    let local = "---\ntitle: Sourdough\n---\n# Sourdough\n\n## Overview\n\n- Feeds the starter on Sundays. _(chatgpt)_\n\n## Related\n\n- [[baking]]\n";
    let incoming = "---\ntitle: Sourdough\n---\n# Sourdough\n\n## Overview\n\n- feeds the starter on sundays. _(claude)_\n- Uses rye flour. _(claude · learned 2026-01)_\n\n## Tools\n\n### Ovens\n\n- Bakes in a Dutch oven. _(user)_\n";
    let (text, added) = merge(local, incoming);
    assert_eq!(added, 2, "{text}");
    let overview = text
        .split("## Overview")
        .nth(1)
        .unwrap()
        .split("## ")
        .next()
        .unwrap();
    assert!(overview.contains("- Feeds the starter on Sundays. _(chatgpt)_\n- Uses rye flour. _(claude · learned 2026-01)_"), "{text}");
    assert_eq!(
        text.matches("starter").count(),
        1,
        "the same statement in other words' case is skipped: {text}"
    );
    let tools = text.find("## Tools").expect("new section");
    assert!(
        tools < text.find("## Related").unwrap(),
        "new sections go before Related: {text}"
    );
    assert!(
        text.contains("### Ovens\n\n- Bakes in a Dutch oven. _(user)_"),
        "{text}"
    );
    assert_eq!(merge(&text, incoming).1, 0, "merging again adds nothing");
}

#[test]
fn adding_needs_the_preview_and_waits_for_review() {
    let v = Vault::open("search", "direct");
    let before = v.read("knowledge/health.md");
    let notes = content(json!([
        {"path": "knowledge/sourdough.md", "raw": "---\ntitle: Sourdough\n---\n# Sourdough\n\n- Uses rye flour. _(claude)_\n"},
        {"path": "knowledge/health.md", "raw": format!("{before}- Walks every morning. _(user)_\n")},
    ]));
    let preview = call("transfer preview-import", json!({"content": notes}));
    assert_eq!(
        preview["new_notes"],
        json!(["knowledge/sourdough.md"]),
        "{preview}"
    );
    assert_eq!(preview["statements"], 1, "{preview}");
    // Without the preview's confirmation, or with a stale one, nothing happens.
    assert!(
        fails("transfer import", json!({"content": notes, "review": true}))
            .contains("Confirm the preview")
    );
    assert!(
        fails(
            "transfer import",
            json!({"content": notes, "review": true, "confirm": "stale"})
        )
        .contains("changed since the preview")
    );
    let done = call(
        "transfer import",
        json!({"content": notes, "review": true, "confirm": preview["fingerprint"]}),
    );
    assert_eq!(done["proposals"], 2, "{done}");
    assert!(
        !v.root.join("knowledge/sourdough.md").exists(),
        "added before review"
    );
    assert_eq!(
        v.read("knowledge/health.md"),
        before,
        "changed before review"
    );
    let queue = call("proposals list", json!({})).to_string();
    assert!(
        queue.contains("mac-studio-mac") || queue.contains("Studio Mac"),
        "{queue}"
    );
}

#[test]
fn adding_directly_keeps_a_backup_that_reverts() {
    let v = Vault::open("search", "direct");
    let before = v.read("knowledge/health.md");
    let notes = content(json!([
        {"path": "knowledge/sourdough.md", "raw": "---\ntitle: Sourdough\n---\n# Sourdough\n\n- Uses rye flour. _(claude)_\n"},
        {"path": "knowledge/health.md", "raw": format!("{before}- Walks every morning. _(user)_\n")},
    ]));
    let preview = call("transfer preview-import", json!({"content": notes}));
    let done = call(
        "transfer import",
        json!({"content": notes, "confirm": preview["fingerprint"]}),
    );
    assert!(v.read("knowledge/sourdough.md").contains("rye flour"));
    assert!(
        v.read("knowledge/health.md")
            .contains("Walks every morning")
    );
    let id = done["backup"]["id"].as_str().unwrap().to_owned();
    let list = call("reorganize list", json!({}));
    assert!(list.to_string().contains("\"kind\":\"import\""), "{list}");
    call("reorganize revert", json!({"id": id}));
    assert!(!v.root.join("knowledge/sourdough.md").exists());
    assert_eq!(v.read("knowledge/health.md"), before);
}

#[test]
fn replacing_takes_everything_from_the_other_mac_and_reverts() {
    let v = Vault::open("search", "direct");
    let core = v.read("profile/core.md");
    let health = v.read("knowledge/health.md");
    let notes = content(json!([
        {"path": "profile/core.md", "raw": "---\ntitle: Core profile\n---\n# Core profile\n\n## Identity\n\n- Lives by a lake. _(user)_\n"},
        {"path": "knowledge/sourdough.md", "raw": "---\ntitle: Sourdough\n---\n# Sourdough\n\n- Uses rye flour. _(claude)_\n"},
    ]));
    let preview = call("transfer preview-replace", json!({"content": notes}));
    let removed = preview["removed"].to_string();
    assert!(
        removed.contains("knowledge/health.md") && removed.contains("projects/case-competition.md"),
        "{preview}"
    );
    assert!(fails("transfer replace", json!({"content": notes})).contains("Confirm the preview"));
    let done = call(
        "transfer replace",
        json!({"content": notes, "confirm": preview["fingerprint"]}),
    );
    assert!(v.read("profile/core.md").contains("Lives by a lake"));
    assert!(
        !v.root.join("knowledge/health.md").exists(),
        "notes only here are removed"
    );
    assert!(v.root.join("knowledge/sourdough.md").exists());
    let list = call("reorganize list", json!({}));
    assert!(list.to_string().contains("\"kind\":\"replace\""), "{list}");
    call("reorganize revert", json!({"id": done["backup"]["id"]}));
    assert_eq!(v.read("profile/core.md"), core);
    assert_eq!(v.read("knowledge/health.md"), health);
    assert!(!v.root.join("knowledge/sourdough.md").exists());
}
