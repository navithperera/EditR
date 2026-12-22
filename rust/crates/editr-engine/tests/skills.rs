//! Exercise the actual CLI with an empty support directory and synthetic home.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn discover_and_prepare_without_opening_a_vault() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let folder = home.join(".gemini/commands");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("draft.toml"),
        "prompt='Draft {{args}} !{whoami}'",
    )
    .unwrap();
    let run = |verb: &str, data: Option<Value>| {
        let mut process = Command::new(env!("CARGO_BIN_EXE_editr-engine"));
        process
            .env("EDITR_SUPPORT_DIR", home.join("support"))
            .env("EDITR_HOOKS_HOME", home)
            .env_remove("CODEX_HOME")
            .args(["skills", verb, "--json"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if data.is_some() {
            process.arg("--content-stdin");
        }
        let mut child = process.spawn().unwrap();
        if let Some(data) = data {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(data.to_string().as_bytes())
                .unwrap();
        }
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"].clone()
    };
    let list = run("list", None);
    assert_eq!(list[0]["name"], "draft");
    assert!(!list.to_string().contains("whoami"));
    let result = run(
        "prepare",
        Some(json!({"name":"draft","args":"a plan","ai":"gemini","folders":[]})),
    );
    assert_eq!(result["prompt"], "Draft a plan [Shell command skipped]");
    assert_eq!(result["skipped"], json!(["whoami"]));
    assert!(!home.join("support").exists());
}
