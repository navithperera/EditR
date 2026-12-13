//! Runtime configuration for the EditR command-line engine and MCP process.
use std::path::PathBuf;
pub fn support_directory() -> anyhow::Result<PathBuf> {
    if let Some(path) = std::env::var_os("EDITR_SUPPORT_DIR") {
        return Ok(PathBuf::from(path));
    }
    let directory =
        std::env::var_os("HOME").ok_or_else(|| anyhow::anyhow!("Home directory unavailable"))?;
    Ok(PathBuf::from(directory).join("Library/Application Support/EditR"))
}
pub mod access;
mod atlas;
pub mod audit;
pub mod chats;
pub mod commands;
pub mod confirm;
pub mod connections;
pub mod dates;
pub mod detail;
pub mod migrate;
pub mod near;
pub mod note;
pub mod organize;
pub mod outline;
pub mod overview;
pub mod permissions;
pub mod reorganize;
pub mod sections;
pub mod split;
pub mod status;
pub mod transfer;
