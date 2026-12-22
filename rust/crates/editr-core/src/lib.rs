//! Storage and review operations for EditR Markdown vaults.
pub const VAULT_PROTOCOL: &str = include_str!("../resources/vault/AGENTS.md");
/// Earlier shipped protocols, upgraded automatically when a vault still has one unedited.
pub const PREVIOUS_PROTOCOLS: [&str; 5] = [
    include_str!("../resources/vault/AGENTS-0.2.0.md"),
    include_str!("../resources/vault/AGENTS-0.2.2.md"),
    include_str!("../resources/vault/AGENTS-0.3.0.md"),
    include_str!("../resources/vault/AGENTS-0.5.1.md"),
    include_str!("../resources/vault/AGENTS-0.5.2.md"),
];
pub const DEFAULT_IGNORE: &str = include_str!("../resources/vault/.editrignore");
pub mod chat_log;
pub mod embed;
pub mod map;
pub mod paths;
pub mod platform;
pub mod protocol;
pub mod provenance;
mod relocate;
pub mod review;
pub mod statement;
pub mod storage;
