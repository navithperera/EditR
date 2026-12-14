import Foundation

/// UsR's guard: whether an AI may act on what's under the pointer or in front. It lives in the
/// app, not in any prompt, so no model can talk its way past it. Nothing is allowed until the
/// owner allows it for this chat; some apps and controls are never allowed, and buttons such as
/// Send or Delete need the owner's yes every time.
enum UsRGuard {
  /// How much an AI may do in an app.
  enum Level: Int, Comparable, Codable, Sendable {
    /// Click and scroll.
    case click = 1
    /// Also type and press keys.
    case full = 2
    static func < (a: Level, b: Level) -> Bool { a.rawValue < b.rawValue }
  }

  /// What's under the pointer, or has the keyboard focus.
  struct Target: Equatable, Sendable {
    var bundleID: String
    var appName: String
    var window: String = ""
    var role: String = ""
    var subrole: String = ""
    /// The control's title, description or value, as Accessibility names it.
    var title: String = ""
  }

  enum Decision: Equatable, Sendable {
    case allow
    /// The app has no grant (or too low a one) yet: ask the owner for this level.
    case grant(Level)
    /// Allowed only with the owner's yes for this one action.
    case confirm(String)
    case deny(String)
  }

  /// Apps no AI may touch: EditR itself, where AI permissions are answered, and where passwords
  /// and keys live. Their windows are also left out of every screenshot.
  static let neverAllowed: Set<String> = [
    "com.apple.keychainaccess", "com.apple.Passwords", "com.apple.SecurityAgent", "com.apple.loginwindow",
    "com.apple.LocalAuthentication.UIAgent", "com.apple.coreautha", "com.apple.UserNotificationCenter",
    "com.apple.ScreenContinuity", "com.anthropic.claudefordesktop", "com.openai.chat", "com.openai.codex",
    "com.1password.1password", "com.agilebits.onepassword7", "com.bitwarden.desktop", "com.lastpass.LastPass",
    "com.dashlane.dashlanephonefinal", "in.sinew.Enpass-Desktop", "com.nordpass.macos.NordPass",
  ]
  /// Terminals and code editors: they can run anything, so AIs may only look at them.
  static let lookOnly: Set<String> = [
    "com.apple.Terminal", "com.googlecode.iterm2", "dev.warp.Warp-Stable", "com.mitchellh.ghostty",
    "net.kovidgoyal.kitty", "io.alacritty", "com.microsoft.VSCode", "com.todesktop.230313mzl4w4u92",
    "com.exafunction.windsurf", "dev.zed.Zed", "com.apple.dt.Xcode", "com.sublimetext.4", "com.panic.Nova",
    "com.jetbrains.intellij", "com.jetbrains.pycharm", "com.google.antigravity",
  ]
  /// Window titles in System Settings that AIs may not open or change.
  static let privateSettings = ["privacy", "security", "passwords", "users & groups", "login items", "touch id", "lock screen"]
  /// Words on a control that commit something: the owner says yes each time.
  static let committing = [
    "send", "submit", "pay", "buy", "purchase", "order", "delete", "remove", "erase", "post", "publish",
    "confirm", "transfer", "checkout", "trash", "empty", "uninstall", "sign out", "log out", "reply all",
  ]

  static func isNeverAllowed(_ bundleID: String, own: String? = Bundle.main.bundleIdentifier) -> Bool {
    bundleID == own || bundleID == "com.editr.app" || neverAllowed.contains(bundleID)
  }

  /// Whether an action that needs `level` may run on `target`, given this chat's grants by bundle ID.
  static func check(_ target: Target, needs level: Level, grants: [String: Level], own: String? = Bundle.main.bundleIdentifier)
    -> Decision
  {
    let app = target.appName.isEmpty ? "That app" : target.appName
    if target.bundleID.isEmpty { return .deny("EditR couldn't tell which app is there, so it didn't act.") }
    if isNeverAllowed(target.bundleID, own: own) {
      return .deny("\(app) is never open to AIs: it holds passwords or keys, or it's where AI permissions are answered.")
    }
    if target.bundleID == "com.apple.systempreferences" || target.bundleID == "com.apple.Settings",
      privateSettings.contains(where: { target.window.lowercased().contains($0) })
    {
      return .deny("AIs can't use Privacy, Security, Passwords or Users settings.")
    }
    if lookOnly.contains(target.bundleID) {
      return .deny("\(app) can run commands, so AIs may only look at it.")
    }
    if level == .full, target.role == "AXSecureTextField" || target.subrole == "AXSecureTextField" {
      return .deny("That's a password field. AIs never type passwords; type it yourself.")
    }
    guard let granted = grants[target.bundleID], granted >= level else { return .grant(level) }
    if let word = committingWord(target.title) {
      return .confirm("\(app): “\(target.title)”. This may \(word == "send" || word == "post" || word == "reply all" ? "send something" : "be hard to undo").")
    }
    return .allow
  }

  /// The committing word a control's title contains as a whole word, if any.
  static func committingWord(_ title: String) -> String? {
    let lower = title.lowercased()
    let words = lower.split { !$0.isLetter && !$0.isNumber }.map(String.init)
    return committing.first { word in
      word.contains(" ") ? lower.contains(word) : words.contains(word)
    }
  }
}
