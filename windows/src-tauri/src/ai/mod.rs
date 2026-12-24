//! The AIs EditR runs itself (Phase 5): the command-line AI apps and LM Studio, the MixR council,
//! chats, permission requests, Reorganize and DreamR. The logic lives here in Rust rather than in
//! the window, because named pipes, phones and the tray all reach it while the window may be
//! closed; the window shows its state and sends the owner's actions.
pub mod app;
pub mod ask;
pub mod asks;
pub mod claude_models;
pub mod council;
pub mod dreamr;
pub mod hub;
mod job;
pub mod levels;
pub mod lmstudio;
pub mod permissions;
pub mod phone;
pub mod reorganize;
pub mod room;
pub mod setup;
pub mod studio;
pub mod tools;
pub mod usage;

/// A new lowercase UUID (version 4), for room codes, sessions and requests.
pub fn uuid() -> String {
    crate::companion::devices::uuid()
}
