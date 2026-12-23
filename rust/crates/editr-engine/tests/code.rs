mod common;
use common::*;
use serde_json::json;
use std::{fs, process::Command};
#[test]
fn code_isolated_diff_and_cleanup() {
    let vault = Vault::open("", "approval");
    let tmp = tempfile::tempdir().unwrap();
    let parent = editr_core::platform::canonicalize(tmp.path()).unwrap();
    let repo = parent.join("repo");
    fs::create_dir(&repo).unwrap();
    let git = |args: &[&str]| {
        assert!(
            Command::new("git")
                .current_dir(&repo)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .args([
                    "-c",
                    "user.name=Fixture",
                    "-c",
                    "user.email=test@example.invalid",
                    "-c",
                    "core.hooksPath=/dev/null"
                ])
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        )
    };
    git(&["init"]);
    fs::write(repo.join("a.md"), "first\n").unwrap();
    git(&["add", "a.md"]);
    git(&["commit", "-m", "seed"]);
    let mut a = json!({"id":uuid::Uuid::new_v4().to_string(),"parent":parent,"path":repo});
    let mut bad = a.clone();
    bad["parent"] = json!(vault.root);
    assert!(fails("code create", bad).contains("vault"));
    bad = a.clone();
    bad["_client"] = json!("device:example");
    assert!(fails("code create", bad).contains("desktop"));
    let result = call("code create", a.clone());
    let tree = std::path::Path::new(result["path"].as_str().unwrap());
    a["base"] = result["base"].clone();
    fs::write(tree.join("a.md"), "second\n").unwrap();
    for scope in ["branch", "unstaged"] {
        a["scope"] = json!(scope);
        assert!(
            call("code changes", a.clone())["text"]
                .as_str()
                .unwrap()
                .contains("+second")
        );
    }
    assert_eq!(fs::read_to_string(repo.join("a.md")).unwrap(), "first\n");
    assert!(fails("code remove", a.clone()).contains("Kept"));
    git(&[
        "remote",
        "add",
        "origin",
        "https://github.com/example/fixture.git",
    ]);
    assert!(
        Command::new("git")
            .current_dir(tree)
            .args(["add", "a.md"])
            .status()
            .unwrap()
            .success()
    );
    let reviewed = call("code review", a.clone());
    assert_eq!(reviewed["url"], "https://github.com/example/fixture");
    a["content"] = json!(json!({"confirmed":false,"snapshot":reviewed["snapshot"]}).to_string());
    assert!(fails("code publish", a.clone()).contains("Review again"));
    git(&[
        "remote",
        "set-url",
        "origin",
        "https://github.com/example/different.git",
    ]);
    a["content"] = json!(json!({"confirmed":true,"snapshot":reviewed["snapshot"]}).to_string());
    assert!(fails("code publish", a.clone()).contains("Review again"));
    assert!(
        Command::new("git")
            .current_dir(tree)
            .args(["restore", "--staged", "a.md"])
            .status()
            .unwrap()
            .success()
    );
    fs::write(tree.join("a.md"), "first\n").unwrap();
    let in_tree = |args: &[&str]| {
        assert!(
            Command::new("git")
                .current_dir(tree)
                .args([
                    "-c",
                    "core.hooksPath=/dev/null",
                    "-c",
                    "user.name=Fixture",
                    "-c",
                    "user.email=fixture@example.invalid"
                ])
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        );
    };
    in_tree(&["update-index", "--skip-worktree", "a.md"]);
    fs::write(tree.join("a.md"), "hidden edit").unwrap();
    assert!(fails("code remove", a.clone()).contains("Kept"));
    assert_eq!(
        fs::read_to_string(tree.join("a.md")).unwrap(),
        "hidden edit"
    );
    in_tree(&["update-index", "--no-skip-worktree", "a.md"]);
    fs::write(tree.join("a.md"), "first\n").unwrap();
    fs::write(tree.join("untracked.txt"), "unsaved").unwrap();
    assert!(fails("code remove", a.clone()).contains("Kept"));
    fs::remove_file(tree.join("untracked.txt")).unwrap();
    assert_eq!(call("code remove", a.clone())["removed"], true);
    assert!(!tree.exists());
    a["id"] = json!(uuid::Uuid::new_v4().to_string());
    let other = call("code create", a.clone());
    let second = std::path::Path::new(other["path"].as_str().unwrap());
    assert!(
        Command::new("git")
            .current_dir(second)
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "--allow-empty",
                "-m",
                "unpublished"
            ])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(fails("code remove", a).contains("Kept"));
    assert!(second.exists());
    git(&["config", "filter.test.clean", "invalid"]);
    assert!(
        fails(
            "code create",
            json!({"path":repo,"parent":parent,"id":uuid::Uuid::new_v4().to_string()})
        )
        .contains("unsupported")
    );
}
