//! File details that differ between macOS and Windows.
//!
//! The vault guard ("Protect note files from other apps") is a POSIX mode of 0o444 on macOS and
//! the read-only attribute on Windows. Windows refuses to replace or delete a read-only file, while
//! macOS only checks the folder, so replacing and removing clear the attribute first: EditR's own
//! writes behave the same on both.
use std::fs::{self, Metadata};
use std::io;
use std::path::Path;

/// Give a file EditR's mode: 0o644, 0o600 or 0o444 on macOS; read-only or not on Windows.
pub fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
    }
    #[cfg(not(unix))]
    {
        let mut permissions = fs::metadata(path)?.permissions();
        let readonly = mode & 0o222 == 0;
        if permissions.readonly() != readonly {
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(readonly);
            fs::set_permissions(path, permissions)?;
        }
        Ok(())
    }
}

/// A file's mode as EditR compares it with `Store::mode`. On Windows only read-only is kept, so
/// it reads as 0o444 or 0o644.
pub fn mode(meta: &Metadata) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o777
    }
    #[cfg(not(unix))]
    {
        if meta.permissions().readonly() {
            0o444
        } else {
            0o644
        }
    }
}

/// Modification time (seconds and nanoseconds) and size, which sync compares before reading a
/// file. Windows keeps times to 100 nanoseconds.
pub fn stamp(meta: &Metadata) -> (i64, i64, i64) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        (meta.mtime(), meta.mtime_nsec(), meta.size() as i64)
    }
    #[cfg(not(unix))]
    {
        let (secs, nanos) = match meta.modified() {
            Ok(t) => match t.duration_since(std::time::UNIX_EPOCH) {
                Ok(d) => (d.as_secs() as i64, i64::from(d.subsec_nanos())),
                Err(e) => {
                    let d = e.duration();
                    (-(d.as_secs() as i64), -i64::from(d.subsec_nanos()))
                }
            },
            Err(_) => (0, 0),
        };
        (secs, nanos, meta.len() as i64)
    }
}

/// Before replacing or deleting `path`: on Windows, clear its read-only attribute.
pub fn make_replaceable(path: &Path) -> io::Result<()> {
    #[cfg(not(unix))]
    match fs::metadata(path) {
        Ok(m) if m.permissions().readonly() => set_mode(path, 0o644)?,
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    #[cfg(unix)]
    let _ = path;
    Ok(())
}

/// Delete a file, even one the vault guard made read-only.
pub fn remove_file(path: &Path) -> io::Result<()> {
    make_replaceable(path)?;
    fs::remove_file(path)
}

/// The system's empty file, for Git settings that must point nowhere.
pub const NULL_DEVICE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// Where Git is. macOS: the system's. Windows: MinGit bundled beside the engine, else `git.exe` on
/// `PATH`, else Git for Windows' usual folder.
pub fn git_program() -> std::path::PathBuf {
    #[cfg(windows)]
    {
        let bundled = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.join("git").join("cmd").join("git.exe")));
        let on_path = std::env::var_os("PATH").and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|dir| dir.join("git.exe"))
                .find(|p| p.is_file())
        });
        let installed = std::env::var_os("ProgramFiles")
            .map(|dir| Path::new(&dir).join("Git").join("cmd").join("git.exe"));
        bundled
            .filter(|p| p.is_file())
            .or(on_path)
            .or(installed)
            .unwrap_or_else(|| "git.exe".into())
    }
    #[cfg(not(windows))]
    {
        "/usr/bin/git".into()
    }
}

/// The absolute, resolved form of a path, as `Path::canonicalize`, but on Windows without the
/// `\\?\` prefix when the path doesn't need it, so vault paths read as people write them
/// ("C:\Users\…", "\\server\share\…") in settings, setup code and File Explorer. Every place that
/// compares canonical paths uses this, so they stay comparable. Rust adds the prefix itself when
/// a path is too long for the plain form.
pub fn canonicalize(path: &Path) -> io::Result<std::path::PathBuf> {
    let resolved = path.canonicalize()?;
    #[cfg(windows)]
    {
        if let Some(plain) = plain_path(&resolved) {
            return Ok(plain);
        }
    }
    Ok(resolved)
}

/// `\\?\C:\a` as `C:\a` and `\\?\UNC\server\share\a` as `\\server\share\a`, when every part is
/// an ordinary name that means the same without the prefix.
#[cfg(windows)]
fn plain_path(path: &Path) -> Option<std::path::PathBuf> {
    let text = path.to_str()?;
    let (plain, rest) = if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        (format!(r"\\{rest}"), rest)
    } else {
        let rest = text.strip_prefix(r"\\?\")?;
        let bytes = rest.as_bytes();
        if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || &bytes[1..3] != br":\" {
            return None;
        }
        (rest.to_owned(), &rest[3..])
    };
    rest.split('\\')
        .filter(|part| !part.is_empty())
        .all(crate::paths::portable_name)
        .then(|| plain.into())
}

/// A command for a helper program. On Windows it opens no console window, which a console
/// program started from EditR's window would otherwise get.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn canonical_paths_drop_the_verbatim_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let path = canonicalize(dir.path()).unwrap();
        assert!(!path.to_string_lossy().starts_with(r"\\?\"), "{path:?}");
        assert!(path.is_absolute() && path.is_dir());
        assert_eq!(
            plain_path(Path::new(r"\\?\UNC\server\share\notes")),
            Some(r"\\server\share\notes".into())
        );
        assert_eq!(plain_path(Path::new(r"\\?\C:\a\CON")), None);
        assert_eq!(plain_path(Path::new(r"\\?\C:\a\b.")), None);
        assert_eq!(plain_path(Path::new(r"\\?\Volume{x}\a")), None);
    }

    #[test]
    fn read_only_files_can_be_replaced_and_removed() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("note.md");
        fs::write(&file, "one").unwrap();
        set_mode(&file, 0o444).unwrap();
        assert_eq!(mode(&fs::metadata(&file).unwrap()), 0o444);
        // EditR replaces a note by renaming a new file over it, as `storage::Staged` does.
        let new = dir.path().join("note.md.new");
        fs::write(&new, "two").unwrap();
        make_replaceable(&file).unwrap();
        fs::rename(&new, &file).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "two");
        set_mode(&file, 0o644).unwrap();
        assert_eq!(mode(&fs::metadata(&file).unwrap()), 0o644);
        set_mode(&file, 0o444).unwrap();
        remove_file(&file).unwrap();
        assert!(!file.exists());
        // A missing file is nothing to clear.
        make_replaceable(&file).unwrap();
    }

    #[test]
    fn stamps_change_with_content() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("note.md");
        fs::write(&file, "one").unwrap();
        let before = stamp(&fs::metadata(&file).unwrap());
        assert_eq!(before.2, 3);
        assert!(before.0 > 1_600_000_000);
        fs::write(&file, "three").unwrap();
        assert_eq!(stamp(&fs::metadata(&file).unwrap()).2, 5);
    }
}
