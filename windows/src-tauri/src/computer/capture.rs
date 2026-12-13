use std::time::{Duration, Instant};
use windows::{
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
        Imaging::{BitmapEncoder, SoftwareBitmap},
    },
    Storage::Streams::{DataReader, InMemoryRandomAccessStream},
    Win32::{
        Foundation::*,
        Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::IDXGIDevice, Gdi::*},
        System::{
            Com::*,
            Threading::*,
            WinRT::{
                Direct3D11::CreateDirect3D11DeviceFromDXGIDevice,
                Graphics::Capture::IGraphicsCaptureItemInterop, *,
            },
        },
        UI::{
            Accessibility::{CUIAutomation, IUIAutomation},
            HiDpi::*,
            WindowsAndMessaging::*,
        },
    },
    core::{Error, Interface, PWSTR, Result, factory, w},
};

// WGC reports physical pixels. Avoid virtualized window rectangles even on a
// worker inherited from a DPI-unaware host, then restore the worker's context.
pub(super) struct Physical(DPI_AWARENESS_CONTEXT);
impl Physical {
    pub(super) fn enter() -> Option<Self> {
        let old =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        (!old.is_invalid()).then_some(Self(old))
    }
}
impl Drop for Physical {
    fn drop(&mut self) {
        unsafe {
            let _ = SetThreadDpiAwarenessContext(self.0);
        }
    }
}

pub(super) struct Apartment;
impl Apartment {
    pub(super) fn start() -> Result<Self> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}

pub(super) fn capabilities() -> Result<(bool, bool)> {
    let _com = Apartment::start()?;
    let uia =
        unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
            .is_ok();
    Ok((
        GraphicsCaptureSession::IsSupported().unwrap_or(false)
            && factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().is_ok(),
        uia,
    ))
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub(super) struct Target {
    handle: isize,
    pub(super) pid: u32,
    thread: u32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    pub(super) dpi: u32,
    monitor: [i32; 4],
    pub(super) sample: bool,
}
impl Target {
    pub(super) fn description(&self, width: u32, height: u32) -> String {
        format!(
            "{width} × {height} pixels · {} × {} logical pixels · {} DPI",
            width * 96 / self.dpi,
            height * 96 / self.dpi,
            self.dpi
        )
    }
    pub(super) fn hwnd(&self) -> HWND {
        HWND(self.handle as _)
    }
    pub(super) fn valid(&self) -> bool {
        inspect(self.hwnd(), self.sample).as_ref() == Some(self)
    }
}

// A window can outlive a desktop switch. Reject inaccessible or secure desktops
// before capture as well as before dispatch, even if the HWND is still valid.
fn default_desktop(thread: u32) -> bool {
    use windows::Win32::System::StationsAndDesktops::*;
    fn ordinary(d: HDESK) -> bool {
        let mut name = [0u16; 128];
        unsafe {
            GetUserObjectInformationW(
                HANDLE(d.0),
                UOI_NAME,
                Some(name.as_mut_ptr().cast()),
                size_of_val(&name) as u32,
                None,
            )
            .is_ok()
                && String::from_utf16_lossy(
                    &name[..name.iter().position(|&c| c == 0).unwrap_or(name.len())],
                )
                .eq_ignore_ascii_case("Default")
        }
    }
    unsafe {
        let Ok(input) = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS)
        else {
            return false;
        };
        let ok = ordinary(input);
        let _ = CloseDesktop(input);
        ok && GetThreadDesktop(thread).is_ok_and(ordinary)
    }
}

fn unelevated(process: HANDLE) -> bool {
    use windows::Win32::Security::*;
    let mut token = HANDLE::default();
    let mut elevation = TOKEN_ELEVATION::default();
    let mut size = 0;
    unsafe {
        if OpenProcessToken(process, TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        let _ = CloseHandle(token);
        ok.is_ok() && elevation.TokenIsElevated == 0
    }
}

// Only the private sample and Windows Notepad are eligible. Never enumerate window titles.
fn inspect(hwnd: HWND, sample: bool) -> Option<Target> {
    let _dpi = Physical::enter()?;
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut class = [0u16; 128];
        let len = GetClassNameW(hwnd, &mut class) as usize;
        let name = String::from_utf16_lossy(&class[..len]);
        if sample {
            if pid != std::process::id() || name != "Static" {
                return None;
            }
        } else {
            if pid == std::process::id() || name != "Notepad" {
                return None;
            }
            // GetWindowDisplayAffinity only supports layered windows.
            let layered = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0;
            let mut affinity = 0;
            if !default_desktop(thread)
                || (layered && GetWindowDisplayAffinity(hwnd, &mut affinity).is_err())
                || affinity != 0
            {
                return None;
            }
            let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 1024];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                proc,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut size,
            );
            let ordinary = unelevated(proc);
            let _ = CloseHandle(proc);
            if !ordinary {
                return None;
            }
            ok.ok()?;
            let path = String::from_utf16_lossy(&buf[..size as usize]).to_ascii_lowercase();
            if !(path == r"c:\windows\system32\notepad.exe"
                || path == r"c:\windows\notepad.exe"
                || (path.starts_with(r"c:\program files\windowsapps\microsoft.windowsnotepad_")
                    && path.ends_with(r"\notepad\notepad.exe")))
            {
                return None;
            }
        }
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r).ok()?;
        let dpi = GetDpiForWindow(hwnd);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if dpi == 0
            || !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL), &mut info).as_bool()
        {
            return None;
        }
        let m = info.rcMonitor;
        Some(Target {
            handle: hwnd.0 as _,
            pid,
            thread,
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
            dpi,
            monitor: [m.left, m.top, m.right, m.bottom],
            sample,
        })
    }
}

pub(super) fn notepad() -> Option<Target> {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        if let Some(t) = inspect(hwnd, false) {
            unsafe { &mut *(data.0 as *mut Vec<Target>) }.push(t)
        }
        true.into()
    }
    let mut targets: Vec<Target> = vec![];
    unsafe {
        EnumWindows(Some(visit), LPARAM(&mut targets as *mut _ as isize)).ok()?;
    }
    if targets.len() == 1 {
        targets.pop()
    } else {
        None
    }
}

struct Sample(HWND);
impl Drop for Sample {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
fn sample() -> Result<Sample> {
    unsafe {
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("EditR sample     •     Kingfisher     •     42"),
            WS_POPUP | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(0x201),
            60,
            100,
            420,
            180,
            None,
            None,
            None,
            None,
        )?;
        let _ = UpdateWindow(h);
        Ok(Sample(h))
    }
}

pub(super) fn take(approved: Option<Target>) -> Result<(Target, u32, u32, Vec<u8>)> {
    let _com = Apartment::start()?;
    let _dpi = Physical::enter().ok_or_else(Error::empty)?;
    let _sample;
    let target = match approved {
        Some(t) => t,
        None => {
            _sample = sample()?;
            inspect(_sample.0, true).ok_or_else(Error::empty)?
        }
    };
    if !target.valid() {
        return Err(Error::empty());
    }
    let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
    let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(target.hwnd())? };
    let size = item.Size()?;
    if size.Width <= 0
        || size.Height <= 0
        || i64::from(size.Width) * i64::from(size.Height) > crate::ai::studio::capture_limit()
    {
        return Err(Error::empty());
    }
    let device: IDirect3DDevice = unsafe {
        let mut d = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut d),
            None,
            None,
        )?;
        let dxgi: IDXGIDevice = d.ok_or_else(Error::empty)?.cast()?;
        CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?
    };
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
        &device,
        DirectXPixelFormat::B8G8R8A8UIntNormalized,
        1,
        size,
    )?;
    let session = pool.CreateCaptureSession(&item)?;
    let result = (|| {
        session.SetIsCursorCaptureEnabled(false)?;
        // Older versions capture only the requested HWND and have no secondary-window switch.
        let _ = session.SetIncludeSecondaryWindows(false);
        session.StartCapture()?;
        let start = Instant::now();
        let frame = loop {
            if !target.valid() || start.elapsed() > Duration::from_secs(3) {
                return Err(Error::empty());
            }
            if let Ok(f) = pool.TryGetNextFrame() {
                break f;
            }
            std::thread::sleep(Duration::from_millis(15));
        };
        if frame.ContentSize()? != size || !target.valid() {
            return Err(Error::empty());
        }
        SoftwareBitmap::CreateCopyFromSurfaceAsync(&frame.Surface()?)?.get()
    })();
    session.Close()?;
    pool.Close()?;
    let bitmap = result?;
    let stream = InMemoryRandomAccessStream::new()?;
    let encoder = BitmapEncoder::CreateAsync(BitmapEncoder::JpegEncoderId()?, &stream)?.get()?;
    encoder.SetSoftwareBitmap(&bitmap)?;
    encoder.FlushAsync()?.get()?;
    let n = stream.Size()?;
    if n == 0 || n > 2_250_000 || !target.valid() {
        return Err(Error::empty());
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    if reader.LoadAsync(n as u32)?.get()? != n as u32 {
        return Err(Error::empty());
    }
    let mut bytes = vec![0; n as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok((target, size.Width as u32, size.Height as u32, bytes))
}

// Only generated windows participate in this opt-in interactive check.
#[cfg(test)]
#[test]
fn covered_sample_keeps_its_pixels_and_rejects_a_move() {
    if std::env::var_os("EDITR_PREVIEW_TEST_ENGINE").is_none() {
        return;
    }
    let _apartment = Apartment::start().unwrap();
    let _dpi = Physical::enter().unwrap();
    assert!(default_desktop(unsafe { GetCurrentThreadId() }));
    let base = sample().unwrap();
    let target = inspect(base.0, true).unwrap();
    let (_, w, h, first) = take(Some(target.clone())).unwrap();
    assert_eq!((w, h), (420, 180));
    assert_eq!(
        target.description(w, h),
        format!(
            "420 × 180 pixels · {} × {} logical pixels · {} DPI",
            420 * 96 / target.dpi,
            180 * 96 / target.dpi,
            target.dpi
        )
    );
    assert!(first.starts_with(&[0xff, 0xd8]));
    unsafe {
        let overlay = Sample(
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                w!("STATIC"),
                w!("EXCLUDED"),
                WS_POPUP | WS_VISIBLE | WINDOW_STYLE(4),
                80,
                120,
                380,
                140,
                None,
                None,
                None,
                None,
            )
            .unwrap(),
        );
        let _ = UpdateWindow(overlay.0);
        let (_, _, _, covered) = take(Some(target.clone())).unwrap();
        assert!(
            first == covered,
            "An overlapping black rectangle must not change the sample"
        );
        MoveWindow(base.0, 105, 90, 380, 170, true).unwrap();
        assert!(!target.valid());
        assert!(take(Some(target)).is_err());
    }
}
