//! Runs `editr-engine.exe` for every vault operation, as the Mac app runs its bundled helper.
//!
//! Each call is one process: arguments plus `--json`, optional text on stdin, and one JSON
//! envelope (`{"ok", "data", "error"}`) on stdout. The engine sits next to EditR.exe, where the
//! installer puts it and where AI apps are pointed to it.
use serde::Deserialize;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where the engine is: `EDITR_ENGINE` when set (tests and development), else beside this app.
pub fn locate() -> PathBuf {
    if let Some(path) = std::env::var_os("EDITR_ENGINE") {
        return PathBuf::from(path);
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("editr-engine.exe")))
        .unwrap_or_else(|| PathBuf::from("editr-engine.exe"))
}

#[derive(Deserialize)]
struct Envelope {
    ok: bool,
    #[serde(default)]
    data: Value,
    error: Option<String>,
}

/// Run one engine command and return its `data`, or the engine's message on failure.
pub fn run(engine: &Path, args: &[String], input: Option<&str>) -> Result<Value, String> {
    let mut command = Command::new(engine);
    command
        .args(args)
        .arg("--json")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Started from a window, a console program would otherwise get a console of its own.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|e| {
        format!(
            "EditR could not start its engine at {}. {e}",
            engine.display()
        )
    })?;
    // Write stdin on its own thread so a large export can't fill the pipe while stdout waits.
    let writer = match (input, child.stdin.take()) {
        (Some(text), Some(mut stdin)) => {
            let text = text.to_owned();
            Some(std::thread::spawn(move || {
                let _ = stdin.write_all(text.as_bytes());
            }))
        }
        _ => None,
    };
    let output = child
        .wait_with_output()
        .map_err(|e| format!("The EditR engine stopped unexpectedly. {e}"))?;
    if let Some(writer) = writer {
        let _ = writer.join();
    }
    match serde_json::from_slice::<Envelope>(&output.stdout) {
        Ok(envelope) if envelope.ok => Ok(envelope.data),
        Ok(envelope) => Err(envelope.error.unwrap_or_else(|| "Engine failed".into())),
        Err(_) => Err(failure(
            output.status.code(),
            &output.stdout,
            &output.stderr,
        )),
    }
}

/// Explain an engine exit that produced no readable envelope, as the Mac app does.
fn failure(code: Option<i32>, stdout: &[u8], stderr: &[u8]) -> String {
    let exit = match code {
        Some(0) => "returned an unreadable response".to_owned(),
        Some(code) => format!("exited with status {code}"),
        None => "stopped unexpectedly".to_owned(),
    };
    let detail = [stderr, stdout]
        .iter()
        .map(|bytes| String::from_utf8_lossy(bytes).trim().to_owned())
        .find(|text| !text.is_empty())
        .map(|text| {
            let chars: Vec<char> = text.chars().collect();
            if chars.len() > 600 {
                format!("…{}", chars[chars.len() - 600..].iter().collect::<String>())
            } else {
                text
            }
        });
    match detail {
        Some(detail) => format!("The EditR engine {exit}.\n\n{detail}"),
        None => format!("The EditR engine {exit}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_explain_the_exit() {
        assert_eq!(
            failure(Some(3), b"", b"boom"),
            "The EditR engine exited with status 3.\n\nboom"
        );
        assert_eq!(
            failure(Some(0), b"", b""),
            "The EditR engine returned an unreadable response."
        );
        let long = "x".repeat(700);
        assert!(failure(None, long.as_bytes(), b"").ends_with(&"x".repeat(600)));
    }

    #[test]
    fn a_missing_engine_is_named() {
        let missing = Path::new(r"C:\nowhere\editr-engine.exe");
        let error = run(missing, &["dashboard".into()], None).unwrap_err();
        assert!(error.contains(r"C:\nowhere\editr-engine.exe"), "{error}");
    }
}
