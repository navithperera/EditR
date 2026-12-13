//! No free-form data crosses this boundary.
use std::{
    fs::{self, OpenOptions},
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;
use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
pub(super) struct Log {
    file: PathBuf,
    id: Uuid,
    start: Instant,
}
const LIMIT: u64 = 256 * 1024;
#[derive(Debug)]
pub(super) enum Event {
    Start,
    Inference,
    Request,
    Approval,
    Refused,
    Input,
    Frame,
    Stopped,
    Finished,
    Failed,
}
impl Log {
    pub(super) fn new(base: &Path) -> Self {
        Self {
            file: base.join("ComputerUse.log"),
            id: Uuid::new_v4(),
            start: Instant::now(),
        }
    }
    pub(super) fn record(&self, event: Event) {
        let mut counts = PROCESS_MEMORY_COUNTERS::default();
        unsafe {
            let _ = GetProcessMemoryInfo(
                GetCurrentProcess(),
                &mut counts,
                size_of::<PROCESS_MEMORY_COUNTERS>() as _,
            );
        }
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let line = format!(
            "{ms} pid={} run={} elapsed_ms={} working_set={} {event:?}\n",
            std::process::id(),
            self.id,
            self.start.elapsed().as_millis(),
            counts.WorkingSetSize
        );
        if let Ok(meta) = fs::symlink_metadata(&self.file)
            && !meta.is_file()
        {
            return;
        }
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&self.file)
        {
            if file
                .metadata()
                .is_ok_and(|m| m.len() + line.len() as u64 > LIMIT)
                && file.set_len(0).is_err()
            {
                return;
            }
            if file.seek(SeekFrom::End(0)).is_ok() {
                let _ = file.write_all(line.as_bytes());
            }
        }
    }
}
#[test]
fn fixed_events_and_truncation() {
    let dir = tempfile::tempdir().unwrap();
    let l = Log::new(dir.path());
    fs::write(&l.file, "private".repeat(40000)).unwrap();
    l.record(Event::Start);
    let s = fs::read_to_string(&l.file).unwrap();
    assert!(
        s.len() < 256
            && !s.contains("private")
            && s.contains("working_set=")
            && s.ends_with(" Start\n")
    );
}
