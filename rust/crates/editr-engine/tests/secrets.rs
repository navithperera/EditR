//! Passwords, keys and card numbers never reach memories from an import or an AI, while the
//! owner's own edits and ordinary facts go through.
mod common;
use common::*;
use serde_json::json;

#[test]
fn imports_and_ais_leave_secrets_out() {
    let v = Vault::open("", "direct");

    // An import: the secret fact is held back, the rest is filed.
    let result = call(
        "organize apply",
        json!({"content": json!({"source_ai": "chatgpt", "facts": [
            {"kind": "knowledge", "subject": "Cooking", "claim": "Bakes sourdough on Sundays."},
            {"kind": "knowledge", "subject": "Cooking", "claim": "The bakery login password: Kn3ad!ng2026"},
            {"kind": "knowledge", "subject": "Cooking", "claim": "Pays for flour by card.",
             "source_item": "Pays for flour with card 4111 1111 1111 1111."},
        ]}).to_string()}),
    );
    assert_eq!(result["held_secrets"], 2, "{result}");
    let note = v.read("knowledge/cooking.md");
    assert!(note.contains("Bakes sourdough"), "{note}");
    assert!(
        !note.contains("Kn3ad") && !note.contains("flour by card"),
        "{note}"
    );

    // The same through reconcile_memory_dump.
    let result = call(
        "reconcile",
        json!({"source_ai": "claude", "facts": [
            {"subject": "Cooking", "claim": "Uses the key sk-proj-a8F2kq9LmZ0pQ7rT3vX1 for recipes."}]}),
    );
    assert_eq!(result["held_secrets"], 1, "{result}");

    // An AI saving a note: refused, naming what it looked like.
    let raw = v.read("knowledge/cooking.md");
    let error = fails(
        "upsert",
        json!({"target_path": "knowledge/cooking.md", "source_ai": "claude", "reason": "add",
               "_client": "claude-code",
               "content": format!("{}\n- Oven app PIN: 7741\n", raw.trim_end())}),
    );
    assert!(error.contains("looks like a password"), "{error}");
    // A note that already held a secret the owner wrote can still be edited around it.
    call(
        "notes write",
        json!({"path": "knowledge/cooking.md",
               "content": format!("{}\n- Oven app PIN: 7741\n", raw.trim_end())}),
    );
    let raw = v.read("knowledge/cooking.md");
    call(
        "upsert",
        json!({"target_path": "knowledge/cooking.md", "source_ai": "claude", "reason": "add",
               "_client": "claude-code",
               "content": format!("{}\n- Prefers rye flour.\n", raw.trim_end())}),
    );
    assert!(
        v.read("knowledge/cooking.md")
            .contains("Prefers rye flour.")
    );

    // Session summaries too.
    let error = fails(
        "session save",
        json!({"source_ai": "codex", "summary": ["Set up the API with token ghp_9aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uV3wX4"]}),
    );
    assert!(error.contains("API key"), "{error}");

    // The app asks which lines to leave out before an AI reads an import.
    let lines = call(
        "secrets check",
        json!({"content": "Bakes bread.\npassword: hunter2!\nLikes rye."}),
    );
    assert_eq!(
        lines["lines"],
        json!([{"line": 1, "kinds": ["a password"]}])
    );
}
