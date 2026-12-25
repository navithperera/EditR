//! Check Up: whether the memory folder, its index and its history are healthy, and whether
//! there's room on their disks. Each check says what it found and, when something is wrong,
//! what to do. Nothing here reads or reports what memories say.

use anyhow::Result;
use editr_core::storage::{HISTORY_RESERVE, Store};
use serde_json::{Value, json};
use std::{fs, path::Path};

/// Below this much free space a disk is worth a warning, though history still saves.
const LOW_SPACE: u64 = 2 * 1024 * 1024 * 1024;

fn check(id: &str, status: &str, title: &str, detail: impl Into<String>) -> Value {
    json!({"id": id, "status": status, "title": title, "detail": detail.into()})
}

/// Free space as people read it, such as "1.2 GB".
fn size(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 1.0 {
        format!("{gb:.1} GB")
    } else {
        format!("{:.0} MB", bytes as f64 / 1e6)
    }
}

/// The status of a disk from its free bytes.
pub fn space_status(free: u64) -> &'static str {
    if free < HISTORY_RESERVE {
        "fail"
    } else if free < LOW_SPACE {
        "warn"
    } else {
        "ok"
    }
}

fn space(id: &str, title: &str, path: &Path) -> Value {
    match fs2::available_space(path) {
        Ok(free) => {
            let status = space_status(free);
            let detail = match status {
                "fail" => format!(
                    "{} free. New history entries wait until there's at least {} free.",
                    size(free),
                    size(HISTORY_RESERVE)
                ),
                "warn" => format!("{} free. Free up some space soon.", size(free)),
                _ => format!("{} free.", size(free)),
            };
            check(id, status, title, detail)
        }
        Err(e) => check(id, "warn", title, format!("Couldn't read free space: {e}")),
    }
}

pub fn run(s: &Store) -> Result<Value> {
    let mut checks = Vec::new();
    let root = s.root()?.to_owned();
    let data = s.data()?;

    // The memory folder is there and can be written to.
    let probe = data.join(".check-up-write");
    let writable =
        root.is_dir() && fs::write(&probe, b"").is_ok() && fs::remove_file(&probe).is_ok();
    checks.push(if !root.is_dir() {
        check("folder", "fail", "Memory folder", "The memory folder is missing. Choose it again in Settings › General.")
    } else if !writable {
        check("folder", "fail", "Memory folder", "EditR can't write beside the memory folder's index. Check the disk isn't full or read-only.")
    } else {
        check("folder", "ok", "Memory folder", "Found and writable.")
    });

    // The index: a sync brings it up to date, and says when history is waiting for space.
    let mut waiting = 0;
    let mut unreadable = vec![];
    checks.push(match s.sync("external: sync vault changes") {
        Ok(result) => {
            waiting = result["history_waiting"].as_u64().unwrap_or(0);
            unreadable = result["unreadable"].as_array().cloned().unwrap_or_default();
            check(
                "index",
                "ok",
                "Search index",
                "Up to date with the memory folder.",
            )
        }
        Err(e) => check(
            "index",
            "fail",
            "Search index",
            format!("Couldn't update: {e:#}"),
        ),
    });

    // Files left out because they can't be read. The app keeps their names out of diagnostics.
    if !unreadable.is_empty() {
        const SHOWN: usize = 5;
        let mut list: Vec<String> = unreadable
            .iter()
            .take(SHOWN)
            .map(|u| {
                format!(
                    "{}: {}",
                    u["path"].as_str().unwrap_or_default(),
                    u["problem"].as_str().unwrap_or_default()
                )
            })
            .collect();
        if unreadable.len() > SHOWN {
            list.push(format!("and {} more", unreadable.len() - SHOWN));
        }
        checks.push(check(
            "unreadable",
            "warn",
            "Files EditR can't read",
            format!(
                "Left out of search and hidden from AIs until they're fixed. {}.",
                list.join("; ")
            ),
        ));
    }

    // History: repaired after a crash, waiting for space, or damaged.
    let repo = data.join("shadow.git");
    if !s.config.shadow_git_enabled {
        checks.push(check("history", "ok", "History", "History is turned off."));
    } else if !repo.join("HEAD").exists() {
        checks.push(check("history", "ok", "History", "No entries yet."));
    } else {
        // Every history command first mends a branch a crash damaged, so look for its trace after.
        let fsck = s.git(&[
            "fsck",
            "--connectivity-only",
            "--no-dangling",
            "--no-progress",
        ]);
        let repaired = fs::read_dir(&repo)
            .map(|entries| {
                entries.filter_map(|e| e.ok()).any(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .ends_with(".broken-after-crash")
                })
            })
            .unwrap_or(false);
        checks.push(
            match fsck {
                Err(e) => check(
                    "history",
                    "fail",
                    "History",
                    format!("History is damaged: {}", e.to_string().trim()),
                ),
                Ok(_) if waiting > 0 => check(
                    "history",
                    "warn",
                    "History",
                    format!("{waiting} changes are waiting for disk space before they go into history."),
                ),
                Ok(_) if repaired => check(
                    "history",
                    "warn",
                    "History",
                    "Mended after a crash: it's back on its newest complete entry, and the damaged file is kept beside it.",
                ),
                Ok(_) => check("history", "ok", "History", "Complete."),
            },
        );
    }

    checks.push(space(
        "space-history",
        "Space for history and the index",
        &data,
    ));
    if fs2::available_space(&root).ok() != fs2::available_space(&data).ok() {
        checks.push(space(
            "space-memories",
            "Space for the memory folder",
            &root,
        ));
    }
    Ok(json!({ "checks": checks }))
}
