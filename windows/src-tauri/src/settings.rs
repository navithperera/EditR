//! The app's own settings (style, appearance, editor, atlas and so on), the Windows counterpart of
//! the Mac app's `UserDefaults`. They live in `app-settings.json` in EditR's support folder, with
//! the same key names as on the Mac. The engine's settings stay in the engine's config.
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// EditR's support folder: `EDITR_SUPPORT_DIR` when set, else `%APPDATA%\EditR`, as the engine
/// decides, so tests never touch the owner's settings.
pub fn support_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("EDITR_SUPPORT_DIR") {
        return PathBuf::from(dir);
    }
    std::env::var_os("APPDATA")
        .map(|dir| PathBuf::from(dir).join("EditR"))
        .unwrap_or_else(|| PathBuf::from("EditR"))
}

pub fn file(dir: &Path) -> PathBuf {
    dir.join("app-settings.json")
}

/// The saved settings, or none when there's no file yet or it can't be read.
pub fn load(dir: &Path) -> Map<String, Value> {
    std::fs::read(file(dir))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|value| match value {
            Value::Object(map) => Some(map),
            _ => None,
        })
        .unwrap_or_default()
}

/// Save every setting: written to a temporary file, then moved over the old one.
pub fn save(dir: &Path, settings: &Map<String, Value>) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let bytes = serde_json::to_vec_pretty(settings)?;
    let temporary = dir.join("app-settings.json.new");
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, file(dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn settings_round_trip_and_survive_damage() {
        let dir = tempfile::TempDir::new().unwrap();
        assert!(load(dir.path()).is_empty());
        let mut settings = Map::new();
        settings.insert("style".into(), json!("folio"));
        settings.insert("accentRGB".into(), json!(-1));
        save(dir.path(), &settings).unwrap();
        save(dir.path(), &settings).unwrap();
        assert_eq!(load(dir.path()), settings);
        std::fs::write(file(dir.path()), "not json").unwrap();
        assert!(load(dir.path()).is_empty());
    }
}
