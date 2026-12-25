//! What a client with normal access can't reach, however the note's file was written.
mod common;
use common::*;
use serde_json::json;

#[test]
fn a_private_note_stays_hidden_behind_a_byte_order_mark_or_an_unknown_level() {
    let v = Vault::open("", "direct");
    v.write(
        "knowledge/marked.md",
        "\u{feff}---\ntitle: Marked\nsensitivity: private\n---\n# Marked\n\n- Zebra surgery in May.\n",
    );
    v.write(
        "knowledge/unknown.md",
        "---\ntitle: Unknown\nsensitivity: confidential\n---\n# Unknown\n\n- Zebra payment in June.\n",
    );
    let client = "claude";
    let hits = call("search", json!({"query": "zebra", "_client": client}));
    assert_eq!(hits, json!([]));
    for path in ["knowledge/marked.md", "knowledge/unknown.md"] {
        fails("notes read", json!({"path": path, "_client": client}));
    }
    let overview = call("overview", json!({"_client": client})).to_string();
    assert!(
        !overview.contains("Zebra") && !overview.contains("Marked"),
        "{overview}"
    );

    // The owner still finds both, and the frontmatter isn't read as statements.
    let hits = call("search", json!({"query": "zebra"}));
    assert_eq!(hits.as_array().unwrap().len(), 2, "{hits}");
    let hits = call("search", json!({"query": "sensitivity"}));
    assert_eq!(hits, json!([]));
}
