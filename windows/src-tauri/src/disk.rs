//! Free space on a disk, checked before big downloads.
use std::path::Path;

/// Room kept free after a download, so Windows and EditR's history keep working.
const MARGIN: u64 = 2 << 30;

/// Bytes free for this user on the disk holding `path` (or its nearest existing folder). None
/// when Windows can't say.
fn free(path: &Path) -> Option<u64> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::HSTRING;
    let folder = path.ancestors().find(|p| p.is_dir())?;
    let mut bytes = 0u64;
    // SAFETY: a null-terminated path, and one out pointer that outlives the call.
    unsafe {
        GetDiskFreeSpaceExW(
            &HSTRING::from(folder.as_os_str()),
            Some(&mut bytes),
            None,
            None,
        )
    }
    .ok()?;
    Some(bytes)
}

/// Why a download of `bytes` can't start in `folder`, or `Ok` when there's room or Windows can't
/// say how much there is.
pub fn room(name: &str, bytes: u64, folder: &Path) -> Result<(), String> {
    match free(folder) {
        Some(free) => fits(name, bytes, free),
        None => Ok(()),
    }
}

fn fits(name: &str, bytes: u64, free: u64) -> Result<(), String> {
    if bytes == 0 || free >= bytes + MARGIN {
        return Ok(());
    }
    Err(format!(
        "{name} needs {}, with {} to spare, and {} is free. Free up some space first.",
        size(bytes),
        size(MARGIN),
        size(free)
    ))
}

/// A size as people read it, such as "1.2 GB".
fn size(bytes: u64) -> String {
    match bytes as f64 / 1e9 {
        gb if gb >= 1.0 => format!("{gb:.1} GB"),
        gb => format!("{:.0} MB", gb * 1e3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_needs_its_size_and_room_to_spare() {
        assert_eq!(fits("Phi", 3_000_000_000, 6_000_000_000), Ok(()));
        assert_eq!(fits("Phi", 0, 0), Ok(()));
        assert_eq!(
            fits("Phi", 3_000_000_000, 4_000_000_000).unwrap_err(),
            "Phi needs 3.0 GB, with 2.1 GB to spare, and 4.0 GB is free. Free up some space first."
        );
    }

    #[test]
    fn a_folder_not_made_yet_is_measured_by_its_parent() {
        let dir = tempfile::tempdir().unwrap();
        assert!(free(&dir.path().join("models").join("phi")).is_some_and(|b| b > 0));
    }
}
