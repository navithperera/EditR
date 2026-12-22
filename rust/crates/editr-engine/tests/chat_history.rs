mod common;
use common::*;
use serde_json::{Value, json};
fn post(id: u64, text: &str) -> Value {
    json!({"id":id,"sender":"You","message":text,"date":"2026-11-26T03:00:00Z","kind":"owner"})
}
fn save(data: Value) -> Value {
    call("chats save", json!({"content":data.to_string()}))
}
fn hits(query: &str) -> Value {
    call("chats search", json!({"query":query}))
}
#[test]
fn incremental_search_respects_exclusions_and_deletes() {
    let v = Vault::open("", "approval");
    let saved = save(json!({"title":"Vacation","posts":[post(1,"Halifax shoreline")]}));
    let id = &saved["id"];
    let path = saved["path"].as_str().unwrap();
    assert_eq!(hits("shore")[0]["chat"], *id);
    let device = json!({"id":id, "_client":"device:fixture"});
    for method in ["chats list", "chats read"] {
        assert!(
            fails(
                method,
                json!({"id":id,"_client":"device:fixture","_cap":"personal"})
            )
            .contains("private")
        );
    }
    call(
        "access set",
        json!({"client":"device:fixture","level":"private"}),
    );
    let detail = call("chats read", device.clone());
    let list = call("chats list", device);
    assert_eq!(detail["messages"][0]["message"], "Halifax shoreline");
    for field in ["members", "folders", "path"] {
        assert!(detail.get(field).is_none() && list[0].get(field).is_none());
    }
    assert_eq!(
        call(
            "chats search",
            json!({"query":"shore","_client":"device:fixture","_cap":"normal"})
        ),
        json!([])
    );
    assert!(
        fails("chats search", json!({"query":"shore","_client":"claude"}))
            .contains("not an AI tool")
    );
    assert!(
        fails(
            "chats search",
            json!({"query":"shore","client":"device:eve"})
        )
        .contains("Desktop")
    );
    save(json!({"id":id,"title":"Vacation","posts":[post(1,"Waterfront")] }));
    assert_eq!(hits("shore"), json!([]));
    assert_eq!(hits("water")[0]["post"], 1);
    v.write(".editrignore", "_chats/\n");
    assert_eq!(hits("water"), json!([]));
    v.write(".editrignore", "");
    assert_eq!(hits("water")[0]["message"], "Waterfront");
    std::fs::remove_file(v.root.join(path)).unwrap();
    assert_eq!(hits("water"), json!([]));
}
#[test]
fn append_fork_and_rewind_preserve_earlier_turns() {
    let v = Vault::open("", "approval");
    let saved = save(json!({"title":"Trip","posts":[post(1,"first"),post(2,"original")]}));
    let id = &saved["id"];
    let path = saved["path"].as_str().unwrap();
    let before = v.read(path);
    let branch = "4c4ffbb6-75b3-44a1-9349-36d0b074767a";
    save(
        json!({"id":id,"title":"Trip","branch":branch,"pinned":true,"pins":[1],"posts":[post(1,"first"),post(2,"edited")]}),
    );
    let fork = v.read(path);
    assert!(fork.starts_with(&before));
    assert_eq!(fork.matches("first").count(), 1);
    let result = call("chats read", json!({"id":id,"originals":"desktop"}));
    assert_eq!(result["pinned"], true);
    assert_eq!(result["pins"], json!([1]));
    assert_eq!(result["messages"][1]["message"], "edited");
    // Oldest first, though this branch's key sorts before "main".
    assert_eq!(result["branches"], json!(["main", branch]));
    assert_eq!(
        call(
            "chats read",
            json!({"id":id,"originals":"desktop","branch":"main"})
        )["messages"][1]["message"],
        "original"
    );
    save(json!({"id":id,"title":"Trip","branch":uuid::Uuid::new_v4(),"posts":[post(1,"first")]}));
    assert_eq!(
        call(
            "chats read",
            json!({"id":id,"originals":"desktop","branch":branch})
        )["pins"],
        json!([1])
    );
    let now = v.read(path);
    assert!(now.starts_with(&fork));
    assert_eq!(hits("edited"), json!([]));
    v.write(path, &format!("{now}\n<!-- editr-revision {{"));
    assert_eq!(
        call("chats read", json!({"id":id}))["messages"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn helper_summary_only() {
    let v = Vault::open("", "approval");
    let mut p = post(1, "result");
    p["helpers"] = json!([{"id":"a","task":"Compare","status":"Finished","detail":"private work"}]);
    let chat = save(json!({"title":"Tasks","posts":[p]}));
    assert!(
        !v.read(chat["path"].as_str().unwrap())
            .contains("private work")
    );
    let read = call("chats read", json!({"id":chat["id"],"originals":"desktop"}));
    assert_eq!(read["messages"][0]["helpers"][0]["task"], "Compare");
    assert!(call("chats read", json!({"id":chat["id"]}))["messages"][0]["helpers"].is_null());
}

#[test]
fn attachment_cleanup_needs_a_complete_inventory() {
    let v = Vault::open("", "approval");
    let scan = || call("chats attachments", json!({}));
    assert_eq!(scan()["complete"], true);
    let mut file = post(1, "Plan");
    let hash = "a".repeat(64);
    file["attachments"] = json!([{"name":"plan.png","kind":"picture","size":10,"sha256":hash}]);
    let saved = save(json!({"title":"Trip","posts":[file]}));
    save(
        json!({"title":"Trip","id":saved["id"],"branch":uuid::Uuid::new_v4(),"posts":[post(1,"Changed")]}),
    );
    assert_eq!(scan(), json!({"complete":true,"sha256":[hash]}));
    let path = saved["path"].as_str().unwrap();
    let raw = v.read(path);
    for damaged in [
        raw.replacen("<!-- wavr {", "<!-- wavr invalid", 1),
        raw.replace("<!-- editr-end -->", ""),
        raw.replace("<!-- editr-revision {", "<!-- editr-revision invalid"),
    ] {
        v.write(path, &damaged);
        assert_eq!(scan()["complete"], false);
    }
    v.write(path, &raw);
    assert_eq!(scan()["complete"], true);
    #[cfg(unix)]
    {
        let chats = v.root.join("_chats");
        std::os::unix::fs::symlink(&chats, chats.join("loop")).unwrap();
        assert_eq!(scan()["complete"], false);
    }
}

#[test]
fn pinning_a_closed_chat_preserves_messages_and_settings() {
    let v = Vault::open("", "approval");
    let saved = save(json!({"title":"Plans","project":"Work","pins":[1],
        "members":[{"name":"Local","engine":"apple","cleared_through":1}],
        "posts":[post(1,"first"),post(2,"second")]}));
    let id = &saved["id"];
    let path = saved["path"].as_str().unwrap();
    let read = || call("chats read", json!({"id":id,"originals":"desktop"}));
    let mut expected = read();
    let pin = |value: &str| call("chats pin", json!({"id":id,"pinned":value}));
    pin("true");
    expected["pinned"] = json!(true);
    assert_eq!(read(), expected);
    let pinned = v.read(path);
    pin("true");
    assert_eq!(v.read(path), pinned);
    pin("false");
    expected["pinned"] = json!(false);
    assert_eq!(read(), expected);
}
