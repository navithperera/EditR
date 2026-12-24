use crate::{MAX_REPLY, max_request};
use std::ffi::c_void;
use std::fmt;
use std::io;
use std::ptr::{null, null_mut};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING,
    ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE, LocalFree, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, OWNER_SECURITY_INFORMATION, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_TYPE_PIPE,
    FlushFileBuffers, GetFileType, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile,
    SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows_sys::Win32::System::Console::{GetStdHandle, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE};
use windows_sys::Win32::System::IO::{
    CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    WaitNamedPipeW,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, INFINITE, OpenProcessToken, SetEvent, WaitForMultipleObjects,
};

/// Why a request didn't get a reply.
#[derive(Debug)]
pub enum Error {
    /// The pipe exists but this process may not open it, usually because it runs in a sandbox.
    Denied,
    /// Every instance of the pipe stayed busy for a second.
    Busy,
    /// The server didn't reply in time, or closed the connection.
    NoReply,
    /// The pipe isn't owned by this user, so it isn't EditR's.
    Impostor,
    /// The request or reply is empty or over the size limit.
    TooLarge,
    Io(io::Error),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Denied => write!(f, "This process isn't allowed to reach EditR"),
            Error::Busy => write!(f, "EditR is busy; try again"),
            Error::NoReply => write!(f, "EditR didn't reply"),
            Error::Impostor => write!(f, "The channel isn't EditR's: another user opened it"),
            Error::TooLarge => write!(f, "The message is empty or too large"),
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}
impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

/// An owned Windows handle, closed when dropped.
struct Handle(HANDLE);
// Handles are process-wide; each is used by one thread at a time.
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}
fn checked(handle: HANDLE) -> io::Result<Handle> {
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        Err(io::Error::last_os_error())
    } else {
        Ok(Handle(handle))
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
/// Memory Windows allocated with LocalAlloc, freed when dropped.
struct Local(*mut c_void);
unsafe impl Send for Local {}
unsafe impl Sync for Local {}
impl Drop for Local {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { LocalFree(self.0) };
        }
    }
}
/// A SID as text, such as `S-1-5-21-…`.
unsafe fn sid_text(sid: *mut c_void) -> io::Result<String> {
    let mut text: *mut u16 = null_mut();
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let owned = Local(text.cast());
    let mut len = 0;
    while unsafe { *text.add(len) } != 0 {
        len += 1;
    }
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, len) });
    drop(owned);
    Ok(s)
}

/// The signed-in user's SID, as text.
pub fn user_sid() -> io::Result<&'static str> {
    static SID: OnceLock<String> = OnceLock::new();
    if let Some(sid) = SID.get() {
        return Ok(sid);
    }
    let mut token = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = Handle(token);
    let mut len = 0;
    unsafe { GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut len) };
    // u64 storage keeps TOKEN_USER's pointer field aligned.
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    if unsafe { GetTokenInformation(token.0, TokenUser, buf.as_mut_ptr().cast(), len, &mut len) }
        == 0
    {
        return Err(io::Error::last_os_error());
    }
    let user = unsafe { &*(buf.as_ptr() as *const TOKEN_USER) };
    let sid = unsafe { sid_text(user.User.Sid) }?;
    Ok(SID.get_or_init(|| sid))
}

/// The pipe for a port, such as `\\.\pipe\com.editr.permissions.S-1-5-21-…`.
pub fn pipe_name(port: &str) -> io::Result<String> {
    if port.is_empty() || port.contains(['\\', '/']) || port.len() > 160 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid port name",
        ));
    }
    Ok(format!(r"\\.\pipe\{port}.{}", user_sid()?))
}

/// Whether stdin and stdout are both pipes, as they are when an AI app runs `editr-engine mcp`.
/// A host could redirect them through ordinary files, which WavR refuses.
pub fn stdio_is_pipe() -> bool {
    unsafe {
        GetFileType(GetStdHandle(STD_INPUT_HANDLE)) == FILE_TYPE_PIPE
            && GetFileType(GetStdHandle(STD_OUTPUT_HANDLE)) == FILE_TYPE_PIPE
    }
}

/// One overlapped read or write on `handle`, waiting up to `wait`. On timeout the operation is
/// cancelled and `NoReply` returned.
fn transfer(
    handle: &Handle,
    event: &Handle,
    wait: Duration,
    start: impl FnOnce(*mut OVERLAPPED) -> i32,
) -> Result<u32, Error> {
    let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
    ov.hEvent = event.0;
    if start(&mut ov) == 0 {
        let e = unsafe { GetLastError() };
        if e == ERROR_BROKEN_PIPE {
            return Err(Error::NoReply);
        }
        if e != ERROR_IO_PENDING {
            return Err(io::Error::from_raw_os_error(e as i32).into());
        }
    }
    let mut n = 0;
    let ms = wait.as_millis().min(u128::from(INFINITE - 1)) as u32;
    if unsafe { GetOverlappedResultEx(handle.0, &ov, &mut n, ms, 0) } != 0 {
        return Ok(n);
    }
    let e = unsafe { GetLastError() };
    if e == WAIT_TIMEOUT {
        unsafe {
            CancelIoEx(handle.0, &ov);
            GetOverlappedResult(handle.0, &ov, &mut n, 1);
        }
        return Err(Error::NoReply);
    }
    if e == ERROR_BROKEN_PIPE {
        return Err(Error::NoReply);
    }
    Err(io::Error::from_raw_os_error(e as i32).into())
}
fn write_all(handle: &Handle, event: &Handle, bytes: &[u8], wait: Duration) -> Result<(), Error> {
    let mut sent = 0;
    while sent < bytes.len() {
        let rest = &bytes[sent..];
        let n = transfer(handle, event, wait, |ov| unsafe {
            WriteFile(handle.0, rest.as_ptr(), rest.len() as u32, null_mut(), ov)
        })?;
        if n == 0 {
            return Err(Error::NoReply);
        }
        sent += n as usize;
    }
    Ok(())
}
fn read_exact(
    handle: &Handle,
    event: &Handle,
    buf: &mut [u8],
    wait: Duration,
) -> Result<(), Error> {
    let mut got = 0;
    while got < buf.len() {
        let rest = &mut buf[got..];
        let n = transfer(handle, event, wait, |ov| unsafe {
            ReadFile(
                handle.0,
                rest.as_mut_ptr(),
                rest.len() as u32,
                null_mut(),
                ov,
            )
        })?;
        if n == 0 {
            return Err(Error::NoReply);
        }
        got += n as usize;
    }
    Ok(())
}
fn write_frame(handle: &Handle, event: &Handle, body: &[u8], wait: Duration) -> Result<(), Error> {
    let mut frame = Vec::with_capacity(body.len() + 4);
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(body);
    write_all(handle, event, &frame, wait)
}
fn read_frame(
    handle: &Handle,
    event: &Handle,
    max: usize,
    wait: Duration,
) -> Result<Vec<u8>, Error> {
    let mut len = [0; 4];
    read_exact(handle, event, &mut len, wait)?;
    let len = u32::from_le_bytes(len) as usize;
    if len == 0 || len > max {
        return Err(Error::TooLarge);
    }
    let mut body = vec![0; len];
    read_exact(handle, event, &mut body, wait)?;
    Ok(body)
}
fn event() -> io::Result<Handle> {
    checked(unsafe { CreateEventW(null(), 1, 0, null()) })
}

/// Whether the pipe behind `handle` is owned by this user.
fn owned_by_me(handle: &Handle) -> Result<bool, Error> {
    let mut owner = null_mut();
    let mut descriptor = null_mut();
    let status = unsafe {
        GetSecurityInfo(
            handle.0,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        )
    };
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as i32).into());
    }
    let descriptor = Local(descriptor);
    let owner = unsafe { sid_text(owner) }?;
    drop(descriptor);
    Ok(owner == user_sid()?)
}

/// Send one request to the EditR server on `port` and return its reply, or `None` when nothing is
/// listening there. The request is sent within a second; the reply may take up to `wait`.
pub fn request(port: &str, body: &[u8], wait: Duration) -> Result<Option<Vec<u8>>, Error> {
    if body.is_empty() || body.len() > max_request(port) {
        return Err(Error::TooLarge);
    }
    let name = wide(&pipe_name(port)?);
    // Clients waiting together race for each free instance; keep trying for a second, as macOS
    // gives a request a second to be sent.
    let until = std::time::Instant::now() + Duration::from_secs(1);
    let pipe = loop {
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                // The server may identify this process but not act as it.
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                null_mut(),
            )
        };
        if handle != INVALID_HANDLE_VALUE {
            break Handle(handle);
        }
        match unsafe { GetLastError() } {
            ERROR_FILE_NOT_FOUND => return Ok(None),
            ERROR_ACCESS_DENIED => return Err(Error::Denied),
            ERROR_PIPE_BUSY => {
                let left = until.saturating_duration_since(std::time::Instant::now());
                if left.is_zero() {
                    return Err(Error::Busy);
                }
                unsafe { WaitNamedPipeW(name.as_ptr(), left.as_millis().max(1) as u32) };
            }
            e => return Err(io::Error::from_raw_os_error(e as i32).into()),
        }
    };
    if !owned_by_me(&pipe)? {
        return Err(Error::Impostor);
    }
    let event = event()?;
    write_frame(&pipe, &event, body, Duration::from_secs(1))?;
    read_frame(&pipe, &event, MAX_REPLY, wait).map(Some)
}

/// What a server does with each request: the request's bytes in, the reply's bytes out.
pub type Handler = dyn Fn(&[u8]) -> Vec<u8> + Send + Sync;

/// A port EditR answers on, open until dropped.
pub struct Server {
    stop: Arc<Handle>,
    thread: Option<JoinHandle<()>>,
}
/// The pipe's security: owned by this user, open to this user only.
struct Security {
    descriptor: Local,
}
impl Security {
    fn new() -> io::Result<Self> {
        let sid = user_sid()?;
        let sddl = wide(&format!("O:{sid}D:P(A;;GA;;;{sid})"));
        let mut descriptor = null_mut();
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Security {
            descriptor: Local(descriptor),
        })
    }
    fn create(&self, name: &[u16], first: bool) -> io::Result<Handle> {
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.descriptor.0,
            bInheritHandle: 0,
        };
        let open = PIPE_ACCESS_DUPLEX
            | FILE_FLAG_OVERLAPPED
            | if first {
                FILE_FLAG_FIRST_PIPE_INSTANCE
            } else {
                0
            };
        checked(unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                open,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                64 * 1024,
                64 * 1024,
                0,
                &attributes,
            )
        })
    }
}

impl Server {
    /// Open `port` and answer each request with `handler` on its own thread. Fails if the port is
    /// already open, by EditR or anyone else.
    pub fn open(port: &str, handler: Arc<Handler>) -> io::Result<Server> {
        let name = wide(&pipe_name(port)?);
        let limit = max_request(port);
        let security = Security::new()?;
        // The first instance claims the name, so nobody can open it before EditR or beside it.
        let first = security.create(&name, true)?;
        let stop = Arc::new(event()?);
        let stopping = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut pipe = Some(first);
            while let Some(current) = pipe.take() {
                match accept(&current, &stopping) {
                    Ok(true) => {
                        let handler = handler.clone();
                        std::thread::spawn(move || answer(current, limit, &*handler));
                    }
                    Ok(false) | Err(_) => return,
                }
                match security.create(&name, false) {
                    Ok(next) => pipe = Some(next),
                    Err(_) => return,
                }
            }
        });
        Ok(Server {
            stop,
            thread: Some(thread),
        })
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        unsafe { SetEvent(self.stop.0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
/// Wait for a client on `pipe`. False when the server is stopping.
fn accept(pipe: &Handle, stop: &Handle) -> io::Result<bool> {
    let connected = event()?;
    let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
    ov.hEvent = connected.0;
    if unsafe { ConnectNamedPipe(pipe.0, &mut ov) } == 0 {
        match unsafe { GetLastError() } {
            ERROR_PIPE_CONNECTED => return Ok(true),
            ERROR_IO_PENDING => {}
            e => return Err(io::Error::from_raw_os_error(e as i32)),
        }
    }
    let handles = [connected.0, stop.0];
    let which = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) };
    let mut n = 0;
    if which == WAIT_OBJECT_0 {
        let ok = unsafe { GetOverlappedResult(pipe.0, &ov, &mut n, 0) } != 0;
        return Ok(ok);
    }
    unsafe {
        CancelIoEx(pipe.0, &ov);
        GetOverlappedResult(pipe.0, &ov, &mut n, 1);
    }
    Ok(false)
}
/// One client's request and reply. A request over the limit, or one that doesn't arrive within
/// five seconds, gets no reply.
fn answer(pipe: Handle, limit: usize, handler: &Handler) {
    let Ok(event) = event() else { return };
    if let Ok(request) = read_frame(&pipe, &event, limit, Duration::from_secs(5)) {
        let reply = handler(&request);
        if !reply.is_empty() && reply.len() <= MAX_REPLY {
            let _ = write_frame(&pipe, &event, &reply, Duration::from_secs(30));
            unsafe { FlushFileBuffers(pipe.0) };
        }
    }
    unsafe { DisconnectNamedPipe(pipe.0) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ASK_REQUEST, MAX_REQUEST};
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn port(name: &str) -> String {
        format!("com.editr.test.{name}.{}", std::process::id())
    }

    #[test]
    fn requests_get_replies() {
        let port = port("echo");
        let server = Server::open(
            &port,
            Arc::new(|request: &[u8]| {
                let mut reply = b"reply:".to_vec();
                reply.extend_from_slice(request);
                reply
            }),
        )
        .unwrap();
        // Several clients at once each get their own reply.
        let threads: Vec<_> = (0..8)
            .map(|i| {
                let port = port.clone();
                std::thread::spawn(move || {
                    let body = format!("{{\"n\":{i}}}");
                    let reply = request(&port, body.as_bytes(), Duration::from_secs(5))
                        .unwrap()
                        .unwrap();
                    assert_eq!(reply, format!("reply:{body}").into_bytes());
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        // A large reply arrives whole.
        let big = port.clone() + ".big";
        let _big = Server::open(&big, Arc::new(|_: &[u8]| vec![b'x'; 2_000_000])).unwrap();
        let reply = request(&big, b"{}", Duration::from_secs(5))
            .unwrap()
            .unwrap();
        assert_eq!(reply.len(), 2_000_000);
        drop(server);
        // Once closed, nothing is listening.
        assert!(
            request(&port, b"{}", Duration::from_secs(1))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn nothing_listening_is_none() {
        assert!(
            request(&port("absent"), b"{}", Duration::from_secs(1))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn the_ask_port_takes_a_whole_question() {
        let port = format!("com.editr.ask.{}", port("long"));
        let _server =
            Server::open(&port, Arc::new(|r: &[u8]| r.len().to_string().into_bytes())).unwrap();
        let wait = Duration::from_secs(5);
        let reply = request(&port, &vec![b'x'; ASK_REQUEST], wait);
        assert_eq!(reply.unwrap().unwrap(), ASK_REQUEST.to_string().as_bytes());
        assert!(matches!(
            request(&port, &vec![b'x'; ASK_REQUEST + 1], wait),
            Err(Error::TooLarge)
        ));
    }

    #[test]
    fn a_port_opens_once() {
        let port = port("once");
        let _server = Server::open(&port, Arc::new(|r: &[u8]| r.to_vec())).unwrap();
        assert!(Server::open(&port, Arc::new(|r: &[u8]| r.to_vec())).is_err());
    }

    #[test]
    fn limits_and_timeouts() {
        let port = port("slow");
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = calls.clone();
        let _server = Server::open(
            &port,
            Arc::new(move |_: &[u8]| {
                counted.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(800));
                b"late".to_vec()
            }),
        )
        .unwrap();
        assert!(matches!(
            request(&port, &[b'x'; MAX_REQUEST + 1], Duration::from_secs(1)),
            Err(Error::TooLarge)
        ));
        assert!(matches!(
            request(&port, b"", Duration::from_secs(1)),
            Err(Error::TooLarge)
        ));
        assert!(matches!(
            request(&port, b"{}", Duration::from_millis(100)),
            Err(Error::NoReply)
        ));
        assert_eq!(
            request(&port, b"{}", Duration::from_secs(5))
                .unwrap()
                .unwrap(),
            b"late"
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn only_this_user_may_open_a_port() {
        use windows_sys::Win32::Security::Authorization::ConvertSecurityDescriptorToStringSecurityDescriptorW;
        use windows_sys::Win32::Security::DACL_SECURITY_INFORMATION;
        let port = port("security");
        let _server = Server::open(&port, Arc::new(|r: &[u8]| r.to_vec())).unwrap();
        let name = wide(&pipe_name(&port).unwrap());
        let pipe = checked(unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_READ,
                0,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        })
        .unwrap();
        let mut descriptor = null_mut();
        let info = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
        let status = unsafe {
            GetSecurityInfo(
                pipe.0,
                SE_KERNEL_OBJECT,
                info,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                &mut descriptor,
            )
        };
        assert_eq!(status, 0);
        let descriptor = Local(descriptor);
        let text = |descriptor: &Local| {
            let mut text: *mut u16 = null_mut();
            assert_ne!(
                unsafe {
                    ConvertSecurityDescriptorToStringSecurityDescriptorW(
                        descriptor.0,
                        SDDL_REVISION_1,
                        info,
                        &mut text,
                        null_mut(),
                    )
                },
                0
            );
            let text = Local(text.cast());
            let mut len = 0;
            unsafe {
                while *(text.0 as *const u16).add(len) != 0 {
                    len += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(text.0 as *const u16, len))
            }
        };
        // Owner: this user. Access: protected from inheritance, one entry, full access for this
        // user. Both sides go through Windows' own conversion, which writes some accounts as
        // aliases (the built-in Administrator as `LA`).
        let sid = user_sid().unwrap();
        let expected = wide(&format!("O:{sid}D:P(A;;FA;;;{sid})"));
        let mut wanted = null_mut();
        assert_ne!(
            unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    expected.as_ptr(),
                    SDDL_REVISION_1,
                    &mut wanted,
                    null_mut(),
                )
            },
            0
        );
        assert_eq!(text(&descriptor), text(&Local(wanted)));
        assert!(owned_by_me(&pipe).unwrap());
    }

    #[test]
    fn pipes_are_named_for_this_user() {
        let name = pipe_name("com.editr.permissions").unwrap();
        assert!(
            name.starts_with(r"\\.\pipe\com.editr.permissions.S-1-5-"),
            "{name}"
        );
        assert!(pipe_name(r"..\x").is_err());
        assert!(pipe_name("").is_err());
    }
}
