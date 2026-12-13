//! Direct initially admits just the editor surface in the approved Windows Notepad.
//! Every other process, dialog, title bar and unknown control fails closed.
use super::capture::{Apartment, Physical, Target};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::{
    Foundation::*,
    Graphics::Dwm::*,
    System::Com::*,
    UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub(super) const DENY: &str = "Only the approved Notepad text area can receive input.";
pub(super) const STALE: &str = "The window or focus changed. No action was taken.";
type Check<T> = Result<T, &'static str>;

#[derive(Debug, PartialEq, Clone)]
pub(super) enum Action {
    Click(i32, i32, String, u8),
    Scroll(i32, i32, i32, i32),
    Drag(i32, i32, i32, i32),
    Text(String),
    Keys(Vec<u16>),
}

fn key(s: &str) -> Check<u16> {
    Ok(match s {
        "ctrl" | "control" => VK_CONTROL,
        "shift" => VK_SHIFT,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "up" => VK_UP,
        "down" => VK_DOWN,
        "home" => VK_HOME,
        "end" => VK_END,
        "return" | "enter" => VK_RETURN,
        "delete" => VK_DELETE,
        "backspace" => VK_BACK,
        "a" => VK_A,
        "z" => VK_Z,
        "y" => VK_Y,
        _ => return Err(DENY),
    }
    .0)
}

impl Action {
    pub(super) fn parse(tool: &str, q: &Value, width: u32, height: u32) -> Check<Self> {
        let number = |field: &str, limit: u32| -> Check<i32> {
            let n = q[field].as_f64().ok_or(DENY)?;
            if !(0.0..limit as f64).contains(&n) {
                return Err(DENY);
            }
            Ok(n.floor() as i32)
        };
        let x = |field: &str| number(field, width);
        let y = |field: &str| number(field, height);
        let wheel = |field: &str| -> Check<i32> {
            let f = q[field].as_f64().ok_or(DENY)?;
            if f.abs() > 40.0 {
                return Err(DENY);
            }
            Ok((f * 120.).round() as i32)
        };
        Ok(match tool {
            "click" => {
                let button = q["button"].as_str().ok_or(DENY)?;
                let n = q["count"].as_u64().ok_or(DENY)?;
                if !matches!(button, "left" | "middle" | "right") || !(1..=3).contains(&n) {
                    return Err(DENY);
                }
                Self::Click(x("x")?, y("y")?, button.into(), n as u8)
            }
            "scroll" => Self::Scroll(x("x")?, y("y")?, wheel("down")?, wheel("right")?),
            "drag" => Self::Drag(x("from_x")?, y("from_y")?, x("to_x")?, y("to_y")?),
            "type_text" => {
                let s = q["text"].as_str().ok_or(DENY)?;
                if s.is_empty()
                    || s.encode_utf16().count() > 512
                    || s.chars().any(|c| c.is_control() && c != '\n')
                {
                    return Err(DENY);
                }
                Self::Text(s.into())
            }
            "key" => {
                let keys = q["keys"]
                    .as_array()
                    .ok_or(DENY)?
                    .iter()
                    .map(|k| key(&k.as_str().ok_or(DENY)?.to_ascii_lowercase()))
                    .collect::<Check<Vec<_>>>()?;
                // No launch shortcuts, paste, clipboard reads or window switching.
                match keys.as_slice() {
                    [8 | 13 | 35..=40 | 46]
                    | [17, 65 | 90 | 89]
                    | [16 | 17, 35..=40]
                    | [17, 16, 35..=40] => Self::Keys(keys),
                    _ => return Err(DENY),
                }
            }
            _ => return Err(DENY),
        })
    }
    pub(super) fn point(&self) -> Option<(i32, i32)> {
        match self {
            Self::Click(x, y, ..) | Self::Scroll(x, y, ..) | Self::Drag(x, y, ..) => Some((*x, *y)),
            _ => None,
        }
    }
    pub(super) fn keyboard(&self) -> bool {
        matches!(self, Self::Text(_) | Self::Keys(_))
    }
    pub(super) fn confirm(&self) -> bool {
        // A character can replace selected text. Treat every edit as a possible deletion.
        match self {
            Self::Text(_) => true,
            Self::Keys(k) => matches!(k.last(), Some(8 | 13 | 46 | 89 | 90)),
            Self::Click(_, _, b, _) => b != "left",
            Self::Drag(..) => true,
            _ => false,
        }
    }
    pub(super) fn label(&self) -> String {
        match self {
            Self::Click(x, y, b, n) => format!("{b} click × {n} at ({x}, {y})"),
            Self::Drag(x, y, a, b) => format!("Drag ({x}, {y}) to ({a}, {b})"),
            Self::Scroll(x, y, d, r) => format!(
                "Scroll at ({x}, {y}) · down {} · right {}",
                d / 120,
                r / 120
            ),
            Self::Text(t) => format!("Type {t:?}"),
            Self::Keys(k) => format!(
                "Press {}",
                k.iter()
                    .map(|v| match *v {
                        8 => "Backspace",
                        13 => "Enter",
                        16 => "Shift",
                        17 => "Ctrl",
                        35 => "End",
                        36 => "Home",
                        37 => "Left",
                        38 => "Up",
                        39 => "Right",
                        40 => "Down",
                        46 => "Delete",
                        65 => "A",
                        89 => "Y",
                        90 => "Z",
                        _ => "?",
                    })
                    .collect::<Vec<_>>()
                    .join(" + ")
            ),
        }
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                mouseData: data as u32,
                ..Default::default()
            },
        },
    }
}
fn keyboard(code: u16, unicode: bool, up: bool) -> INPUT {
    let mut k = KEYBDINPUT::default();
    if unicode {
        k.wScan = code;
        k.dwFlags = KEYEVENTF_UNICODE;
    } else {
        k.wVk = VIRTUAL_KEY(code);
        if (35..=46).contains(&code) {
            k.dwFlags = KEYEVENTF_EXTENDEDKEY
        }
    }
    if up {
        k.dwFlags |= KEYEVENTF_KEYUP
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: k },
    }
}

fn check_control(
    pid: u32,
    actual: i32,
    role: UIA_CONTROLTYPE_ID,
    password: bool,
    enabled: bool,
) -> Check<()> {
    if actual as u32 != pid
        || password
        || !enabled
        || (role != UIA_DocumentControlTypeId && role != UIA_EditControlTypeId)
    {
        return Err(DENY);
    }
    Ok(())
}

pub(super) fn last_input() -> Check<u32> {
    let mut i = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as _,
        ..Default::default()
    };
    if unsafe { GetLastInputInfo(&mut i) }.as_bool() {
        Ok(i.dwTime)
    } else {
        Err(DENY)
    }
}
pub(super) fn focus(t: &Target) -> Check<()> {
    if !t.valid() || t.sample {
        return Err(DENY);
    }
    unsafe {
        if GetForegroundWindow() != t.hwnd() && !SetForegroundWindow(t.hwnd()).as_bool() {
            return Err(STALE);
        }
    }
    Ok(())
}

pub(super) fn bounds(t: &Target, w: u32, h: u32) -> Check<RECT> {
    let mut r = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            t.hwnd(),
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut r as *mut RECT).cast(),
            size_of::<RECT>() as _,
        )
    }
    .map_err(|_| STALE)?;
    if r.right - r.left != w as i32 || r.bottom - r.top != h as i32 {
        return Err(STALE);
    }
    Ok(r)
}

fn movement(p: POINT) -> Check<INPUT> {
    let axis = |coord: i32, origin, extent| {
        let offset = coord - unsafe { GetSystemMetrics(origin) };
        let n = unsafe { GetSystemMetrics(extent) };
        if !(0..n).contains(&offset) || n > 65536 {
            return Err(STALE);
        }
        Ok(((i64::from(offset) * 65536 + 32768) / i64::from(n)) as i32)
    };
    Ok(INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: axis(p.x, SM_XVIRTUALSCREEN, SM_CXVIRTUALSCREEN)?,
                dy: axis(p.y, SM_YVIRTUALSCREEN, SM_CYVIRTUALSCREEN)?,
                dwFlags: MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK | MOUSEEVENTF_MOVE,
                ..Default::default()
            },
        },
    })
}

#[derive(PartialEq)]
pub(super) struct Control {
    class: String,
    automation_id: String,
    bounds: RECT,
    native: isize,
}

pub(super) fn perform(
    t: &Target,
    dimensions: (u32, u32),
    action: &Action,
    stop: &AtomicBool,
    baseline: u32,
    expected: Option<&[Control]>,
) -> Check<Vec<Control>> {
    let _com = Apartment::start().map_err(|_| DENY)?;
    let _dpi = Physical::enter().ok_or(DENY)?;
    let (w, h) = dimensions;
    if t.sample || !t.valid() {
        return Err(STALE);
    }
    let mut events = Vec::new();
    unsafe {
        let uia: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|_| DENY)?;
        let r = bounds(t, w, h)?;
        let mut controls = vec![];
        let mut verify = |control: IUIAutomationElement| -> Check<()> {
            check_control(
                t.pid,
                control.CurrentProcessId().map_err(|_| DENY)?,
                control.CurrentControlType().map_err(|_| DENY)?,
                control.CurrentIsPassword().map_err(|_| DENY)?.as_bool(),
                control.CurrentIsEnabled().map_err(|_| DENY)?.as_bool(),
            )?;
            let class = control
                .CurrentClassName()
                .map_err(|_| DENY)?
                .to_string()
                .to_lowercase();
            if class != "edit" && !class.starts_with("richedit") {
                return Err(DENY);
            }
            controls.push(Control {
                class,
                automation_id: control.CurrentAutomationId().map_err(|_| DENY)?.to_string(),
                bounds: control.CurrentBoundingRectangle().map_err(|_| DENY)?,
                native: control.CurrentNativeWindowHandle().map_err(|_| DENY)?.0 as isize,
            });
            if control.CurrentIsOffscreen().map_err(|_| DENY)?.as_bool() {
                return Err(DENY);
            }
            Ok(())
        };
        let mut point = |x, y| -> Check<POINT> {
            let p = POINT {
                x: r.left + x,
                y: r.top + y,
            };
            if GetAncestor(WindowFromPoint(p), GA_ROOT) != t.hwnd() {
                return Err(STALE);
            }
            verify(uia.ElementFromPoint(p).map_err(|_| DENY)?)?;
            Ok(p)
        };
        match action {
            Action::Click(x, y, b, n) => {
                events.push(movement(point(*x, *y)?)?);
                let (down, up) = match b.as_str() {
                    "left" => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
                    "middle" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
                    "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
                    _ => return Err(DENY),
                };
                for _ in 0..*n {
                    events.extend([mouse(down, 0), mouse(up, 0)])
                }
            }
            Action::Scroll(x, y, d, h) => {
                events.push(movement(point(*x, *y)?)?);
                if *d != 0 {
                    events.push(mouse(MOUSEEVENTF_WHEEL, -d))
                }
                if *h != 0 {
                    events.push(mouse(MOUSEEVENTF_HWHEEL, *h))
                }
            }
            Action::Drag(x, y, a, b) => {
                let from = point(*x, *y)?;
                let to = point(*a, *b)?;
                events.extend([
                    movement(from)?,
                    mouse(MOUSEEVENTF_LEFTDOWN, 0),
                    movement(to)?,
                    mouse(MOUSEEVENTF_LEFTUP, 0),
                ]);
            }
            Action::Text(s) => {
                for c in s.encode_utf16() {
                    let (code, unicode) = if c == 10 { (13, false) } else { (c, true) };
                    events.extend([
                        keyboard(code, unicode, false),
                        keyboard(code, unicode, true),
                    ])
                }
            }
            Action::Keys(keys) => {
                events.extend(keys.iter().map(|k| keyboard(*k, false, false)));
                events.extend(keys.iter().rev().map(|k| keyboard(*k, false, true)));
            }
        }
        if action.keyboard() {
            let c = uia.GetFocusedElement().map_err(|_| DENY)?;
            if !c.CurrentHasKeyboardFocus().map_err(|_| DENY)?.as_bool() {
                return Err(DENY);
            }
            verify(c)?;
        }
        if [
            VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_LBUTTON, VK_RBUTTON, VK_MBUTTON,
        ]
        .iter()
        .any(|k| GetAsyncKeyState(k.0.into()) < 0)
            || !t.valid()
            || bounds(t, w, h)? != r
            || GetForegroundWindow() != t.hwnd()
            || last_input()? != baseline
            || stop.load(Ordering::SeqCst)
        {
            return Err(STALE);
        }
        let Some(previous) = expected else {
            return Ok(controls);
        };
        if previous != controls || stop.load(Ordering::SeqCst) {
            return Err(STALE);
        }
        if SendInput(&events, size_of::<INPUT>() as _) != events.len() as u32 {
            return Err("Windows interrupted the input. Check Notepad before continuing.");
        }
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn rejects_unverified_controls_and_passwords() {
        for (pid, role, password, enabled) in [
            (2, UIA_EditControlTypeId, false, true),
            (1, UIA_ButtonControlTypeId, false, true),
            (1, UIA_EditControlTypeId, true, true),
            (1, UIA_DocumentControlTypeId, false, false),
        ] {
            assert!(check_control(1, pid, role, password, enabled).is_err())
        }
        assert!(check_control(1, 1, UIA_DocumentControlTypeId, false, true).is_ok());
    }
    #[test]
    fn all_pointer_actions_validate_coordinates() {
        for i in 0..1000 {
            let x = if i % 2 == 0 { -1 - i } else { 100 + i };
            for q in [serde_json::json!(x), serde_json::json!(format!("{x}px"))] {
                assert!(
                    Action::parse(
                        "click",
                        &json!({"x":q,"y":3,"count":1,"button":"left"}),
                        100,
                        80
                    )
                    .is_err()
                );
                assert!(
                    Action::parse("scroll", &json!({"x":3,"y":q,"down":1,"right":0}), 100, 80)
                        .is_err()
                );
                assert!(
                    Action::parse(
                        "drag",
                        &json!({"from_x":3,"from_y":q,"to_x":3,"to_y":4}),
                        100,
                        80
                    )
                    .is_err()
                );
            }
        }
    }
    #[test]
    fn shortcuts_and_coordinates_are_bounded() {
        for keys in [
            json!(["ctrl", "v"]),
            json!(["win", "r"]),
            json!(["alt", "f4"]),
            json!(["ctrl", "enter"]),
            json!([]),
        ] {
            assert!(Action::parse("key", &json!({"keys":keys}), 50, 60).is_err())
        }
        for x in [-1, 50, 1000] {
            assert!(
                Action::parse(
                    "drag",
                    &json!({"from_x":1,"from_y":0,"to_x":x,"to_y":2}),
                    50,
                    60
                )
                .is_err()
            )
        }
        for k in ["enter", "backspace", "delete"] {
            assert!(
                Action::parse("key", &json!({"keys":[k]}), 50, 60)
                    .unwrap()
                    .confirm()
            )
        }
        assert!(
            Action::parse("type_text", &json!({"text":"雪🦆"}), 1, 1)
                .unwrap()
                .confirm()
        );
    }
}
