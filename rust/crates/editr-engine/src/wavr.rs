//! Local request/reply channel to the EditR app: CFMessagePort on macOS, a named pipe on Windows.
//! Message bodies never pass through Store, files or process arguments.
use anyhow::Result;
#[cfg(target_os = "macos")]
use anyhow::ensure;
use serde_json::Value;

#[cfg(target_os = "macos")]
pub fn request(room: &str, payload: Value) -> Result<Value> {
    use std::os::{fd::AsFd, unix::fs::FileTypeExt};
    // A host could redirect stdio through ordinary files. Refuse that transport for the chat.
    fn live_stream(stream: impl AsFd) -> Result<bool> {
        let fd = stream.as_fd().try_clone_to_owned()?;
        let kind = std::fs::File::from(fd).metadata()?.file_type();
        Ok(kind.is_fifo() || kind.is_socket())
    }
    ensure!(
        live_stream(std::io::stdin())? && live_stream(std::io::stdout())?,
        "The EditR chat requires a live pipe or socket for both MCP streams"
    );
    let id = uuid::Uuid::parse_str(room).map_err(|_| anyhow::anyhow!("Invalid chat room code"))?;
    send(&format!("com.editr.wavr.{id}"), payload, 2.0)
}
/// Send one request to a port the EditR app opened, and return its JSON reply.
#[cfg(target_os = "macos")]
pub fn send(name: &str, payload: Value, wait: f64) -> Result<Value> {
    match send_open(name, payload, wait)? {
        Some(reply) => Ok(reply),
        None => anyhow::bail!("{}", unreachable(name)),
    }
}
/// Like `send`, but `None` when no app has that port open.
#[cfg(target_os = "macos")]
pub fn send_open(name: &str, payload: Value, wait: f64) -> Result<Option<Value>> {
    use core_foundation_sys::{
        base::{CFRelease, CFTypeRef},
        data::{CFDataCreate, CFDataGetBytePtr, CFDataGetLength},
        messageport::{CFMessagePortCreateRemote, CFMessagePortSendRequest},
        runloop::kCFRunLoopDefaultMode,
        string::{CFStringCreateWithBytes, kCFStringEncodingUTF8},
    };
    use std::ptr::null;

    // Each Create function returns an owned reference. Release on every error path.
    struct Owned(CFTypeRef);
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe { CFRelease(self.0) }
        }
    }
    fn owned(p: CFTypeRef) -> Result<Owned> {
        ensure!(
            !p.is_null(),
            "No live EditR chat has that code. Ask the owner to open EditR and turn On Air on, then share the code."
        );
        Ok(Owned(p))
    }
    let bytes = serde_json::to_vec(&payload)?;
    // File replacements use a private, per-turn port. Keep public chat posts bounded.
    let limit = if name.starts_with("com.editr.usr.") && payload["tool"] == "chat_edit" {
        599_999
    } else {
        editr_channel::max_request(name)
    };
    ensure!(bytes.len() <= limit, "Message too large");
    // The borrowed byte buffers live throughout these synchronous calls. CFDataCreate copies its input.
    unsafe {
        let label = owned(
            CFStringCreateWithBytes(
                null(),
                name.as_ptr(),
                name.len() as _,
                kCFStringEncodingUTF8,
                0,
            )
            .cast(),
        )?;
        let remote: CFTypeRef = CFMessagePortCreateRemote(null(), label.0.cast()).cast();
        if remote.is_null() {
            return Ok(None);
        }
        let port = Owned(remote);
        let data = owned(CFDataCreate(null(), bytes.as_ptr(), bytes.len() as _).cast())?;
        let mut response = null();
        let status = CFMessagePortSendRequest(
            port.0.cast_mut().cast(),
            1,
            data.0.cast(),
            1.0,
            wait,
            kCFRunLoopDefaultMode,
            &mut response,
        );
        ensure!(
            status == 0,
            "The EditR chat did not reply. Read the chat before retrying a post."
        );
        let reply = owned(response.cast())?;
        let length = CFDataGetLength(reply.0.cast());
        ensure!((1..=3_000_000).contains(&length), "Invalid chat reply");
        let body = std::slice::from_raw_parts(CFDataGetBytePtr(reply.0.cast()), length as usize);
        let result: Value = serde_json::from_slice(body)?;
        ensure!(
            result.get("error").is_none(),
            "{}",
            result["error"]
                .as_str()
                .unwrap_or("The EditR chat is unavailable")
        );
        Ok(Some(result))
    }
}
/// Why a room's port could not be opened. A sandboxed client is refused the lookup even when
/// the room is live, so say that instead of claiming the code is wrong.
#[cfg(target_os = "macos")]
fn unreachable(name: &str) -> String {
    use std::ffi::{CString, c_char};
    unsafe extern "C" {
        static bootstrap_port: u32;
        fn bootstrap_look_up(bp: u32, service: *const c_char, sp: *mut u32) -> i32;
        fn mach_task_self() -> u32;
        fn mach_port_deallocate(task: u32, name: u32) -> i32;
    }
    let Ok(service) = CString::new(name) else {
        return "Invalid chat room code".into();
    };
    let mut port = 0u32;
    let status = unsafe { bootstrap_look_up(bootstrap_port, service.as_ptr(), &mut port) };
    if status == 0 {
        unsafe { mach_port_deallocate(mach_task_self(), port) };
    }
    describe_lookup(status)
}
#[cfg(target_os = "macos")]
fn describe_lookup(status: i32) -> String {
    match status {
        1102 => "No live EditR chat has that code. Ask the owner to open EditR and turn On Air on, then share the code.".into(),
        0 => "The EditR chat is live but did not accept the connection. Try again.".into(),
        code => format!(
            "This process is not allowed to reach the EditR chat (macOS lookup error {code}), usually because \
             it runs inside a sandbox. The chat may still be live. Call the chat through EditR's MCP \
             server (editr-engine mcp) registered in your AI client, not from a sandboxed shell."
        ),
    }
}
#[cfg(windows)]
pub fn request(room: &str, payload: Value) -> Result<Value> {
    // A host could redirect stdio through ordinary files. Refuse that transport for WavR.
    anyhow::ensure!(
        editr_channel::stdio_is_pipe(),
        "WavR requires a live pipe or socket for both MCP streams"
    );
    let id = uuid::Uuid::parse_str(room).map_err(|_| anyhow::anyhow!("Invalid WavR room code"))?;
    send(&format!("com.editr.wavr.{id}"), payload, 2.0)
}
/// Send one request to a port the EditR app opened, and return its JSON reply.
#[cfg(windows)]
pub fn send(name: &str, payload: Value, wait: f64) -> Result<Value> {
    match send_open(name, payload, wait)? {
        Some(reply) => Ok(reply),
        None => anyhow::bail!(
            "No live WavR room has that code. Ask the owner to open EditR and go on air, then share the code."
        ),
    }
}
/// Like `send`, but `None` when no app has that port open. On Windows the port is a named pipe
/// that only the signed-in user can open (see the editr-channel crate).
#[cfg(windows)]
pub fn send_open(name: &str, payload: Value, wait: f64) -> Result<Option<Value>> {
    use anyhow::{bail, ensure};
    use editr_channel::Error;
    let bytes = serde_json::to_vec(&payload)?;
    ensure!(
        bytes.len() <= editr_channel::max_request(name),
        "Message too large"
    );
    let wait = std::time::Duration::from_secs_f64(wait.max(0.0));
    let body = match editr_channel::request(name, &bytes, wait) {
        Ok(Some(body)) => body,
        Ok(None) => return Ok(None),
        Err(Error::Denied) => bail!(
            "This process is not allowed to reach WavR, usually because it runs inside a sandbox. \
             The room may still be live. Call WavR through EditR's MCP server (editr-engine mcp) \
             registered in your AI client, not from a sandboxed shell."
        ),
        Err(Error::Busy) => {
            bail!("The WavR room is live but did not accept the connection. Try again.")
        }
        Err(Error::NoReply) => bail!("WavR did not reply. Read the board before retrying a post."),
        Err(Error::Impostor) => bail!(
            "Another user on this PC opened EditR's channel, so nothing was sent. Ask the owner to restart EditR."
        ),
        Err(Error::TooLarge) => bail!("Invalid WavR reply"),
        Err(Error::Io(e)) => return Err(e.into()),
    };
    let result: Value = serde_json::from_slice(&body)?;
    ensure!(
        result.get("error").is_none(),
        "{}",
        result["error"].as_str().unwrap_or("WavR unavailable")
    );
    Ok(Some(result))
}
#[cfg(not(any(target_os = "macos", windows)))]
pub fn request(_: &str, _: Value) -> Result<Value> {
    anyhow::bail!("The EditR chat needs EditR on macOS or Windows")
}
#[cfg(not(any(target_os = "macos", windows)))]
pub fn send(_: &str, _: Value, _: f64) -> Result<Value> {
    anyhow::bail!("EditR's app channel needs macOS or Windows")
}
#[cfg(not(any(target_os = "macos", windows)))]
pub fn send_open(_: &str, _: Value, _: f64) -> Result<Option<Value>> {
    Ok(None)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn lookup_errors_name_the_cause() {
        assert!(super::describe_lookup(1102).starts_with("No live EditR chat"));
        // 1100 is BOOTSTRAP_NOT_PRIVILEGED, which a sandbox returns for a live room.
        let denied = super::describe_lookup(1100);
        assert!(denied.contains("not allowed") && denied.contains("1100"));
    }
}
