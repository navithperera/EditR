//! Check Up's handshake with the real engine, and with programs that don't answer.
mod common;
use editr_app::checkup::answers;
use std::path::Path;
use std::time::{Duration, Instant};

#[test]
fn the_helper_answers_and_a_broken_one_is_noticed() {
    let root = tempfile::TempDir::new().unwrap();
    // SAFETY: this test binary has a single test, so nothing else reads the environment.
    unsafe { std::env::set_var("EDITR_SUPPORT_DIR", root.path()) };
    assert!(answers(&common::engine_path(), Duration::from_secs(20)));
    assert!(!answers(
        Path::new(r"C:\nowhere\editr-engine.exe"),
        Duration::from_secs(1)
    ));
    // It ends at once without answering, so this doesn't take the whole wait.
    let start = Instant::now();
    let whoami = Path::new(r"C:\Windows\System32\whoami.exe");
    assert!(!answers(whoami, Duration::from_secs(20)));
    assert!(start.elapsed() < Duration::from_secs(15));
}
