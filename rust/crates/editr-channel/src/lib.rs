//! EditR's local request and reply channel on Windows: named pipes between `editr-engine` and the
//! EditR app.
//!
//! On macOS the same requests travel over CFMessagePort (see `editr-engine/src/wavr.rs`). Here a
//! port such as `com.editr.permissions` becomes the pipe `\\.\pipe\com.editr.permissions.<SID>`,
//! named for the signed-in user. The pipe is owned by that user, its DACL allows only that user,
//! remote clients are rejected, and a client checks the owner before sending, so another user on
//! the PC can neither reach EditR nor pose as it. Sandboxed processes (AppContainers) aren't in
//! the DACL either, as macOS refuses them the port.
//!
//! Each connection carries one request and one reply, each a little-endian `u32` length and that
//! many bytes of JSON. Requests are at most [`MAX_REQUEST`] bytes and replies at most
//! [`MAX_REPLY`], as on macOS.
#![cfg_attr(not(windows), allow(dead_code))]

/// The largest request a client may send.
pub const MAX_REQUEST: usize = 16_384;
/// The port where connected apps ask the owner's AIs, and its largest request: a whole question
/// of [`ASK_MESSAGE`] bytes, however JSON has to write it.
pub const ASK_PORT: &str = "com.editr.ask";
pub const ASK_MESSAGE: usize = 24_000;
pub const ASK_REQUEST: usize = 160_000;
/// The largest request a port takes.
pub fn max_request(port: &str) -> usize {
    if port == ASK_PORT || port.starts_with("com.editr.ask.") {
        ASK_REQUEST
    } else {
        MAX_REQUEST
    }
}
/// The largest reply a server may send.
pub const MAX_REPLY: usize = 3_000_000;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(test)]
mod limits {
    use super::*;

    #[test]
    fn only_the_ask_port_takes_long_requests() {
        assert_eq!(max_request("com.editr.permissions"), MAX_REQUEST);
        assert_eq!(max_request("com.editr.wavr.1"), MAX_REQUEST);
        assert_eq!(max_request("com.editr.asking"), MAX_REQUEST);
        assert_eq!(max_request(ASK_PORT), ASK_REQUEST);
        // Six bytes is the longest JSON writes any byte of a message.
        const { assert!(ASK_MESSAGE * 6 < ASK_REQUEST) };
    }
}
