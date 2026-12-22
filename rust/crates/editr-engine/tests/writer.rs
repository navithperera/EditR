mod common;
use common::*;
use serde_json::json;

#[test]
fn draft_context_stays_normal_without_registering_a_new_client() {
    let v = Vault::open("", "approval");
    v.write("knowledge/work.md","---\ntitle: Work\ntype: knowledge\n---\n# Work\n\n## Focus\n\n- Tulip report. _(user)_\n- Tulip personal detail. _(user · personal)_\n");
    v.write(
        "knowledge/diary.md",
        "---\ntitle: Diary\ntype: knowledge\nsensitivity: private\n---\n# Diary\n\n- Tulip private note. _(user)_\n",
    );
    let before = call("config get", json!({}))["clients"].clone();
    let result = call("writer context", json!({"content":"Tulip"})).to_string();
    assert!(
        result.contains("report")
            && !result.contains("personal detail")
            && !result.contains("private note"),
        "{result}"
    );
    assert_eq!(call("config get", json!({}))["clients"], before);
    assert!(
        fails(
            "writer context",
            json!({"content":"Tulip","_client":"device:fixture"})
        )
        .contains("desktop")
    );
}
