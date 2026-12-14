//! The AI pointer, as the Mac's Show AI Pointer: before each approved click, scroll or drag on the
//! screen, a small pointer named after the AI moves to the spot, in its colour, so the owner sees
//! where it's about to act. It never takes the focus, lets clicks through, sits just beside the
//! spot so it can't cover what's clicked, and is left out of screenshots. It closes with the turn.
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos, WDA_EXCLUDEFROMCAPTURE,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

/// Each worker's colour, as `colors` in the window's delegation list.
pub(super) const COLORS: [&str; 6] = [
    "#ffac55", "#80dfcf", "#b5b3ff", "#ffbaca", "#bfdc87", "#88ccff",
];
const LABEL: &str = "pointer";

/// The page's address, with the name and colour it shows.
fn address(name: &str, color: &str) -> String {
    let encode = |s: &str| {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect::<String>()
    };
    format!(
        "index.html?pointer&name={}&color={}",
        encode(name),
        encode(color)
    )
}

fn build(app: &AppHandle, name: &str, color: &str) -> Option<WebviewWindow> {
    let window =
        WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(address(name, color).into()))
            .title("AI pointer")
            .inner_size(260., 30.)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .focused(false)
            .visible(false)
            .build()
            .ok()?;
    let _ = window.set_ignore_cursor_events(true);
    let hwnd = HWND(window.hwnd().ok()?.0 as _);
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            style | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize,
        );
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
    }
    Some(window)
}

/// Shows the pointer just below and right of `at`, a point on the desktop in physical pixels.
pub(super) fn show(app: &AppHandle, name: &str, color: &str, at: (i32, i32)) {
    let wanted = address(name, color);
    let window = match app.get_webview_window(LABEL) {
        Some(w) if w.url().is_ok_and(|u| u.as_str().ends_with(&wanted)) => Some(w),
        other => {
            if let Some(w) = other {
                let _ = w.destroy();
            }
            build(app, name, color)
        }
    };
    let Some(hwnd) = window.and_then(|w| w.hwnd().ok()) else {
        return;
    };
    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd.0 as _),
            Some(HWND_TOPMOST),
            at.0 + 2,
            at.1 + 2,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

pub(super) fn hide(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.destroy();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_address_carries_the_name_safely() {
        assert_eq!(
            super::address("Claude Haiku 5.5 #2", "#ffac55"),
            "index.html?pointer&name=Claude%20Haiku%205.5%20%232&color=%23ffac55"
        );
        assert!(!super::address("a&b=c<script>", "x").contains('<'));
    }
}
