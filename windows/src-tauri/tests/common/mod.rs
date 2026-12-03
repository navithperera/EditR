//! Shared by the tests of the AIs EditR runs: the stand-in for Claude Code, Codex and `agy`.
#![allow(dead_code)]
use editr_app::ai::tools::{self, Tool};
use std::path::{Path, PathBuf};

/// The stand-in program (examples/fake_ai.rs), built by a full `cargo test` or by adding
/// `--example fake_ai`. Cargo keeps it in `target\debug\examples`, or in a hashed folder under
/// `target\debug\build` when only tests built it; the newest copy wins.
pub fn stand_in_exe() -> PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target"))
        .join("debug");
    let mut found: Vec<PathBuf> = vec![target.join("examples").join("fake_ai.exe")];
    let mut stack = vec![target.join("build")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                stack.push(path);
            } else if name.starts_with("fake_ai") && name.ends_with(".exe") {
                found.push(path);
            }
        }
    }
    found
        .into_iter()
        .filter(|p| p.is_file())
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
        .expect("the stand-in is built by a full `cargo test`, or add `--example fake_ai`")
}

/// A folder with the stand-in copied in as each app, and the apps found there.
pub fn stand_ins() -> (tempfile::TempDir, Vec<Tool>) {
    let fake = stand_in_exe();
    let dir = tempfile::TempDir::new().unwrap();
    for name in ["claude", "codex", "agy"] {
        std::fs::copy(&fake, dir.path().join(format!("{name}.exe"))).unwrap();
    }
    let tools = tools::installed_in(&[dir.path().to_path_buf()]);
    (dir, tools)
}

/// editr-engine as the app ships it, or as built in rust/ (release first, then debug).
pub fn engine_path() -> PathBuf {
    if let Some(path) = std::env::var_os("EDITR_ENGINE") {
        return PathBuf::from(path);
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    [
        here.join(r"..\..\rust\target\release\editr-engine.exe"),
        here.join(r"binaries\editr-engine-x86_64-pc-windows-msvc.exe"),
        here.join(r"..\..\rust\target\debug\editr-engine.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .expect("Build the engine first: cargo build --release -p editr-engine in rust/")
}

/// Wait up to 30 seconds for something to become true, checking every 50 ms.
pub async fn until(what: &str, mut check: impl FnMut() -> bool) {
    let start = std::time::Instant::now();
    while !check() {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(30),
            "timed out waiting for {what}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}
