//! Run the reviewed background subset without focus, pointer or keyboard events.
//! Never switch from a UIA failure to SendInput.
use super::*;
use crate::computer::capture::{Apartment, Physical};
use steps::{Plan, Step};
use windows::Win32::{Foundation::POINT, System::Com::*, UI::Accessibility::*};
const UNSUPPORTED: &str =
    "This plan requires the foreground. Review it with Borrow the screen turned on.";
const NO_SCROLL: &str = "This editor doesn’t expose a safe background scroll action.";
pub(super) fn route(plan: &Plan, background: bool, borrow: bool) -> ResultOf<bool> {
    if !background {
        return Ok(false);
    }
    let supported = plan.steps.iter().all(|step| match step {
        Step::Wait(_) | Step::WaitFor(_) | Step::Until(..) => true,
        Step::Scroll(_, area) => area.is_empty(),
        _ => false,
    });
    if !supported && !borrow {
        return Err(UNSUPPORTED);
    }
    Ok(supported)
}
pub(super) fn cursor() -> Option<POINT> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p).ok()? }
    Some(p)
}
fn scroll(t: &Target, down: bool, run: &Run) -> ResultOf<()> {
    let _com = Apartment::start().map_err(|_| NO_SCROLL)?;
    let _dpi = Physical::enter().ok_or(NO_SCROLL)?;
    if t.sample || !t.valid() {
        return Err(guard::STALE);
    }
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground == t.hwnd() {
            return Err("Keep Notepad in the background.");
        }
        let uia: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|_| NO_SCROLL)?;
        let root = uia.ElementFromHandle(t.hwnd()).map_err(|_| NO_SCROLL)?;
        let condition = uia.CreateTrueCondition().map_err(|_| NO_SCROLL)?;
        let items = root
            .FindAll(TreeScope_Descendants, &condition)
            .map_err(|_| NO_SCROLL)?;
        let n = items.Length().map_err(|_| NO_SCROLL)?;
        if !(1..=512).contains(&n) {
            return Err(NO_SCROLL);
        }
        let mut editor = None;
        for i in 0..n {
            let item = items.GetElement(i).map_err(|_| NO_SCROLL)?;
            let role = item.CurrentControlType().map_err(|_| NO_SCROLL)?;
            if role != UIA_DocumentControlTypeId && role != UIA_EditControlTypeId {
                continue;
            }
            let name = item
                .CurrentClassName()
                .map_err(|_| NO_SCROLL)?
                .to_string()
                .to_lowercase();
            if name != "edit" && !name.starts_with("richedit") {
                continue;
            }
            if editor.replace(item).is_some() {
                return Err(NO_SCROLL);
            }
        }
        let item = editor.ok_or(NO_SCROLL)?;
        let pattern: IUIAutomationScrollPattern = item
            .GetCurrentPatternAs(UIA_ScrollPatternId)
            .map_err(|_| NO_SCROLL)?;
        if !pattern
            .CurrentVerticallyScrollable()
            .is_ok_and(|v| v.as_bool())
            || item.CurrentProcessId().ok() != Some(t.pid as i32)
            || !item.CurrentIsPassword().is_ok_and(|v| !v.as_bool())
            || !item.CurrentIsEnabled().is_ok_and(|v| v.as_bool())
            || !item.CurrentIsOffscreen().is_ok_and(|v| !v.as_bool())
            || !t.valid()
            || GetForegroundWindow() != foreground
        {
            return Err(NO_SCROLL);
        }
        run.ready()?;
        if run.hold.load(SeqCst) {
            return Err(super::CANCEL);
        }
        let direction = if down {
            ScrollAmount_LargeIncrement
        } else {
            ScrollAmount_LargeDecrement
        };
        pattern
            .Scroll(ScrollAmount_NoAmount, direction)
            .map_err(|_| NO_SCROLL)?;
        if GetForegroundWindow() != foreground || !t.valid() {
            return Err(guard::STALE);
        }
    }
    Ok(())
}
pub(super) async fn run(plan: &Plan, t: &Target, run: &Arc<Run>) -> ResultOf<String> {
    let mut count = 0;
    for step in &plan.steps {
        run.checkpoint().await?;
        if let Step::Wait(ms) = step {
            tokio::time::sleep(Duration::from_millis(*ms)).await;
            continue;
        }
        let start = Instant::now();
        loop {
            run.checkpoint().await?;
            if start.elapsed() > Duration::from_secs(20) {
                return Err("Background label check timed out.");
            }
            run.step("Checking Notepad in the background");
            if let Step::WaitFor(name) | Step::Until(_, name) = step {
                let target = t.clone();
                let (_, w, h, jpeg) =
                    tokio::task::spawn_blocking(move || capture::take(Some(target)))
                        .await
                        .map_err(|_| FAILED)?
                        .map_err(|_| FAILED)?;
                if locate::Finder::default()
                    .find(t, (w, h), &jpeg, name, false)
                    .await?
                    .is_some()
                {
                    break;
                }
                if matches!(step, Step::WaitFor(_)) {
                    tokio::time::sleep(Duration::from_millis(400)).await;
                    continue;
                }
            }
            let (Step::Scroll(n, _) | Step::Until(n, _)) = step else {
                return Err(UNSUPPORTED);
            };
            if count >= 50 {
                return Err("Stopped after 50 scrolls.");
            }
            let down = *n > 0;
            let (target, r) = (t.clone(), run.clone());
            tokio::task::spawn_blocking(move || scroll(&target, down, &r))
                .await
                .map_err(|_| NO_SCROLL)??;
            run.log.record(Event::Input);
            count += 1;
            tokio::time::sleep(Duration::from_millis(300)).await;
            if !matches!(step, Step::Until(..)) {
                break;
            }
        }
    }
    Ok(format!(
        "Background steps finished. {count} scroll requests. Check the result in Notepad."
    ))
}
#[cfg(test)]
#[test]
fn borrow_is_explicit_and_applies_before_the_first_step() {
    let scroll = steps::local_plan("scroll down and wait for label".into()).unwrap();
    assert_eq!(route(&scroll, true, true), Ok(true));
    let edit = steps::local_plan("scroll down and type hello".into()).unwrap();
    assert_eq!(route(&edit, true, false), Err(UNSUPPORTED));
    assert_eq!(route(&edit, true, true), Ok(false));
    assert_eq!(route(&edit, false, false), Ok(false));
}
