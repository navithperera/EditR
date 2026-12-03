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

/// Mica needs Windows 11 (build 22000 or later). On Windows 10 the Native style paints a plain
/// background instead.
pub fn mica_available() -> bool {
    windows_build().is_some_and(|build| build >= 22_000)
}

#[cfg(windows)]
fn windows_build() -> Option<u32> {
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
fn windows_build() -> Option<u32> {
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
