use crate::storage::{INBOX_FOLDERS, MEMORY_FOLDERS, Store, cloud};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io::Read, path::Path};
fn snapshot(
    root: &Path,
    dest: Option<&Path>,
    memories_only: bool,
) -> Result<BTreeMap<std::path::PathBuf, [u8; 32]>> {
    let mut dirs = vec![root.to_owned()];
    let mut entries = BTreeMap::new();
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir)? {
            let e = entry?;
            let p = e.path();
            let rel = p.strip_prefix(root)?;
            let ty = e.file_type()?;
            if memories_only && dir == root {
                let name = e.file_name();
                let name = name.to_string_lossy();
                if !MEMORY_FOLDERS.contains(&name.as_ref())
                    && !matches!(
                        name.as_ref(),
                        "_inbox"
                            | ".editrignore"
                            | "AGENTS.md"
                            | crate::provenance::FOLDER
                            | crate::storage::CHATS
                    )
                {
                    continue;
                }
            }
            ensure!(
                ty.is_dir() || ty.is_file(),
                "Resolve symlinks and special files before moving: {}",
                rel.display()
            );
            ensure!(
                !e.file_name().eq_ignore_ascii_case(".git"),
                "Move the embedded Git repository outside the vault first"
            );
            if ty.is_dir() {
                if let Some(d) = dest {
                    fs::create_dir(d.join(rel))?
                }
                dirs.push(p);
                continue;
            }
            if let Some(d) = dest {
                fs::copy(&p, d.join(rel))?;
            }
            let mut file = fs::File::open(p.as_path())?;
            let mut digest = Sha256::new();
            let mut buf = [0; 65536];
            loop {
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                digest.update(&buf[..n]);
            }
            entries.insert(rel.to_owned(), digest.finalize().into());
        }
    }
    Ok(entries)
}
impl Store {
    pub fn relocate(&mut self, dest: &Path) -> Result<()> {
        self.relocate_to(dest, false)
    }
    pub fn relocate_memories(&mut self, dest: &Path) -> Result<()> {
        self.relocate_to(dest, true)
    }
    fn relocate_to(&mut self, dest: &Path, memories_only: bool) -> Result<()> {
        let old = self.root()?.to_owned();
        let parent = dest.parent().context("Destination requires a parent")?;
        let parent = crate::platform::canonicalize(parent)?;
        let dest = parent.join(
            dest.file_name()
                .context("Destination folder name missing")?,
        );
        let home = crate::platform::canonicalize(&self.home)?;
        ensure!(
            !dest.starts_with(&old)
                && !old.starts_with(&dest)
                && !dest.starts_with(&home)
                && !home.starts_with(&dest),
            "Choose a folder outside the current vault and outside EditR's Application Support folder"
        );
        ensure!(
            !dest.exists()
                || (dest.is_dir()
                    && !fs::symlink_metadata(&dest)?.is_symlink()
                    && fs::read_dir(&dest)?.next().is_none()),
            "Choose an empty folder or create a new one for your memories"
        );
        let temp = tempfile::Builder::new()
            .prefix(".editr-move-")
            .tempdir_in(&parent)?;
        let source = snapshot(&old, Some(temp.path()), memories_only)?;
        ensure!(
            source == snapshot(temp.path(), None, memories_only)?
                && source == snapshot(&old, None, memories_only)?,
            "Files changed while copying"
        );
        for dir in MEMORY_FOLDERS.into_iter().chain(INBOX_FOLDERS) {
            fs::create_dir_all(temp.path().join(dir))?;
        }
        let id = self.vault()?.id;
        fs::rename(temp.path(), &dest)?;
        let previous = self.config.clone();
        let v = self.config.vaults.iter_mut().find(|v| v.id == id).unwrap();
        v.path = dest.clone();
        v.is_cloud_synced = cloud(&dest);
        if v.is_cloud_synced {
            self.config.lock_memory_files = false;
        }
        if let Err(e) = self
            .configure()
            .and_then(|_| self.sync("user: relocate vault"))
        {
            self.config = previous;
            self.save()?;
            return Err(e.context("Verified destination retained; original vault is active"));
        }
        Ok(())
    }
    pub fn restore(&self, revision: &str, path: &str) -> Result<()> {
        self.note_path(path)?;
        ensure!(
            (7..=64).contains(&revision.len()) && revision.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid revision"
        );
        let bytes = if self
            .git(&["ls-tree", "-z", revision, "--", path])?
            .stdout
            .is_empty()
        {
            let deleted = self.git(&[
                "diff-tree",
                "--no-commit-id",
                "--diff-filter=D",
                "--name-only",
                "-r",
                "-z",
                revision,
                "--",
                path,
            ])?;
            ensure!(
                !deleted.stdout.is_empty(),
                "Path absent in selected revision"
            );
            self.git(&["show", &format!("{revision}^:{path}")])?.stdout
        } else {
            self.historic(revision, path)?
        };
        let content = String::from_utf8(bytes)?;
        self.user_write(
            path,
            Some(&content),
            &format!("user: restore {path} from {revision}"),
        )?;
        Ok(())
    }
}
