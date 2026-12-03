//! A Windows Job Object that stops a whole process tree when it's dropped. Codex and Claude Code
//! installed through npm run as `node`, which starts the real program as its own child; stopping
//! `node` alone would leave that child running after a timeout or Stop.
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::core::PCWSTR;

pub struct Job(HANDLE);

// SAFETY: a job handle can be used and closed from any thread.
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    /// A job holding `process` (a raw process handle), whose processes all stop with it.
    pub fn holding(process: std::os::windows::io::RawHandle) -> Option<Job> {
        // SAFETY: the job is created, configured and given the process; on any failure the
        // handle is closed and None returned.
        unsafe {
            let job = CreateJobObjectW(None, PCWSTR::null()).ok()?;
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let configured = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .is_ok()
                && AssignProcessToJobObject(job, HANDLE(process)).is_ok();
            if !configured {
                let _ = CloseHandle(job);
                return None;
            }
            Some(Job(job))
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and closed once; closing it stops every process in the job.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
