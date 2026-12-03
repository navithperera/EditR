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
/// The largest reply a server may send.
pub const MAX_REPLY: usize = 3_000_000;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
