//! What the Native style borrows from Windows: the accent colour, and Mica behind the window.
#[cfg(windows)]
use windows::UI::ViewManagement::{UIColorType, UISettings};

/// The accent colour chosen in Windows Settings › Personalization › Colours, as `0xRRGGBB`.
#[cfg(windows)]
pub fn system_accent() -> Option<u32> {
    let colour = UISettings::new()
        .ok()?
        .GetColorValue(UIColorType::Accent)
        .ok()?;
    Some(u32::from(colour.R) << 16 | u32::from(colour.G) << 8 | u32::from(colour.B))
}
#[cfg(not(windows))]
pub fn system_accent() -> Option<u32> {
    None
}

/// Whether the taskbar is light (Settings › Personalization › Colours › Choose your mode), so
/// the tray icon is drawn dark to show on it.
#[cfg(windows)]
pub fn light_taskbar() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;
    let mut value = 0u32;
    let mut size = 4u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    read.is_ok() && value == 1
}
#[cfg(not(windows))]
pub fn light_taskbar() -> bool {
    false
}

/// Mica needs Windows 11 (build 22000 or later). On Windows 10 the Native style paints a plain
/// background instead.
pub fn mica_available() -> bool {
    windows_build().is_some_and(|build| build >= 22_000)
}

#[cfg(windows)]
pub(crate) fn windows_build() -> Option<u32> {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::w;
    let mut buffer = [0u16; 32];
    let mut size = (buffer.len() * 2) as u32;
    unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..len]).parse().ok()
}
#[cfg(not(windows))]
pub(crate) fn windows_build() -> Option<u32> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn this_pc_reports_its_build_and_accent() {
        assert!(windows_build().is_some_and(|build| build >= 10_240));
        // Every Windows 10 and 11 PC has an accent colour.
        assert!(system_accent().is_some());
    }
}
