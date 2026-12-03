//! The main window's size and place, kept between runs in `%APPDATA%\EditR\window.json` as the
//! Mac keeps its window frame. A place that no longer fits a screen (a monitor was unplugged) is
//! dropped, so the window never opens out of sight.
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub maximized: bool,
}

/// A screen's work area, in physical pixels.
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

const FILE: &str = "window.json";
/// The window's own minimum (`tauri.conf.json`), in pixels at 100 % scale.
const MIN: (u32, u32) = (760, 480);

/// Whether enough of the window's title bar lies on one of the screens to grab it.
pub fn visible(frame: &Frame, screens: &[Area]) -> bool {
    if frame.width < MIN.0 || frame.height < MIN.1 {
        return false;
    }
    let bar = (frame.x, frame.y, frame.x + frame.width as i32, frame.y + 40);
    screens.iter().any(|s| {
        let left = bar.0.max(s.x);
        let right = bar.2.min(s.x + s.width as i32);
        let top = bar.1.max(s.y);
        let bottom = bar.3.min(s.y + s.height as i32);
        right - left >= 100 && bottom - top >= 20
    })
}

pub fn load(dir: &Path) -> Option<Frame> {
    let text = std::fs::read_to_string(dir.join(FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Note where the window is, keeping its last normal size while it's maximized.
pub fn remember(dir: &Path, window: &WebviewWindow) {
    let maximized = window.is_maximized().unwrap_or(false);
    let frame = if maximized {
        load(dir).map(|f| Frame { maximized, ..f })
    } else {
        match (window.outer_position(), window.inner_size()) {
            (Ok(p), Ok(s)) => Some(Frame {
                x: p.x,
                y: p.y,
                width: s.width,
                height: s.height,
                maximized,
            }),
            _ => None,
        }
    };
    if let Some(frame) = frame
        && let Ok(text) = serde_json::to_string(&frame)
    {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join(FILE), text);
    }
}

/// Put the window back where it was, if that place is still on a screen.
pub fn restore(dir: &Path, window: &WebviewWindow) {
    let Some(frame) = load(dir) else { return };
    let screens: Vec<Area> = window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let work = m.work_area();
            Area {
                x: work.position.x,
                y: work.position.y,
                width: work.size.width,
                height: work.size.height,
            }
        })
        .collect();
    if !visible(&frame, &screens) {
        return;
    }
    let _ = window.set_size(PhysicalSize::new(frame.width, frame.height));
    let _ = window.set_position(PhysicalPosition::new(frame.x, frame.y));
    if frame.maximized {
        let _ = window.maximize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area {
        x: 0,
        y: 0,
        width: 1920,
        height: 1032,
    };

    fn frame(x: i32, y: i32) -> Frame {
        Frame {
            x,
            y,
            width: 1120,
            height: 720,
            maximized: false,
        }
    }

    #[test]
    fn a_window_on_screen_comes_back() {
        assert!(visible(&frame(100, 80), &[SCREEN]));
        // Partly off the right edge is fine while the title bar can still be grabbed.
        assert!(visible(&frame(1700, 80), &[SCREEN]));
    }

    #[test]
    fn a_window_off_every_screen_does_not() {
        // A second monitor to the left was unplugged.
        assert!(!visible(&frame(-1500, 80), &[SCREEN]));
        // Title bar above the top of the screen.
        assert!(!visible(&frame(100, -60), &[SCREEN]));
        let second = Area { x: -1920, ..SCREEN };
        assert!(visible(&frame(-1500, 80), &[SCREEN, second]));
    }

    #[test]
    fn a_tiny_window_is_dropped() {
        let small = Frame {
            width: 300,
            ..frame(100, 80)
        };
        assert!(!visible(&small, &[SCREEN]));
    }

    #[test]
    fn frames_round_trip_through_the_file() {
        let dir = std::env::temp_dir().join(format!("editr-frame-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let saved = frame(10, 20);
        std::fs::write(dir.join(FILE), serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(load(&dir), Some(saved));
        std::fs::write(dir.join(FILE), "not json").unwrap();
        assert_eq!(load(&dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
