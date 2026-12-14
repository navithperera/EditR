//! Which app an AI may act on, ported from the Mac's `UsRGuard`. It lives in Rust, not in any
//! prompt, so no model can talk its way past it. Nothing is allowed until the owner allows it
//! for this chat; some apps and controls are never allowed, and buttons such as Send or Delete
//! need the owner's yes every time.
use std::collections::HashMap;

/// How much an AI may do in an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Level {
    /// Click and scroll.
    Click = 1,
    /// Also type and press keys.
    Full = 2,
}

/// What is under the pointer, or has the keyboard focus.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct App {
    /// Lowercase executable file name, such as `notepad.exe`. Empty when Windows wouldn't say.
    pub exe: String,
    /// A readable name for prompts, such as `Notepad`.
    pub name: String,
    /// The process runs elevated, so ordinary input can't reach it.
    pub elevated: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Control {
    /// The control's UI Automation name.
    pub name: String,
    pub password: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Allow,
    /// No grant (or too low a one) yet: ask the owner for this level.
    Grant(Level),
    /// Allowed only with the owner's yes for this one action.
    Confirm,
    Deny(&'static str),
}

/// Apps no AI may touch: EditR, where AI permissions are answered, where passwords and keys
/// live, and Windows tools that can run anything or change security. Their windows are also
/// blanked in every screenshot.
const NEVER: &[&str] = &[
    "editr-app.exe",
    "editr-engine.exe",
    "consent.exe",
    "credentialuibroker.exe",
    "logonui.exe",
    "lockapp.exe",
    "sechealthui.exe",
    "securityhealthtray.exe",
    "systemsettingsadminflows.exe",
    "useraccountcontrolsettings.exe",
    "taskmgr.exe",
    "regedit.exe",
    "mmc.exe",
    "msconfig.exe",
    "gpedit.exe",
    "searchhost.exe",
    "searchapp.exe",
    "startmenuexperiencehost.exe",
    "claude.exe",
    "chatgpt.exe",
    "1password.exe",
    "bitwarden.exe",
    "keepass.exe",
    "keepassxc.exe",
    "lastpass.exe",
    "dashlane.exe",
    "nordpass.exe",
    "enpass.exe",
    "proton pass.exe",
    "roboform.exe",
    "keeper.exe",
];

/// Terminals, code editors and the Settings app: they can run commands or change the system,
/// so AIs may only look at them. Windows Settings has no per-page window title to check the
/// way the Mac checks Privacy and Security, so all of Settings is look-only here.
const LOOK_ONLY: &[&str] = &[
    "windowsterminal.exe",
    "wt.exe",
    "openconsole.exe",
    "conhost.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "powershell_ise.exe",
    "wsl.exe",
    "bash.exe",
    "mintty.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "warp.exe",
    "code.exe",
    "code - insiders.exe",
    "cursor.exe",
    "windsurf.exe",
    "zed.exe",
    "devenv.exe",
    "sublime_text.exe",
    "notepad++.exe",
    "idea64.exe",
    "pycharm64.exe",
    "webstorm64.exe",
    "rider64.exe",
    "clion64.exe",
    "goland64.exe",
    "antigravity.exe",
    "systemsettings.exe",
];

/// File Explorer's address bar and the Run box launch programs from typed text, so Explorer
/// takes clicks and scrolling only.
const CLICK_ONLY: &[&str] = &["explorer.exe"];

/// Words on a control that commit something: the owner says yes each time.
const COMMITTING: &[&str] = &[
    "send",
    "submit",
    "pay",
    "buy",
    "purchase",
    "order",
    "delete",
    "remove",
    "erase",
    "post",
    "publish",
    "confirm",
    "transfer",
    "checkout",
    "trash",
    "empty",
    "uninstall",
    "sign out",
    "log out",
    "reply all",
];

pub(crate) fn never_allowed(exe: &str) -> bool {
    exe.is_empty() || NEVER.contains(&exe)
}

/// Whether an action that needs `level` may run on `app`, given this chat's grants by exe.
pub(crate) fn check(
    app: &App,
    control: &Control,
    level: Level,
    grants: &HashMap<String, Level>,
    unattended: bool,
) -> Decision {
    if app.exe.is_empty() {
        return Decision::Deny("EditR couldn't tell which app is there, so it didn't act.");
    }
    if never_allowed(&app.exe) {
        return Decision::Deny(
            "That app is never open to AIs: it holds passwords or keys, can run anything, or is where AI permissions are answered.",
        );
    }
    if LOOK_ONLY.contains(&app.exe.as_str()) {
        return Decision::Deny(
            "That app can run commands or change Windows, so AIs may only look at it.",
        );
    }
    if app.elevated {
        return Decision::Deny("That app runs as administrator, so AIs can't use it.");
    }
    if level == Level::Full && CLICK_ONLY.contains(&app.exe.as_str()) {
        return Decision::Deny(
            "File Explorer can run what's typed into it, so AIs may only click there.",
        );
    }
    if level == Level::Full && control.password {
        return Decision::Deny(
            "That's a password field. AIs never type passwords; type it yourself.",
        );
    }
    let granted = if unattended {
        Some(Level::Full)
    } else {
        grants.get(&app.exe).copied()
    };
    if granted.is_none_or(|g| g < level) {
        return Decision::Grant(level);
    }
    if committing_word(&control.name).is_some() {
        return Decision::Confirm;
    }
    Decision::Allow
}

/// The committing word a control's name contains as a whole word, if any.
pub(crate) fn committing_word(title: &str) -> Option<&'static str> {
    let lower = title.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    COMMITTING.iter().copied().find(|word| {
        if word.contains(' ') {
            lower.contains(word)
        } else {
            words.contains(word)
        }
    })
}

/// A readable app name from an executable file name: `notepad.exe` → `Notepad`.
pub(crate) fn display_name(exe: &str) -> String {
    let stem = exe.strip_suffix(".exe").unwrap_or(exe);
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(exe: &str) -> App {
        App {
            exe: exe.into(),
            name: display_name(exe),
            elevated: false,
        }
    }

    #[test]
    fn nothing_is_allowed_until_granted() {
        let none = HashMap::new();
        let plain = Control::default();
        assert_eq!(
            check(&app("notepad.exe"), &plain, Level::Click, &none, false),
            Decision::Grant(Level::Click)
        );
        let click = HashMap::from([("notepad.exe".to_owned(), Level::Click)]);
        assert_eq!(
            check(&app("notepad.exe"), &plain, Level::Click, &click, false),
            Decision::Allow
        );
        assert_eq!(
            check(&app("notepad.exe"), &plain, Level::Full, &click, false),
            Decision::Grant(Level::Full)
        );
        // A grant for one app is not a grant for another.
        assert_eq!(
            check(&app("firefox.exe"), &plain, Level::Click, &click, false),
            Decision::Grant(Level::Click)
        );
        assert_eq!(
            check(&app("firefox.exe"), &plain, Level::Full, &none, true),
            Decision::Allow
        );
    }

    #[test]
    fn protected_apps_stay_off_limits_even_unattended() {
        let all = HashMap::from([
            ("editr-app.exe".to_owned(), Level::Full),
            ("windowsterminal.exe".to_owned(), Level::Full),
            ("explorer.exe".to_owned(), Level::Full),
        ]);
        let plain = Control::default();
        for exe in [
            "",
            "editr-app.exe",
            "1password.exe",
            "taskmgr.exe",
            "searchhost.exe",
            "consent.exe",
        ] {
            assert!(matches!(
                check(&app(exe), &plain, Level::Click, &all, true),
                Decision::Deny(_)
            ));
        }
        for exe in [
            "windowsterminal.exe",
            "cmd.exe",
            "code.exe",
            "systemsettings.exe",
        ] {
            assert!(matches!(
                check(&app(exe), &plain, Level::Click, &all, true),
                Decision::Deny(_)
            ));
        }
        assert_eq!(
            check(&app("explorer.exe"), &plain, Level::Click, &all, false),
            Decision::Allow
        );
        assert!(matches!(
            check(&app("explorer.exe"), &plain, Level::Full, &all, true),
            Decision::Deny(_)
        ));
        let mut admin = app("notepad.exe");
        admin.elevated = true;
        assert!(matches!(
            check(&admin, &plain, Level::Click, &all, true),
            Decision::Deny(_)
        ));
    }

    #[test]
    fn passwords_and_committing_buttons() {
        let full = HashMap::from([("chrome.exe".to_owned(), Level::Full)]);
        let password = Control {
            name: "Password".into(),
            password: true,
        };
        assert!(matches!(
            check(&app("chrome.exe"), &password, Level::Full, &full, true),
            Decision::Deny(_)
        ));
        assert_eq!(
            check(&app("chrome.exe"), &password, Level::Click, &full, false),
            Decision::Allow
        );
        for name in ["Send", "Pay now", "Delete draft", "Reply all", "Sign out"] {
            let c = Control {
                name: name.into(),
                password: false,
            };
            assert_eq!(
                check(&app("chrome.exe"), &c, Level::Click, &full, true),
                Decision::Confirm,
                "{name}"
            );
        }
        for name in ["Sender", "Resend options", "Ordered list", "Emptyish", ""] {
            assert_eq!(committing_word(name), None, "{name}");
        }
    }

    #[test]
    fn names_read_well() {
        assert_eq!(display_name("notepad.exe"), "Notepad");
        assert_eq!(display_name("firefox.exe"), "Firefox");
        assert_eq!(display_name(""), "");
    }
}
