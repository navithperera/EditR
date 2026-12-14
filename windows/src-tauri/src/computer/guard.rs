//! Input checks. A window target admits just the editor surface in the approved Windows
//! Notepad. A screen target admits whatever app the policy and the owner allow, checked again
//! for the exact app and control right before SendInput. Unknown apps fail closed.
use super::capture::{self, Apartment, Physical, Target};
use super::policy::{self, Decision, Level};
use serde_json::Value;
use std::collections::HashMap;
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

/// Keys an AI may press on the whole screen. The Windows key is left out: Start search and
/// Win+R launch programs from typed text. "cmd" means Ctrl, so Mac-style shortcuts work.
fn screen_key(s: &str) -> Check<u16> {
    Ok(match s {
        "ctrl" | "control" | "cmd" | "command" | "meta" => VK_CONTROL.0,
        "shift" => VK_SHIFT.0,
        "alt" | "option" => VK_MENU.0,
        "return" | "enter" => VK_RETURN.0,
        "tab" => VK_TAB.0,
        "escape" | "esc" => VK_ESCAPE.0,
        "space" => VK_SPACE.0,
        "backspace" => VK_BACK.0,
        "delete" | "del" => VK_DELETE.0,
        "left" => VK_LEFT.0,
        "right" => VK_RIGHT.0,
        "up" => VK_UP.0,
        "down" => VK_DOWN.0,
        "home" => VK_HOME.0,
        "end" => VK_END.0,
        "pageup" | "page_up" => VK_PRIOR.0,
        "pagedown" | "page_down" => VK_NEXT.0,
        k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => {
            k.as_bytes()[0].to_ascii_uppercase() as u16
        }
        k if k.starts_with('f') => match k[1..].parse::<u16>() {
            Ok(n @ 1..=12) => VK_F1.0 + n - 1,
            _ => return Err(DENY_KEY),
        },
        _ => return Err(DENY_KEY),
    })
}
pub(super) const DENY_KEY: &str = "That key or shortcut isn't available to AIs.";

impl Action {
    /// Like `parse`, but for a whole-screen target: more keys, the same coordinate bounds.
    pub(super) fn parse_screen(tool: &str, q: &Value, width: u32, height: u32) -> Check<Self> {
        if tool != "key" {
            return Self::parse(tool, q, width, height);
        }
        let mut keys = q["keys"]
            .as_array()
            .ok_or(DENY_KEY)?
            .iter()
            .map(|k| screen_key(&k.as_str().ok_or(DENY_KEY)?.to_ascii_lowercase()))
            .collect::<Check<Vec<_>>>()?;
        keys.dedup();
        let has = |k: VIRTUAL_KEY| keys.contains(&k.0);
        let main: Vec<_> = keys
            .iter()
            .filter(|k| ![VK_CONTROL.0, VK_SHIFT.0, VK_MENU.0].contains(k))
            .collect();
        if keys.is_empty()
            || keys.len() > 4
            || main.len() > 1
            // Ctrl+Alt reads as AltGr and holds the stop shortcut; Ctrl+Shift+Esc opens Task Manager.
            || (has(VK_CONTROL) && has(VK_MENU))
            || (has(VK_CONTROL) && has(VK_SHIFT) && has(VK_ESCAPE))
            // No pasting the owner's clipboard, which may hold a password.
            || (has(VK_CONTROL) && has(VK_V))
            || (has(VK_SHIFT) && has(VK_INSERT))
        {
            return Err(DENY_KEY);
        }
        // Modifiers first, so they're held when the main key goes down.
        keys.sort_by_key(|k| ![VK_CONTROL.0, VK_SHIFT.0, VK_MENU.0].contains(k));
        Ok(Self::Keys(keys))
    }
    /// Closing an app with Alt+F4 may lose work, so it asks each time.
    pub(super) fn screen_confirm(&self) -> bool {
        matches!(self, Self::Keys(k) if k.contains(&VK_MENU.0) && k.contains(&VK_F4.0))
    }
    /// What the policy needs from the app for this action.
    pub(super) fn level(&self) -> Level {
        if self.keyboard() {
            Level::Full
        } else {
            Level::Click
        }
    }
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
                    .map(|v| -> String {
                        match *v {
                            8 => "Backspace".into(),
                            13 => "Enter".into(),
                            16 => "Shift".into(),
                            17 => "Ctrl".into(),
                            35 => "End".into(),
                            36 => "Home".into(),
                            37 => "Left".into(),
                            38 => "Up".into(),
                            39 => "Right".into(),
                            40 => "Down".into(),
                            46 => "Delete".into(),
                            9 => "Tab".into(),
                            18 => "Alt".into(),
                            27 => "Esc".into(),
                            32 => "Space".into(),
                            33 => "Page Up".into(),
                            34 => "Page Down".into(),
                            112..=123 => format!("F{}", v - 111),
                            48..=57 | 65..=90 => char::from(*v as u8).to_string(),
                            _ => "?".into(),
                        }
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
        if (33..=46).contains(&code) {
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
    if t.screen {
        return if t.valid() { Ok(()) } else { Err(STALE) };
    }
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
    if t.screen {
        return if t.valid() { Ok(t.rect()) } else { Err(STALE) };
    }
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

#[derive(PartialEq, Clone, Debug)]
pub(super) struct Control {
    class: String,
    automation_id: String,
    bounds: RECT,
    native: isize,
    root: isize,
    pid: i32,
    name: String,
}

/// What a screen action would touch, found before the owner is asked and checked again, field
/// for field, right before SendInput.
#[derive(Clone, Debug)]
pub(super) struct Probe {
    pub(super) app: policy::App,
    pub(super) decision: Decision,
    /// The control commits something, so a grant prompt can't become a chat-wide yes.
    pub(super) commit: bool,
    pub(super) controls: Vec<Control>,
    /// The top-level window to bring back in front after an approval.
    pub(super) root: isize,
}

/// Maps image pixels from a scaled whole-screen frame to physical desktop pixels.
pub(super) fn to_desktop(t: &Target, (w, h): (u32, u32), x: i32, y: i32) -> POINT {
    let r = t.rect();
    let sx = i64::from(r.right - r.left);
    let sy = i64::from(r.bottom - r.top);
    POINT {
        x: r.left + (i64::from(x) * sx / i64::from(w.max(1))) as i32,
        y: r.top + (i64::from(y) * sy / i64::from(h.max(1))) as i32,
    }
}

unsafe fn identify(
    uia: &IUIAutomation,
    root: HWND,
    element: &IUIAutomationElement,
) -> Check<(policy::App, policy::Control, Control)> {
    unsafe {
        let mut root_pid = 0;
        GetWindowThreadProcessId(root, Some(&mut root_pid));
        let pid = element.CurrentProcessId().map_err(|_| DENY)?;
        let framed = capture::process(root_pid);
        let inner = capture::process(pid as u32);
        // Store apps draw inside ApplicationFrameHost; judge them by the app itself, and
        // never let a frame from one app vouch for content from another.
        let app = if framed.exe == "applicationframehost.exe" {
            inner.clone()
        } else {
            framed
        };
        if inner.exe != app.exe
            && matches!(
                policy::check(
                    &inner,
                    &Default::default(),
                    Level::Click,
                    &HashMap::new(),
                    true
                ),
                Decision::Deny(_)
            )
        {
            return Err(DENY_APP);
        }
        let name = element
            .CurrentName()
            .map(|n| n.to_string())
            .unwrap_or_default();
        let control = policy::Control {
            name: name.chars().take(200).collect(),
            password: element.CurrentIsPassword().map_err(|_| DENY)?.as_bool(),
        };
        let _ = uia;
        let snapshot = Control {
            class: element
                .CurrentControlType()
                .map_err(|_| DENY)?
                .0
                .to_string(),
            automation_id: element
                .CurrentAutomationId()
                .map(|s| s.to_string())
                .unwrap_or_default(),
            bounds: element.CurrentBoundingRectangle().map_err(|_| DENY)?,
            native: element.CurrentNativeWindowHandle().map_err(|_| DENY)?.0 as isize,
            root: root.0 as isize,
            pid,
            name: control.name.clone(),
        };
        Ok((app, control, snapshot))
    }
}
const DENY_APP: &str =
    "That part of the screen belongs to an app AIs can't use. No input was sent.";

/// Checks a whole-screen action against the policy and this chat's grants. With `expected`, it
/// also requires the same app and controls as before the approval and then sends the input.
#[allow(clippy::too_many_arguments)]
pub(super) fn perform_screen(
    t: &Target,
    dimensions: (u32, u32),
    action: &Action,
    stop: &AtomicBool,
    baseline: u32,
    grants: &HashMap<String, Level>,
    unattended: bool,
    expected: Option<&Probe>,
) -> Check<Probe> {
    let _com = Apartment::start().map_err(|_| DENY)?;
    let _dpi = Physical::enter().ok_or(DENY)?;
    if !t.screen || !t.valid() {
        return Err(STALE);
    }
    let mut events = Vec::new();
    unsafe {
        let uia: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|_| DENY)?;
        let mut found: Vec<(policy::App, policy::Control, Control)> = vec![];
        let mut at = |x: i32, y: i32| -> Check<POINT> {
            let p = to_desktop(t, dimensions, x, y);
            let r = t.rect();
            if p.x < r.left || p.y < r.top || p.x >= r.right || p.y >= r.bottom {
                return Err(DENY);
            }
            let root = GetAncestor(WindowFromPoint(p), GA_ROOT);
            if root.is_invalid() {
                return Err(DENY_APP);
            }
            found.push(identify(
                &uia,
                root,
                &uia.ElementFromPoint(p).map_err(|_| DENY)?,
            )?);
            Ok(p)
        };
        match action {
            Action::Click(x, y, b, n) => {
                events.push(movement(at(*x, *y)?)?);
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
                events.push(movement(at(*x, *y)?)?);
                if *d != 0 {
                    events.push(mouse(MOUSEEVENTF_WHEEL, -d))
                }
                if *h != 0 {
                    events.push(mouse(MOUSEEVENTF_HWHEEL, *h))
                }
            }
            Action::Drag(x, y, a, b) => {
                let from = at(*x, *y)?;
                let to = at(*a, *b)?;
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
            let front = GetForegroundWindow();
            let focused = uia.GetFocusedElement().map_err(|_| DENY)?;
            found.push(identify(&uia, GetAncestor(front, GA_ROOT), &focused)?);
        }
        // A drag must stay within one app.
        let (app, control, _) = found.first().cloned().ok_or(DENY)?;
        if found.iter().any(|(a, ..)| a.exe != app.exe) {
            return Err(DENY_APP);
        }
        let mut decision = policy::check(&app, &control, action.level(), grants, unattended);
        if let Some((_, c, _)) = found.get(1) {
            // The second point of a drag must pass on its own too.
            let second = policy::check(&app, c, action.level(), grants, unattended);
            if matches!(second, Decision::Deny(_)) || second == Decision::Confirm {
                decision = second;
            }
        }
        if decision == Decision::Allow && action.screen_confirm() {
            decision = Decision::Confirm;
        }
        let commit = found
            .iter()
            .any(|(_, c, _)| policy::committing_word(&c.name).is_some());
        let probe = Probe {
            commit,
            root: found.first().map_or(0, |f| f.2.root),
            controls: found.into_iter().map(|f| f.2).collect(),
            app,
            decision,
        };
        if let Decision::Deny(reason) = probe.decision {
            return Err(reason);
        }
        if [
            VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_LBUTTON, VK_RBUTTON, VK_MBUTTON,
        ]
        .iter()
        .any(|k| GetAsyncKeyState(k.0.into()) < 0)
            || !t.valid()
            || last_input()? != baseline
            || stop.load(Ordering::SeqCst)
        {
            return Err(STALE);
        }
        let Some(previous) = expected else {
            return Ok(probe);
        };
        // The owner approved this app and these controls; anything else is a different action.
        if previous.controls != probe.controls
            || previous.app != probe.app
            || (probe.decision == Decision::Confirm
                && previous.decision != Decision::Confirm
                && !previous.commit)
            || matches!(probe.decision, Decision::Grant(_))
            || (action.keyboard()
                && GetAncestor(GetForegroundWindow(), GA_ROOT).0 as isize
                    != previous.controls.last().map_or(0, |c| c.root))
            || stop.load(Ordering::SeqCst)
        {
            return Err(STALE);
        }
        if SendInput(&events, size_of::<INPUT>() as _) != events.len() as u32 {
            return Err("Windows interrupted the input. Check the app before continuing.");
        }
        Ok(probe)
    }
}

/// The top-level window in front.
pub(super) fn front() -> isize {
    unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT).0 as isize }
}

/// Brings an app's window back in front after the approval bubble took the focus.
pub(super) fn refocus(root: isize) -> Check<()> {
    let hwnd = HWND(root as _);
    unsafe {
        if root == 0 || !IsWindow(Some(hwnd)).as_bool() {
            return Err(STALE);
        }
        if GetForegroundWindow() != hwnd && !SetForegroundWindow(hwnd).as_bool() {
            return Err(STALE);
        }
    }
    Ok(())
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
                root: 0,
                pid: t.pid as i32,
                name: String::new(),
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
    fn screen_keys_allow_shortcuts_but_not_launchers_or_paste() {
        let ok = |k: Value| Action::parse_screen("key", &json!({"keys":k}), 10, 10);
        for keys in [
            json!(["ctrl", "s"]),
            json!(["cmd", "t"]),
            json!(["alt", "tab"]),
            json!(["f5"]),
            json!(["shift", "tab"]),
            json!(["pagedown"]),
            json!(["ctrl", "shift", "t"]),
        ] {
            assert!(ok(keys.clone()).is_ok(), "{keys}");
        }
        for keys in [
            json!(["win", "r"]),
            json!(["lwin"]),
            json!(["ctrl", "v"]),
            json!(["shift", "insert"]),
            json!(["ctrl", "alt", "delete"]),
            json!(["ctrl", "alt", "escape"]),
            json!(["ctrl", "shift", "escape"]),
            json!(["a", "b"]),
            json!(["f13"]),
            json!([]),
            json!(["ctrl", "shift", "alt", "x", "y"]),
        ] {
            assert!(ok(keys.clone()).is_err(), "{keys}");
        }
        // Modifiers go down first whatever order the AI gives.
        assert_eq!(
            ok(json!(["s", "ctrl"])).unwrap(),
            Action::Keys(vec![17, 83])
        );
        assert!(ok(json!(["alt", "f4"])).unwrap().screen_confirm());
        assert!(!ok(json!(["ctrl", "w"])).unwrap().screen_confirm());
        assert_eq!(ok(json!(["ctrl", "s"])).unwrap().level(), Level::Full);
        assert_eq!(
            Action::parse_screen(
                "click",
                &json!({"x":1,"y":1,"count":1,"button":"left"}),
                10,
                10
            )
            .unwrap()
            .level(),
            Level::Click
        );
        assert!(
            Action::parse_screen(
                "click",
                &json!({"x":10,"y":1,"count":1,"button":"left"}),
                10,
                10
            )
            .is_err()
        );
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
