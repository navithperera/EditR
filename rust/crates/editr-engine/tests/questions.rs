use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn parse_is_independent_of_the_vault() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_editr-engine"))
        .env("EDITR_SUPPORT_DIR", dir.path().join("unused"))
        .env("EDITR_HOOKS_HOME", dir.path())
        .args(["questions", "parse", "--json", "--content-stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let card = json!({"questions":[{"title":"Which?","multiple":true,"options":[{"label":"A","detail":"One"},{"label":"B","detail":"Two"}]}]});
    writeln!(
        child.stdin.take().unwrap(),
        "Text\n```editr-question\n{card}\n```"
    )
    .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let data = serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"].clone();
    assert_eq!(data["text"], "Text");
    assert_eq!(data["question"]["questions"][0]["multiple"], true);
    assert!(!dir.path().join("unused").exists());
}
