//! Snapshots: the memory folder and its whole history in one archive, in a folder the owner
//! chooses away from the Mac's own disk, so a failed or full disk can't take both. Restoring
//! unpacks a snapshot into an empty folder to open as a memory folder; nothing is overwritten.
//!
//! An archive is a gzipped tar (`tar` ships with macOS and Windows) holding the memory folder's
//! files and `history.bundle`, a Git bundle of the history that `git clone` can read.

use anyhow::{Context, Result, bail, ensure};
use editr_core::{platform, storage::Store};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

const PREFIX: &str = "EditR snapshot ";
const SUFFIX: &str = ".tar.gz";
const BUNDLE: &str = "history.bundle";
/// A Git repository the owner keeps in the memory folder, as some Obsidian setups do, stays out
/// of snapshots, and out of what is restored from older ones: EditR keeps history outside the
/// folder. Both GNU tar and the bsdtar of macOS and Windows match the name at any depth.
const NO_GIT: &str = "--exclude=.git";

/// Snapshots in `folder`, newest first.
fn snapshots(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder)
        .with_context(|| format!("Couldn't open {}", folder.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(PREFIX) && n.ends_with(SUFFIX))
        })
        .collect();
    // Names carry the time, so newest sorts last.
    found.sort();
    found.reverse();
    Ok(found)
}

fn tar(args: &[&std::ffi::OsStr]) -> Result<()> {
    let out = platform::command("tar")
        .args(args)
        .output()
        .context("Couldn't run tar")?;
    ensure!(
        out.status.success(),
        "tar: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(())
}

/// Write a snapshot into `folder` and keep the newest `keep`.
pub fn create(s: &Store, folder: &Path, keep: usize) -> Result<Value> {
    let root = s.root()?.to_owned();
    ensure!(folder.is_dir(), "Choose a folder for snapshots first");
    // Plain Windows paths: Git can't write to one that starts with `\\?\`.
    let folder = platform::canonicalize(folder)?;
    ensure!(
        !folder.starts_with(platform::canonicalize(&root)?),
        "Keep snapshots outside the memory folder"
    );
    let staging = folder.join(format!(".editr-snapshot-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&staging)?;
    let result = (|| -> Result<Value> {
        let mut parts: Vec<&std::ffi::OsStr> = vec![];
        let history = s.data()?.join("shadow.git/HEAD").exists();
        let bundle = staging.join(BUNDLE);
        if history {
            s.git(&[
                "bundle",
                "create",
                bundle.to_str().context("Path")?,
                "--all",
            ])?;
            parts.extend(["-C".as_ref(), staging.as_os_str(), BUNDLE.as_ref()]);
        }
        // Milliseconds keep snapshots made in quick succession in order by name.
        let stamp = chrono::Local::now()
            .format("%Y-%m-%d %H%M%S-%3f")
            .to_string();
        // Two in the same second get a number, so neither replaces the other.
        let name = (1..)
            .map(|n| match n {
                1 => format!("{PREFIX}{stamp}{SUFFIX}"),
                n => format!("{PREFIX}{stamp} {n}{SUFFIX}"),
            })
            .find(|name| !folder.join(name).exists())
            .context("No free name")?;
        let partial = staging.join("archive.part");
        let mut args: Vec<&std::ffi::OsStr> =
            vec!["-czf".as_ref(), partial.as_os_str(), NO_GIT.as_ref()];
        args.extend(parts);
        args.extend(["-C".as_ref(), root.as_os_str(), ".".as_ref()]);
        tar(&args)?;
        let dest = folder.join(&name);
        fs::rename(&partial, &dest)?;
        let bytes = fs::metadata(&dest)?.len();
        let mut removed = 0;
        for old in snapshots(&folder)?.into_iter().skip(keep.max(1)) {
            fs::remove_file(old)?;
            removed += 1;
        }
        Ok(json!({"file": dest, "bytes": bytes, "history": history, "removed": removed}))
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}

pub fn list(folder: &Path) -> Result<Value> {
    Ok(json!(
        snapshots(folder)?
            .into_iter()
            .map(|p| {
                let bytes = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_owned();
                // "2026-12-19 143005": the date and time, without the milliseconds.
                let when: String = name.trim_start_matches(PREFIX).chars().take(17).collect();
                json!({"file": p, "when": when, "bytes": bytes})
            })
            .collect::<Vec<_>>()
    ))
}

/// Unpack `file` into the empty folder `dest`. The history bundle goes beside it, as
/// `<dest>.history.bundle`, since a memory folder never holds Git files.
pub fn restore(file: &Path, dest: &Path) -> Result<Value> {
    ensure!(file.is_file(), "Couldn't find {}", file.display());
    if dest.exists() {
        ensure!(
            fs::read_dir(dest)?.next().is_none(),
            "Choose an empty folder to restore into"
        );
    } else {
        fs::create_dir_all(dest)?;
    }
    tar(&[
        "-xzf".as_ref(),
        file.as_os_str(),
        NO_GIT.as_ref(),
        "-C".as_ref(),
        dest.as_os_str(),
    ])?;
    // A snapshot never holds paths outside itself, but check what came out anyway.
    for entry in fs::read_dir(dest)? {
        let name = entry?.file_name();
        if name == ".git" || name.to_string_lossy().ends_with(".sqlite") {
            bail!("The snapshot holds files a memory folder can't have");
        }
    }
    let inside = dest.join(BUNDLE);
    let history = if inside.is_file() {
        let mut beside = dest.as_os_str().to_owned();
        beside.push(".history.bundle");
        let beside = PathBuf::from(beside);
        fs::rename(&inside, &beside)?;
        Some(beside)
    } else {
        None
    };
    Ok(json!({"folder": dest, "history": history}))
}
