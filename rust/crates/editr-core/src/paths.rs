//! Vault-relative path handling shared by note and protocol operations.
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

pub fn checked_path(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    if relative.as_os_str().is_empty() {
        return Err(io::Error::new(ErrorKind::InvalidInput, "Empty vault path"));
    }
    let mut result = crate::platform::canonicalize(root)?;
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
        if cfg!(windows) && !portable_name(&name.to_string_lossy()) {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "Names can't contain < > : \" | ? * or end in a dot or space, and can't be a device name such as CON",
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

/// A vault-relative path as EditR writes it everywhere (index, history, proposals, replies): its
/// parts joined with `/` on every system, so one vault reads the same on macOS and Windows.
pub fn slash_path(rel: &Path) -> io::Result<String> {
    let mut out = String::new();
    for part in rel.components() {
        let Component::Normal(name) = part else {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "Expected a relative vault path",
            ));
        };
        let name = name
            .to_str()
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "Invalid UTF-8 path"))?;
        if !out.is_empty() {
            out.push('/');
        }
        out.push_str(name);
    }
    Ok(out)
}

/// Whether Windows stores a file name exactly as given. It reads `name:stream` as a hidden
/// stream of `name`, drops trailing dots and spaces, and treats `CON`, `NUL`, `COM1` and the like
/// as devices, whatever the extension, so such names could reach another file or no file.
pub fn portable_name(name: &str) -> bool {
    const DEVICES: [&str; 22] = [
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
        "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end()
        .to_lowercase();
    !name.is_empty()
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c < ' ' || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\\'))
        && !DEVICES.contains(&stem.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A link inside the vault that points outside it: a symlink where the system allows one,
    /// else (Windows without Developer Mode) a directory junction.
    fn link_outside(link: &Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink("/", link).unwrap();
        #[cfg(windows)]
        if std::os::windows::fs::symlink_dir("C:\\", link).is_err() {
            let status = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg("C:\\")
                .status()
                .unwrap();
            assert!(status.success(), "mklink /J failed");
        }
    }

    #[test]
    fn checks_existing_and_missing_components() {
        let root = std::env::temp_dir().join(format!("editr-path-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        link_outside(&root.join("outside"));
        for bad in [
            "",
            "../note.md",
            "/note.md",
            "outside/new/file.md",
            ".Git/config",
        ] {
            assert!(checked_path(&root, Path::new(bad)).is_err(), "{bad}");
        }
        #[cfg(windows)]
        for bad in [
            "C:/note.md",
            "knowledge/note.md:hidden",
            "knowledge/note.md.",
            "knowledge/note.md ",
            "knowledge/CON.md",
            "nul",
            "knowledge/a|b.md",
        ] {
            assert!(checked_path(&root, Path::new(bad)).is_err(), "{bad}");
        }
        assert_eq!(
            checked_path(&root, Path::new("knowledge/new.md")).unwrap(),
            crate::platform::canonicalize(&root)
                .unwrap()
                .join("knowledge/new.md")
        );
        // Removing a link removes the link, not what it points to.
        #[cfg(windows)]
        fs::remove_dir(root.join("outside")).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn slash_paths() {
        let rel = Path::new("knowledge").join("people").join("Ana.md");
        assert_eq!(slash_path(&rel).unwrap(), "knowledge/people/Ana.md");
        assert!(slash_path(Path::new("../x.md")).is_err());
    }

    #[test]
    fn portable_names() {
        for good in [
            "core.md",
            "Console notes.md",
            "a.b.c.md",
            "Comet 1.md",
            "con-man.md",
        ] {
            assert!(portable_name(good), "{good}");
        }
        for bad in [
            "",
            "a:b.md",
            "trailing.",
            "space ",
            "CON",
            "con.md",
            "Lpt3.txt",
            "a*b",
        ] {
            assert!(!portable_name(bad), "{bad}");
        }
    }
}
