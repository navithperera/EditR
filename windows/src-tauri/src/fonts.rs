//! DirectWrite supplies installed families. Private faces are loaded in each WebView2 window
//! from bytes, so importing a font never changes the Windows font collection.
use crate::App;
use ring::digest::{SHA256, digest};
use serde::Serialize;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use tauri::{AppHandle, State, ipc::Response};
use tauri_plugin_dialog::DialogExt;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory,
};

const MAX_BYTES: u64 = 32 << 20;
const INVALID: &str = "Choose a readable TrueType or OpenType font.";

#[derive(Serialize)]
pub(crate) struct Font {
    name: String,
    key: String,
}

fn installed() -> windows::core::Result<Vec<Font>> {
    // All strings and COM interfaces are owned and released on this worker.
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let mut collection = None;
        factory.GetSystemFontCollection(&mut collection, true)?;
        let Some(collection) = collection else {
            return Ok(vec![]);
        };
        let mut fonts = Vec::new();
        for i in 0..collection.GetFontFamilyCount() {
            let Ok(names) = collection
                .GetFontFamily(i)
                .and_then(|family| family.GetFamilyNames())
            else {
                continue;
            };
            let Ok(len) = names.GetStringLength(0) else {
                continue;
            };
            let mut buffer = vec![0; len as usize + 1];
            if names.GetString(0, &mut buffer).is_ok() {
                let name = String::from_utf16_lossy(&buffer[..len as usize]);
                fonts.push(Font {
                    key: name.clone(),
                    name,
                });
            }
        }
        fonts.sort_unstable_by(|a, b| a.key.cmp(&b.key));
        fonts.dedup_by(|a, b| a.key == b.key);
        Ok(fonts)
    }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let file = fs::File::open(path).map_err(|_| "EditR couldn’t open this font.")?;
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| INVALID)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Choose a font smaller than 32 MB.".into());
    }
    Ok(bytes)
}

fn describe(bytes: &[u8]) -> Result<Font, String> {
    let ext = match bytes.get(..4) {
        Some(b"OTTO") => "otf",
        Some(b"\x00\x01\x00\x00" | b"true") => "ttf",
        _ => return Err(INVALID.into()),
    };
    let face = ttf_parser::Face::parse(bytes, 0).map_err(|_| INVALID)?;
    let name = face
        .names()
        .into_iter()
        .filter(|n| n.name_id == ttf_parser::name_id::FULL_NAME)
        .filter_map(|n| n.to_string())
        .find(|s| !s.trim().is_empty() && !s.contains(char::is_control))
        .ok_or(INVALID)?;
    let hash: String = digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(Font {
        name,
        key: format!("file:{hash}.{ext}"),
    })
}

fn private_data(dir: &Path, key: &str) -> Result<(Font, Vec<u8>), String> {
    let file = key.strip_prefix("file:").ok_or(INVALID)?;
    if file.len() != 68
        || !matches!(file.get(64..), Some(".ttf" | ".otf"))
        || !file.as_bytes()[..64].iter().all(u8::is_ascii_hexdigit)
    {
        return Err(INVALID.into());
    }
    let path = dir.join(file);
    if !path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err("This font is missing. Add it again or choose another font.".into());
    }
    let bytes = read(&path)?;
    let font = describe(&bytes)?;
    if font.key != key {
        return Err(INVALID.into());
    }
    Ok((font, bytes))
}

fn import(dir: &Path, source: &Path) -> Result<Font, String> {
    let ext = source
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "ttf" | "otf") {
        return Err(INVALID.into());
    }
    let bytes = read(source)?;
    let font = describe(&bytes)?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(&font.key[5..]);
    match fs::File::create_new(&path) {
        Ok(mut file) => {
            if let Err(error) = file.write_all(&bytes) {
                drop(file);
                let _ = fs::remove_file(path);
                return Err(error.to_string());
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            private_data(dir, &font.key)?;
        }
        Err(e) => return Err(e.to_string()),
    }
    Ok(font)
}

#[tauri::command]
pub(crate) async fn interface_fonts(app: State<'_, App>) -> Result<Vec<Font>, String> {
    let mut fonts = installed().map_err(|e| e.to_string())?;
    let dir = app.support.join("Fonts");
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let key = format!("file:{}", entry.file_name().to_string_lossy());
            if let Ok((font, _)) = private_data(&dir, &key) {
                fonts.push(font);
            }
        }
    }
    Ok(fonts)
}

#[tauri::command]
pub(crate) async fn add_font(
    handle: AppHandle,
    app: State<'_, App>,
) -> Result<Option<Font>, String> {
    let Some(path) = handle
        .dialog()
        .file()
        .add_filter("Fonts", &["ttf", "otf"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    import(
        &app.support.join("Fonts"),
        &path.into_path().map_err(|_| INVALID)?,
    )
    .map(Some)
}

#[tauri::command]
pub(crate) async fn font_data(app: State<'_, App>, key: String) -> Result<Response, String> {
    private_data(&app.support.join("Fonts"), &key).map(|(_, bytes)| Response::new(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_font_round_trip_and_missing_copy() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("Fonts");
        let source =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../macos/EditR/Fonts/Newsreader.ttf");
        let font = import(&dir, &source).unwrap();
        assert!(font.name.contains("Newsreader"));
        assert_eq!(import(&dir, &source).unwrap().key, font.key);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(
            private_data(&dir, &font.key).unwrap().1,
            fs::read(source).unwrap()
        );
        let copy = dir.join(&font.key[5..]);
        fs::write(&copy, b"bad").unwrap();
        assert!(private_data(&dir, &font.key).is_err());
        fs::remove_file(copy).unwrap();
        assert!(private_data(&dir, &font.key).is_err());
    }

    #[test]
    fn rejects_invalid_files_and_paths() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("Fonts");
        for name in ["bad.ttf", "bad.otf", "bad.txt"] {
            let path = root.path().join(name);
            fs::write(&path, b"OTTO broken").unwrap();
            assert!(import(&dir, &path).is_err());
        }
        assert!(!dir.exists());
        for key in ["file:../bad.ttf", "file:C:/bad.ttf", "file:é", "Segoe UI"] {
            assert!(private_data(&dir, key).is_err());
        }
    }

    #[test]
    fn windows_supplies_system_fonts() {
        assert!(
            installed()
                .unwrap()
                .iter()
                .any(|font| font.name == "Segoe UI")
        );
    }
}
