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
/// Whether an app's name shows everything it holds: no control characters, and nothing invisible
/// or unusual in width that would let two names look the same. As the Mac's `AskCenter.plain`.
pub fn plain_name(name: &str) -> bool {
    !name.chars().any(|c| {
        c.is_control()
            || matches!(c as u32,
                0xA0 | 0xAD | 0x34F | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x115F..=0x1160
                | 0x1680 | 0x17B4..=0x17B5 | 0x180B..=0x180F | 0x2000..=0x200F | 0x2028..=0x202F
                | 0x205F..=0x206F | 0x2800 | 0x3000 | 0x3164 | 0xE000..=0xF8FF | 0xFE00..=0xFE0F
                | 0xFEFF | 0xFFA0 | 0xFFF0..=0xFFFB | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A
                | 0xE0000..=0x10FFFF)
    })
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
    fn names_hide_nothing() {
        for good in ["Spectralyzer", "My App 2", "Café – Notes", "アプリ"] {
            assert!(plain_name(good), "{good}");
        }
        for bad in [
            "A\nB",
            "App\u{200B}",
            "App\u{AD}",
            "\u{202E}ppA",
            "App\u{A0}",
            "App\u{FE0F}",
            "App\u{3164}",
            "App\u{2800}",
            "App\u{E0041}",
        ] {
            assert!(!plain_name(bad), "{bad:?}");
        }
    }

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
