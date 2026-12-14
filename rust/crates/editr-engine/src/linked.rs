//! Another Mac's memories for AIs connected here, while the owner has that Mac's window open in
//! EditR with "Let AIs See These" on.
//!
//! The app holds the connection; this process asks it over a local port. Nothing from the other
//! Mac is written here: replies live in this process's memory for one tool call. Every result is
//! labelled by device, so an AI can tell this Mac's memories from the other Mac's. The other Mac
//! answers at the AI's level here, or lower if the owner gave this Mac less there.
//!
//! Requests: `{"action": "start", "method", "params", "level"}` → `{"ticket", "device", "this"}`,
//! then `{"action": "poll", "ticket"}` → `{"pending": true}` or `{"result"}`.
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub const PORT: &str = "com.editr.linked";

/// One answer from the other Mac.
pub struct Answer {
    /// The other Mac's name, as its owner calls it.
    pub device: String,
    /// This Mac's name.
    pub this: String,
    pub result: Result<Value>,
}

/// Ask the other Mac through the app on `port`. `None` when no other Mac is shared now.
pub fn ask(port: &str, method: &str, params: Value, level: &str, wait: Duration) -> Option<Answer> {
    let start = json!({"action": "start", "method": method, "params": params, "level": level});
    let reply = match crate::wavr::send_open(port, start, 2.0) {
        Ok(Some(reply)) => reply,
        Ok(None) => return None,
        // The port is open but refused: say so rather than hide the other Mac.
        Err(e) => {
            return Some(Answer {
                device: format!("the other {}", editr_engine::OTHER_KIND),
                this: format!("this {}", editr_engine::THIS_KIND),
                result: Err(e),
            });
        }
    };
    let device = reply["device"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| format!("the other {}", editr_engine::OTHER_KIND));
    let this = reply["this"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| format!("this {}", editr_engine::THIS_KIND));
    let result = (|| {
        let ticket = reply["ticket"].as_str().unwrap_or_default().to_owned();
        ensure!(!ticket.is_empty(), "EditR didn't take the request");
        let until = Instant::now() + wait;
        loop {
            let poll =
                crate::wavr::send_open(port, json!({"action": "poll", "ticket": ticket}), 2.0)?
                    .ok_or_else(|| {
                        anyhow::anyhow!("The other {}'s window closed", editr_engine::OTHER_KIND)
                    })?;
            if poll["pending"] != true {
                return Ok(poll["result"].clone());
            }
            ensure!(Instant::now() < until, "{device} didn't answer in time");
            std::thread::sleep(Duration::from_millis(120));
        }
    })();
    Some(Answer {
        device,
        this,
        result,
    })
}

fn other(answer: &Answer, key: &str) -> Value {
    match &answer.result {
        Ok(v) => json!({"device": answer.device, key: v}),
        Err(e) => json!({"device": answer.device, "error": format!("{e:#}")}),
    }
}

/// The overview, with the other Mac's memory map beside this Mac's and a note on how to tell
/// them apart.
pub fn overview(local: Value, answer: &Answer) -> Value {
    let mut out = local;
    if let Some(map) = out.as_object_mut() {
        map.insert(
            "devices".into(),
            json!({
                "this_device": answer.this,
                "other_devices": [other(answer, "memory_map")],
                "how": format!(
                    "The owner has two {kinds}' memories open. Everything else in this overview is on {this}. \
                     The memories under other_devices are on {other}: read them with read_note and device \"{other}\". \
                     search_memory returns each device's results separately. Say which {kind} a memory is on when it matters. \
                     Changes you make go to {this} only.",
                    kinds = if cfg!(target_os = "macos") { "Macs" } else { "computers" },
                    kind = editr_engine::OTHER_KIND,
                    this = answer.this,
                    other = answer.device
                ),
            }),
        );
    }
    out
}

/// Search results from both Macs, each labelled.
pub fn search(local: Value, answer: &Answer) -> Value {
    json!({
        "devices": [
            {"device": answer.this, "this_device": true, "results": local},
            other(answer, "results"),
        ]
    })
}

/// A note read from the other Mac.
pub fn note(answer: Answer) -> Result<Value> {
    let note = answer.result?;
    Ok(json!({"device": answer.device, "this_device": false, "note": note}))
}

#[cfg(all(test, any(target_os = "macos", windows)))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static POLLS: AtomicUsize = AtomicUsize::new(0);

    /// What the app answers for the other Mac in these tests.
    fn respond(body: &[u8]) -> Vec<u8> {
        let request: Value = serde_json::from_slice(body).unwrap();
        let answer = match request["action"].as_str() {
            Some("start") => {
                assert_eq!(request["level"], "personal");
                json!({"ticket": format!("t-{}", request["method"].as_str().unwrap()), "device": "Studio Mac", "this": "Laptop"})
            }
            // The first poll is still waiting; the next has the answer.
            _ if POLLS.fetch_add(1, Ordering::SeqCst).is_multiple_of(2) => json!({"pending": true}),
            _ if request["ticket"] == "t-fail" => json!({"error": "Can't reach Studio Mac."}),
            _ => json!({"result": [{"path": "knowledge/sourdough.md", "text": "Uses rye flour."}]}),
        };
        serde_json::to_vec(&answer).unwrap()
    }

    #[cfg(target_os = "macos")]
    fn open(name: &'static str) {
        use core_foundation_sys::{
            base::CFAllocatorRef,
            data::{CFDataCreate, CFDataGetBytePtr, CFDataGetLength, CFDataRef},
            messageport::{
                CFMessagePortContext, CFMessagePortCreateLocal, CFMessagePortCreateRunLoopSource,
                CFMessagePortRef,
            },
            runloop::{
                CFRunLoopAddSource, CFRunLoopGetCurrent, CFRunLoopRun, kCFRunLoopDefaultMode,
            },
            string::{CFStringCreateWithBytes, kCFStringEncodingUTF8},
        };

        extern "C" fn reply(
            _: CFMessagePortRef,
            _: i32,
            data: CFDataRef,
            _: *mut std::ffi::c_void,
        ) -> CFDataRef {
            let body = unsafe {
                std::slice::from_raw_parts(CFDataGetBytePtr(data), CFDataGetLength(data) as usize)
            };
            let bytes = respond(body);
            unsafe {
                CFDataCreate(
                    std::ptr::null() as CFAllocatorRef,
                    bytes.as_ptr(),
                    bytes.len() as _,
                )
            }
        }

        let (ready, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let label = CFStringCreateWithBytes(
                std::ptr::null(),
                name.as_ptr(),
                name.len() as _,
                kCFStringEncodingUTF8,
                0,
            );
            let context: CFMessagePortContext = std::mem::zeroed();
            let mut existing = 0u8;
            let port = CFMessagePortCreateLocal(
                std::ptr::null(),
                label,
                Some(reply),
                &context,
                &mut existing,
            );
            assert!(!port.is_null());
            let source = CFMessagePortCreateRunLoopSource(std::ptr::null(), port, 0);
            CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopDefaultMode);
            ready.send(()).unwrap();
            CFRunLoopRun();
        });
        wait.recv().unwrap();
    }

    /// The app's side on Windows: a named pipe that stays open for the rest of the test run.
    #[cfg(windows)]
    fn open(name: &'static str) {
        let server = editr_channel::Server::open(name, std::sync::Arc::new(respond)).unwrap();
        std::mem::forget(server);
    }

    #[test]
    fn nothing_when_no_other_mac_is_shared() {
        let name = format!("com.editr.linked.test-absent-{}", std::process::id());
        assert!(ask(&name, "search", json!({}), "normal", Duration::from_secs(1)).is_none());
    }

    #[test]
    fn results_from_the_other_mac_are_labelled_by_device() {
        let name: &'static str =
            Box::leak(format!("com.editr.linked.test-{}", std::process::id()).into_boxed_str());
        open(name);
        let answer = ask(
            name,
            "search",
            json!({"query": "rye"}),
            "personal",
            Duration::from_secs(5),
        )
        .unwrap();
        let both = search(json!([{"path": "knowledge/health.md"}]), &answer);
        assert_eq!(both["devices"][0]["device"], "Laptop");
        assert_eq!(both["devices"][0]["this_device"], true);
        assert_eq!(both["devices"][1]["device"], "Studio Mac");
        assert_eq!(
            both["devices"][1]["results"][0]["path"],
            "knowledge/sourdough.md"
        );

        let view = overview(json!({"protocol": "…"}), &answer);
        assert_eq!(view["devices"]["this_device"], "Laptop");
        assert!(
            view["devices"]["how"]
                .as_str()
                .unwrap()
                .contains("device \"Studio Mac\"")
        );

        // An unreachable Mac is reported, not hidden, and this Mac's results stay.
        let failed = ask(name, "fail", json!({}), "personal", Duration::from_secs(5)).unwrap();
        let both = search(json!([1]), &failed);
        assert_eq!(both["devices"][0]["results"], json!([1]));
        assert!(
            both["devices"][1]["error"]
                .as_str()
                .unwrap()
                .contains("Can't reach")
        );
    }
}
