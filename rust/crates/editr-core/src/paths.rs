//! Vault-relative path handling shared by note and protocol operations.
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

pub fn checked_path(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    if relative.as_os_str().is_empty() {
        return Err(io::Error::new(ErrorKind::InvalidInput, "Empty vault path"));
    }
    let mut result = root.canonicalize()?;
    for part in relative.components() {
        let Component::Normal(name) = part else {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "Expected a relative vault path",
            ));
        };
        if name.eq_ignore_ascii_case(".git") {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "Reserved Git path",
            ));
        }
        result.push(name);
        match fs::symlink_metadata(&result) {
            Ok(m) if m.is_symlink() => {
                return Err(io::Error::new(
                    ErrorKind::PermissionDenied,
                    "Symlink in vault path",
                ));
            }
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn checks_existing_and_missing_components() {
        let root = std::env::temp_dir().join(format!("editr-path-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        symlink("/", root.join("outside")).unwrap();
        for bad in [
            "",
            "../note.md",
            "/note.md",
            "outside/new/file.md",
            ".Git/config",
        ] {
            assert!(checked_path(&root, Path::new(bad)).is_err(), "{bad}");
        }
        assert_eq!(
            checked_path(&root, Path::new("knowledge/new.md")).unwrap(),
            root.canonicalize().unwrap().join("knowledge/new.md")
        );
        fs::remove_dir_all(root).unwrap();
    }
}
