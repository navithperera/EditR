//! Snapshots hold the memory folder and its history, keep the newest few, and restore into an
//! empty folder without touching anything else.
mod common;
use common::*;
use serde_json::json;
use std::fs;

#[test]
fn snapshots_keep_the_newest_and_restore_with_history() {
    let v = Vault::open("", "direct");
    v.write(
        "knowledge/tide.md",
        "# Tide\n\nSpring tides follow the full moon.\n",
    );
    call("sync", json!({}));
    let away = tempfile::TempDir::new().unwrap();
    let folder = away.path().to_str().unwrap();

    // Inside the memory folder is refused: a failed disk would take both.
    let error = fails(
        "backup create",
        json!({"folder": v.root.join("knowledge").to_str().unwrap()}),
    );
    assert!(error.contains("outside the memory folder"), "{error}");

    let first = call("backup create", json!({"folder": folder, "keep": 2}));
    assert_eq!(first["history"], true, "{first}");
    // Git can't write to a Windows path that starts with `\\?\`.
    assert!(
        !first["file"].as_str().unwrap().starts_with(r"\\?\"),
        "{first}"
    );
    for _ in 0..2 {
        call("backup create", json!({"folder": folder, "keep": 2}));
    }
    let list = call("backup list", json!({"folder": folder}));
    assert_eq!(list.as_array().unwrap().len(), 2, "{list}");
    assert!(
        !std::path::Path::new(first["file"].as_str().unwrap()).exists(),
        "the oldest went"
    );
    // Nothing half-made is left behind.
    assert_eq!(fs::read_dir(away.path()).unwrap().count(), 2);

    let newest = list[0]["file"].as_str().unwrap();
    let dest = away.path().join("Restored");
    let restored = call(
        "backup restore",
        json!({"file": newest, "dest": dest.to_str().unwrap()}),
    );
    assert_eq!(
        fs::read_to_string(dest.join("knowledge/tide.md")).unwrap(),
        "# Tide\n\nSpring tides follow the full moon.\n"
    );
    assert!(!dest.join("history.bundle").exists());
    let bundle = restored["history"].as_str().unwrap();
    let verify = std::process::Command::new("git")
        .args(["bundle", "list-heads", bundle])
        .output()
        .unwrap();
    assert!(verify.status.success() && !verify.stdout.is_empty());

    // A folder with something in it is never restored into.
    let error = fails(
        "backup restore",
        json!({"file": newest, "dest": dest.to_str().unwrap()}),
    );
    assert!(error.contains("empty folder"), "{error}");
}

/// A memory folder that is also a Git repository, as Obsidian's Git plugin makes it.
#[test]
fn a_git_repository_in_the_folder_doesnt_stop_a_restore() {
    let v = Vault::open("", "direct");
    v.write("knowledge/tide.md", "# Tide\n");
    v.write(".git/HEAD", "ref: refs/heads/main\n");
    v.write(".gitignore", "*.tmp\n");
    let away = tempfile::TempDir::new().unwrap();
    let folder = away.path().join("Snapshots");
    fs::create_dir(&folder).unwrap();
    let made = call("backup create", json!({"folder": folder.to_str().unwrap()}));
    // One made by an earlier version, with the repository inside.
    let old = away.path().join("old.tar.gz");
    let packed = std::process::Command::new("tar")
        .arg("-czf")
        .arg(&old)
        .arg("-C")
        .arg(&v.root)
        .arg(".")
        .status()
        .unwrap();
    assert!(packed.success());
    for (n, file) in [made["file"].as_str().unwrap(), old.to_str().unwrap()]
        .into_iter()
        .enumerate()
    {
        let dest = away.path().join(format!("Restored {n}"));
        call(
            "backup restore",
            json!({"file": file, "dest": dest.to_str().unwrap()}),
        );
        assert!(dest.join("knowledge/tide.md").exists());
        assert!(dest.join(".gitignore").exists());
        assert!(!dest.join(".git").exists());
    }
    assert!(v.root.join(".git/HEAD").exists(), "the owner's stays");
}
