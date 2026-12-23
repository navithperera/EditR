//! Runtime configuration for the EditR command-line engine and MCP process.
use std::path::PathBuf;
pub fn support_directory() -> anyhow::Result<PathBuf> {
    if let Some(path) = std::env::var_os("EDITR_SUPPORT_DIR") {
        return Ok(PathBuf::from(path));
    }
    // Windows: %APPDATA%\EditR, beside other apps' settings in the owner's profile.
    #[cfg(windows)]
    {
        let directory = std::env::var_os("APPDATA")
            .ok_or_else(|| anyhow::anyhow!("The APPDATA folder is unavailable"))?;
        Ok(PathBuf::from(directory).join("EditR"))
    }
    #[cfg(not(windows))]
    {
        let directory = std::env::var_os("HOME")
            .ok_or_else(|| anyhow::anyhow!("Home directory unavailable"))?;
        Ok(PathBuf::from(directory).join("Library/Application Support/EditR"))
    }
}
/// The owner's home folder, where AI apps keep their settings: `HOME` on macOS, the user profile
/// on Windows (where Node-based apps such as Claude Code and Codex look).
pub fn home_directory() -> Option<PathBuf> {
    if cfg!(windows) {
        ["USERPROFILE", "HOME"]
            .iter()
            .find_map(|name| std::env::var_os(name).filter(|v| !v.is_empty()))
            .map(PathBuf::from)
    } else {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}
pub mod access;
mod atlas;
pub mod audit;
pub mod backup;
pub mod chats;
mod code;
pub mod commands;
pub mod confirm;
pub mod connections;
pub mod dates;
pub mod detail;
pub mod doctor;
pub mod migrate;
pub mod near;
pub mod note;
pub mod organize;
pub mod outline;
pub mod overview;
pub mod permissions;
mod plugins;
pub mod questions;
pub mod recall;
pub mod reorganize;
mod route;
pub mod secrets;
pub mod sections;
mod skills;
pub mod split;
pub mod status;
pub mod transfer;

/// What messages call this computer: "Mac" on a Mac, "PC" on Windows.
pub const THIS_KIND: &str = if cfg!(target_os = "macos") {
    "Mac"
} else {
    "PC"
};
/// What messages call another computer, which may be a Mac or a PC: "Mac" on a Mac, as before,
/// and "computer" elsewhere.
pub const OTHER_KIND: &str = if cfg!(target_os = "macos") {
    "Mac"
} else {
    "computer"
};
mod turn;

mod jobs;
mod projects;
