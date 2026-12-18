//! Check Up: each check reports on the folder, index, history and disks, and a history damaged
//! by a crash is mended and reported.
mod common;
use common::*;
use editr_engine::doctor::space_status;
use serde_json::{Value, json};
use std::fs;

fn status(result: &Value, id: &str) -> String {
    result["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .unwrap_or_else(|| panic!("no {id} check: {result}"))["status"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn a_healthy_vault_passes_and_a_crashed_history_is_reported_as_mended() {
    let v = Vault::open("", "direct");
    v.write(
        "knowledge/tide.md",
        "# Tide\n\nSpring tides follow the full moon.\n",
    );
    call("sync", json!({}));
    let result = call("doctor", json!({}));
    for id in ["folder", "index", "history"] {
        assert_eq!(status(&result, id), "ok", "{result}");
    }
    assert!(
        !result.to_string().contains("Spring tides"),
        "Check Up never reports memories"
    );

    // A crash wiped the history's branch file.
    let support = std::path::PathBuf::from(std::env::var("EDITR_SUPPORT_DIR").unwrap());
    let repo = fs::read_dir(support.join("VaultData"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join("shadow.git");
    let head = fs::read_to_string(repo.join("HEAD")).unwrap();
    let branch = head.trim().strip_prefix("ref: ").unwrap();
    fs::write(repo.join(branch), [0u8; 41]).unwrap();
    let result = call("doctor", json!({}));
    assert_eq!(status(&result, "history"), "warn", "{result}");
    assert!(
        result.to_string().contains("Mended after a crash"),
        "{result}"
    );
    assert_eq!(status(&result, "index"), "ok", "{result}");
}

#[test]
fn disk_space_levels() {
    assert_eq!(space_status(100 * 1024 * 1024), "fail");
    assert_eq!(space_status(1024 * 1024 * 1024), "warn");
    assert_eq!(space_status(50 * 1024 * 1024 * 1024), "ok");
}
