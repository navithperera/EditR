//! Finding, opening and listing apps for a whole-screen turn. Every app found here still goes
//! through the policy, and the owner's grant, before anything is opened or brought forward.
use super::capture::{self, Apartment};
use super::policy::{self, App};
use std::path::{Path, PathBuf};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Dwm::*,
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Interface, PCWSTR, w},
};

/// An open app's main window.
#[derive(Clone, Debug)]
pub(super) struct Window {
    pub(super) app: App,
    pub(super) hwnd: isize,
}

/// Visible, ordinary top-level windows in front-to-back order, without EditR's or protected ones.
pub(super) fn running() -> Vec<Window> {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        let found = unsafe { &mut *(data.0 as *mut Vec<(isize, u32)>) };
        unsafe {
            let mut cloaked = 0u32;
            let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if IsWindowVisible(hwnd).as_bool()
                && GetWindow(hwnd, GW_OWNER).is_err()
                && style & WS_EX_TOOLWINDOW.0 == 0
                && GetWindowTextLengthW(hwnd) > 0
                && !(DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_CLOAKED,
                    (&mut cloaked as *mut u32).cast(),
                    4,
                )
                .is_ok()
                    && cloaked != 0)
            {
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                found.push((hwnd.0 as isize, pid));
            }
        }
        true.into()
    }
    let mut found: Vec<(isize, u32)> = vec![];
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut found as *mut _ as isize));
    }
    let own = std::process::id();
    found
        .into_iter()
        .filter(|(_, pid)| *pid != own)
        .filter_map(|(hwnd, pid)| {
            let mut app = capture::process(pid);
            if app.exe == "applicationframehost.exe" {
                app = framed(HWND(hwnd as _)).unwrap_or(app);
            }
            (!policy::never_allowed(&app.exe) && app.exe != "applicationframehost.exe")
                .then_some(Window { app, hwnd })
        })
        .collect()
}

/// The app drawing inside a Store app's frame.
fn framed(frame: HWND) -> Option<App> {
    unsafe extern "system" fn child(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        let out = unsafe { &mut *(data.0 as *mut Option<App>) };
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        let app = capture::process(pid);
        if app.exe != "applicationframehost.exe" && !app.exe.is_empty() {
            *out = Some(app);
            return false.into();
        }
        true.into()
    }
    let mut out = None;
    unsafe {
        let _ = EnumChildWindows(
            Some(frame),
            Some(child),
            LPARAM(&mut out as *mut _ as isize),
        );
    }
    out
}

/// Normalizes an app name the way a person or AI says it: "the Notepad app." → "notepad".
pub(super) fn normalized(name: &str) -> String {
    let lower = name.trim().trim_end_matches(['.', '!', '?']).to_lowercase();
    let lower = lower.strip_prefix("the ").unwrap_or(&lower);
    let lower = lower.strip_suffix(" app").unwrap_or(lower);
    lower
        .strip_suffix(".exe")
        .unwrap_or(lower)
        .trim()
        .to_owned()
}

/// Built-in Windows apps people name by their title rather than their file.
fn builtin(name: &str) -> Option<&'static str> {
    Some(match name {
        "notepad" => "notepad.exe",
        "calculator" | "calc" => "calc.exe",
        "paint" | "mspaint" => "mspaint.exe",
        "file explorer" | "explorer" | "files" => "explorer.exe",
        "wordpad" => "write.exe",
        "snipping tool" => "snippingtool.exe",
        _ => return None,
    })
}

pub(super) fn find_running(name: &str) -> Option<Window> {
    let wanted = normalized(name);
    let exe = builtin(&wanted).map(str::to_owned);
    running()
        .into_iter()
        .find(|w| normalized(&w.app.exe) == wanted || exe.as_deref() == Some(w.app.exe.as_str()))
}

/// A web address the AI asked to open, normalized to https, or None for an app name.
pub(super) fn web_address(name: &str) -> Option<String> {
    let s = name.trim().trim_end_matches('.');
    if s.contains(char::is_whitespace) || s.len() > 2000 {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Some(s.to_owned());
    }
    let host = lower.split('/').next().unwrap_or_default();
    let tld = host.rsplit('.').next().unwrap_or_default();
    const FILES: &[&str] = &[
        "exe", "lnk", "txt", "bat", "cmd", "ps1", "msi", "dll", "doc", "docx", "pdf", "png", "jpg",
        "md",
    ];
    (host.contains('.')
        && !FILES.contains(&tld)
        && (2..=6).contains(&tld.len())
        && tld.chars().all(|c| c.is_ascii_alphabetic())
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'))
    .then(|| format!("https://{s}"))
}

/// The browser Windows opens https links with.
pub(super) fn browser() -> Option<App> {
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_EXECUTABLE,
            w!("https"),
            w!("open"),
            Some(windows::core::PWSTR(buf.as_mut_ptr())),
            &mut size,
        )
        .ok()
        .ok()?;
    }
    let path = String::from_utf16_lossy(&buf[..size.saturating_sub(1) as usize]);
    exe_app(Path::new(&path))
}

fn exe_app(path: &Path) -> Option<App> {
    let exe = path.file_name()?.to_string_lossy().to_lowercase();
    Some(App {
        name: policy::display_name(&exe),
        exe,
        elevated: false,
    })
}

/// A Start menu shortcut whose name matches, and the app it opens.
pub(super) fn shortcut(name: &str) -> Option<(App, PathBuf)> {
    let wanted = normalized(name);
    if wanted.is_empty() {
        return None;
    }
    if let Some(exe) = builtin(&wanted) {
        return Some((exe_app(Path::new(exe))?, PathBuf::from(exe)));
    }
    let roots = [
        std::env::var_os("ProgramData")
            .map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs")),
        std::env::var_os("APPDATA")
            .map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs")),
    ];
    let mut stack: Vec<(PathBuf, u8)> = roots.into_iter().flatten().map(|p| (p, 0)).collect();
    let mut seen = 0;
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > 4000 {
                return None;
            }
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && !kind.is_symlink() && depth < 3 {
                stack.push((path, depth + 1));
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                && path
                    .file_stem()
                    .is_some_and(|s| normalized(&s.to_string_lossy()) == wanted)
                && let Some(target) = link_target(&path)
                && target
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            {
                return Some((exe_app(&target)?, path));
            }
        }
    }
    None
}

fn link_target(link: &Path) -> Option<PathBuf> {
    let _com = Apartment::start().ok()?;
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = shell.cast().ok()?;
        file.Load(&HSTRING::from(link.as_os_str()), STGM_READ)
            .ok()?;
        let mut buf = [0u16; 1024];
        shell
            .GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        (len > 0).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    }
}

/// Opens a shortcut, program or web address the policy has already let through.
pub(super) fn launch(what: &str) -> bool {
    let target = HSTRING::from(what);
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &target,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    result.0 as isize > 32
}

/// Brings a window forward, restoring it if minimized.
pub(super) fn activate(hwnd: isize) -> bool {
    let hwnd = HWND(hwnd as _);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd).as_bool()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_addresses() {
        assert_eq!(normalized("Open the Notepad app."), "open the notepad");
        assert_eq!(normalized("the Notepad app."), "notepad");
        assert_eq!(normalized("FIREFOX.EXE"), "firefox");
        assert_eq!(web_address("x.com").as_deref(), Some("https://x.com"));
        assert_eq!(
            web_address("apple.com/mac").as_deref(),
            Some("https://apple.com/mac")
        );
        assert_eq!(
            web_address("https://a.b/c?d").as_deref(),
            Some("https://a.b/c?d")
        );
        for not in [
            "Notepad",
            "notepad.exe",
            "file:///c:/x",
            "a.b c",
            "javascript:alert(1)",
            "x.c0m",
        ] {
            assert_eq!(web_address(not), None, "{not}");
        }
        assert_eq!(builtin("calculator"), Some("calc.exe"));
    }
}
