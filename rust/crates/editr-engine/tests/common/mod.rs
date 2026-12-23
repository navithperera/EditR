//! Fixture vaults for engine tests. The engine reads EDITR_SUPPORT_DIR from the process
//! environment, so tests that use a vault run one at a time.
#![allow(dead_code)]
use editr_engine::commands::run;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

static LOCK: Mutex<()> = Mutex::new(());

pub struct Vault {
    _guard: MutexGuard<'static, ()>,
    _dir: tempfile::TempDir,
    pub root: PathBuf,
}
impl Vault {
    /// Copy `tests/fixtures/<name>` (or nothing, for "") into a temporary vault and open it.
    pub fn open(name: &str, mode: &str) -> Self {
        let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::TempDir::new().unwrap();
        unsafe { std::env::set_var("EDITR_SUPPORT_DIR", dir.path().join("Support")) };
        let root = editr_core::platform::canonicalize(dir.path())
            .unwrap()
            .join("Brain");
        fs::create_dir_all(&root).unwrap();
        if !name.is_empty() {
            copy(
                &Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fixtures")
                    .join(name),
                &root,
            );
        }
        call(
            "vault init",
            json!({"path": root.to_str().unwrap(), "name": "Test"}),
        );
        call("config set", json!({"key": "write_mode", "value": mode}));
        Vault {
            _guard: guard,
            _dir: dir,
            root,
        }
    }
    pub fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.root.join(rel)).unwrap_or_default()
    }
    pub fn write(&self, rel: &str, text: &str) {
        let p = self.root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
}
fn copy(from: &Path, to: &Path) {
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            fs::create_dir_all(&dest).unwrap();
            copy(&e.path(), &dest);
        } else {
            fs::copy(e.path(), dest).unwrap();
        }
    }
}
pub fn call(cmd: &str, args: Value) -> Value {
    run(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e:#}"))
}
pub fn fails(cmd: &str, args: Value) -> String {
    match run(cmd, &args) {
        Ok(v) => panic!("{cmd} should fail: {v}"),
        Err(e) => format!("{e:#}"),
    }
}
pub fn reconcile(source: &str, facts: Value) -> Value {
    call("reconcile", json!({"source_ai": source, "facts": facts}))
}
pub fn approve_all() {
    for p in call("proposals list", json!({})).as_array().unwrap() {
        call("proposals approve", json!({"id": p["proposal_id"]}));
    }
}
