//! Memories looked up for the AIs EditR runs in a chat.
mod common;
use common::*;
use serde_json::json;

fn vault() -> Vault {
    let v = Vault::open("", "direct");
    v.write(
        "knowledge/people/mira.md",
        "---\ntype: knowledge\n---\n# Mira\n\n## Facts\n\n- Mira is my sister and collects vintage lamps. _(chatgpt)_\n- Mira sees a cardiologist in Lyon. _(chatgpt · private)_\n",
    );
    v.write(
        "knowledge/diary.md",
        "---\ntype: knowledge\nsensitivity: private\n---\n# Diary\n\n## Facts\n\n- Lamps remind me of the harbour. _(chatgpt)_\n",
    );
    call("sync", json!({}));
    v
}
fn recall(message: &str, earlier: &str) -> Vec<String> {
    call(
        "recall",
        json!({"content": json!({"message": message, "earlier": earlier}).to_string()}),
    )
    .as_array()
    .expect("a list")
    .iter()
    .map(|m| m["text"].as_str().unwrap_or_default().to_owned())
    .collect()
}

#[test]
fn chats_see_matching_memories_up_to_their_level() {
    let _v = vault();
    let found = recall("What should I get my sister for her birthday?", "");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("vintage lamps"));
    // Private statements and notes stay out, even when asked for by name.
    let private = recall("Which cardiologist does Mira see? And the harbour?", "").join("\n");
    assert!(
        !private.contains("Lyon") && !private.contains("harbour"),
        "{private}"
    );
    // The owner can raise the level for chats, as for any AI.
    assert_eq!(
        call("access list", json!({}))["clients"]["editr chats"],
        "normal"
    );
    call(
        "access set",
        json!({"client": "editr chats", "level": "private"}),
    );
    let raised = recall("Which cardiologist does Mira see?", "").join("\n");
    assert!(raised.contains("Lyon"), "{raised}");
}

#[test]
fn small_talk_finds_nothing_and_a_follow_up_uses_the_earlier_message() {
    let _v = vault();
    assert!(recall("hello, how are you?", "Tell me about Mira").is_empty());
    assert!(recall("birthday ideas?", "").is_empty());
    assert_eq!(recall("birthday ideas?", "I'm meeting Mira").len(), 1);
}
