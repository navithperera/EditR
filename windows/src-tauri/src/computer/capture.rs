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
    /// The whole monitor rather than one window. `handle` is then the HMONITOR.
    #[serde(default)]
    pub(super) screen: bool,
}
impl Target {
    pub(super) fn description(&self, width: u32, height: u32) -> String {
        if self.screen {
            return format!(
                "Whole screen · {width} × {height} image pixels, scaled from {} × {} at {} DPI · coordinates are image pixels",
                self.right - self.left,
                self.bottom - self.top,
                self.dpi
            );
        }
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
        if self.screen {
            return monitor(HMONITOR(self.handle as _)).as_ref() == Some(self);
        }
        inspect(self.hwnd(), self.sample).as_ref() == Some(self)
    }
    /// The window's or monitor's rectangle in physical desktop pixels.
    pub(super) fn rect(&self) -> RECT {
        RECT {
            left: self.left,
            top: self.top,
            right: self.right,
            bottom: self.bottom,
        }
    }
}

/// The monitor as a screen target, if Windows still reports it on the ordinary desktop.
fn monitor(handle: HMONITOR) -> Option<Target> {
    let _dpi = Physical::enter()?;
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut x, mut y) = (0, 0);
    unsafe {
        if handle.is_invalid()
            || !GetMonitorInfoW(handle, &mut info).as_bool()
            || GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut x, &mut y).is_err()
            || !default_desktop(GetCurrentThreadId())
        {
            return None;
        }
    }
    let m = info.rcMonitor;
    Some(Target {
        handle: handle.0 as _,
        pid: 0,
        thread: 0,
        left: m.left,
        top: m.top,
        right: m.right,
        bottom: m.bottom,
        dpi: x,
        monitor: [m.left, m.top, m.right, m.bottom],
        sample: false,
        screen: true,
    })
}

/// The monitor EditR's window is on, or the primary one.
pub(super) fn screen(near: Option<HWND>) -> Option<Target> {
    let _dpi = Physical::enter()?;
    let handle = unsafe {
        match near {
            Some(hwnd) => MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY),
            None => MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
        }
    };
    monitor(handle)
}

/// The app a process belongs to: its executable name, and whether it runs elevated.
/// An empty name means Windows wouldn't say, which the policy treats as never allowed.
pub(super) fn process(pid: u32) -> super::policy::App {
    let mut app = super::policy::App::default();
    unsafe {
        let Ok(proc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return app;
        };
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            proc,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        app.elevated = !unelevated(proc);
        let _ = CloseHandle(proc);
        if ok.is_ok() {
            let path = String::from_utf16_lossy(&buf[..size as usize]);
            app.exe = path
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or_default()
                .to_lowercase();
            app.name = super::policy::display_name(&app.exe);
        }
    }
    app
}

/// Rectangles, relative to the monitor, of visible windows whose apps AIs may never see.
/// EditR's own windows are hidden or excluded from capture while a turn runs.
fn protected(t: &Target) -> Vec<RECT> {
    struct Walk {
        own: u32,
        found: Vec<(RECT, u32)>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        let walk = unsafe { &mut *(data.0 as *mut Walk) };
        unsafe {
            let mut cloaked = 0u32;
            if !IsWindowVisible(hwnd).as_bool()
                || IsIconic(hwnd).as_bool()
                || (windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(
                    hwnd,
                    windows::Win32::Graphics::Dwm::DWMWA_CLOAKED,
                    (&mut cloaked as *mut u32).cast(),
                    4,
                )
                .is_ok()
                    && cloaked != 0)
            {
                return true.into();
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let mut r = RECT::default();
            if pid != walk.own && GetWindowRect(hwnd, &mut r).is_ok() {
                walk.found.push((r, pid));
            }
        }
        true.into()
    }
    let mut walk = Walk {
        own: std::process::id(),
        found: vec![],
    };
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut walk as *mut _ as isize));
    }
    let mut seen = std::collections::HashMap::new();
    walk.found
        .into_iter()
        .filter(|(_, pid)| {
            *seen
                .entry(*pid)
                .or_insert_with(|| super::policy::never_allowed(&process(*pid).exe))
        })
        .filter_map(|(r, _)| {
            let r = RECT {
                left: r.left.max(t.left) - t.left,
                top: r.top.max(t.top) - t.top,
                right: r.right.min(t.right) - t.left,
                bottom: r.bottom.min(t.bottom) - t.top,
            };
            (r.right > r.left && r.bottom > r.top).then_some(r)
        })
        .collect()
}

/// Paints the given rectangles of a BGRA image dark grey.
fn redact(pixels: &mut [u8], stride: usize, width: usize, height: usize, rects: &[RECT]) {
    for r in rects {
        let (x0, x1) = (r.left.max(0) as usize, (r.right.max(0) as usize).min(width));
        let (y0, y1) = (
            r.top.max(0) as usize,
            (r.bottom.max(0) as usize).min(height),
        );
        for y in y0..y1 {
            let row = y * stride;
            for x in x0..x1 {
                if let Some(px) = pixels.get_mut(row + x * 4..row + x * 4 + 4) {
                    px.copy_from_slice(&[40, 40, 40, 255]);
                }
            }
        }
    }
}

fn redact_bitmap(bitmap: &SoftwareBitmap, rects: &[RECT]) -> Result<()> {
    use windows::{
        Graphics::Imaging::BitmapBufferAccessMode, Win32::System::WinRT::IMemoryBufferByteAccess,
    };
    if rects.is_empty() {
        return Ok(());
    }
    let buffer = bitmap.LockBuffer(BitmapBufferAccessMode::ReadWrite)?;
    let plane = buffer.GetPlaneDescription(0)?;
    let reference = buffer.CreateReference()?;
    let access: IMemoryBufferByteAccess = reference.cast()?;
    let mut data = std::ptr::null_mut();
    let mut capacity = 0;
    unsafe { access.GetBuffer(&mut data, &mut capacity)? };
    if data.is_null() || plane.Stride <= 0 || plane.StartIndex < 0 {
        return Err(Error::empty());
    }
    let pixels = unsafe { std::slice::from_raw_parts_mut(data, capacity as usize) };
    let start = plane.StartIndex as usize;
    redact(
        pixels.get_mut(start..).ok_or_else(Error::empty)?,
        plane.Stride as usize,
        plane.Width as usize,
        plane.Height as usize,
        rects,
    );
    reference.Close()?;
    buffer.Close()?;
    Ok(())
}

/// The longest side a whole-screen image is sent at, as on the Mac.
const SCREEN_SIDE: u32 = 1280;
fn scaled(width: u32, height: u32) -> (u32, u32) {
    let side = width.max(height);
    if side <= SCREEN_SIDE {
        return (width, height);
    }
    let f = f64::from(SCREEN_SIDE) / f64::from(side);
    (
        ((f64::from(width) * f).round() as u32).max(1),
        ((f64::from(height) * f).round() as u32).max(1),
    )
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
            screen: false,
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
    let item: GraphicsCaptureItem = unsafe {
        if target.screen {
            interop.CreateForMonitor(HMONITOR(target.handle as _))?
        } else {
            interop.CreateForWindow(target.hwnd())?
        }
    };
    let size = item.Size()?;
    let (out_w, out_h) = if target.screen {
        scaled(size.Width.max(0) as u32, size.Height.max(0) as u32)
    } else {
        (size.Width.max(0) as u32, size.Height.max(0) as u32)
    };
    if size.Width <= 0
        || size.Height <= 0
        || i64::from(size.Width) * i64::from(size.Height) > 40_000_000
        || i64::from(out_w) * i64::from(out_h) > crate::ai::studio::capture_limit()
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
    if target.screen {
        // Blank protected apps after capture and before anything leaves this function.
        redact_bitmap(&bitmap, &protected(&target))?;
    }
    let stream = InMemoryRandomAccessStream::new()?;
    let encoder = BitmapEncoder::CreateAsync(BitmapEncoder::JpegEncoderId()?, &stream)?.get()?;
    encoder.SetSoftwareBitmap(&bitmap)?;
    if (out_w, out_h) != (size.Width as u32, size.Height as u32) {
        let transform = encoder.BitmapTransform()?;
        transform.SetScaledWidth(out_w)?;
        transform.SetScaledHeight(out_h)?;
        transform
            .SetInterpolationMode(windows::Graphics::Imaging::BitmapInterpolationMode::Fant)?;
    }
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
    Ok((target, out_w, out_h, bytes))
}

#[cfg(test)]
#[test]
fn redaction_and_scaling_are_bounded() {
    assert_eq!(scaled(1920, 1080), (1280, 720));
    assert_eq!(scaled(1080, 1920), (720, 1280));
    assert_eq!(scaled(800, 600), (800, 600));
    let (w, h, stride) = (6, 4, 28);
    let mut px = vec![200u8; stride * h];
    let rect = RECT {
        left: 4,
        top: 2,
        right: 99,
        bottom: 99,
    };
    let off = RECT {
        left: -9,
        top: -9,
        right: -1,
        bottom: -1,
    };
    redact(&mut px, stride, w, h, &[rect, off]);
    for y in 0..h {
        for x in 0..w {
            let blank = x >= 4 && y >= 2;
            assert_eq!(px[y * stride + x * 4] == 40, blank, "({x}, {y})");
        }
        // Row padding beyond the image width is never touched.
        assert_eq!(px[y * stride + 24..y * stride + 28], [200; 4]);
    }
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

// Opt-in: takes one real screenshot of the primary monitor, kept in memory only.
#[cfg(test)]
#[test]
fn whole_screen_is_captured_scaled_and_checked() {
    if std::env::var_os("EDITR_PREVIEW_TEST_ENGINE").is_none() {
        return;
    }
    let target = screen(None).expect("a screen");
    assert!(target.screen && target.valid());
    let (_, w, h, jpeg) = take(Some(target.clone())).unwrap();
    assert!(jpeg.starts_with(&[0xff, 0xd8]));
    assert!(w.max(h) <= SCREEN_SIDE);
    let (sw, sh) = (target.right - target.left, target.bottom - target.top);
    assert_eq!((w, h), scaled(sw as u32, sh as u32));
    assert!(target.description(w, h).starts_with("Whole screen"));
    // A screen target is never a window and never a stale copy of another monitor.
    let mut other = target.clone();
    other.right += 1;
    assert!(!other.valid());
}
