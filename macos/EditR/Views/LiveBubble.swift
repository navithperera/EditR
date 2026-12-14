import AppKit

/// When Live voice shows in the one bubble at the top of the screen (`UsRBanner`), beside
/// Computer Use: while EditR is behind other windows, always when replies are silent, and always
/// hands-free. What it heard, the latest reply and any choice the AI asks for show there.
@MainActor final class LiveBubble {
  static let shared = LiveBubble()
  /// Settings: show Live at the top of the screen when EditR isn't in front.
  static let key = "liveBubble"
  static var enabled: Bool { UserDefaults.standard.object(forKey: key) as? Bool ?? true }

  static func shows(on: Bool, active: Bool, replies: LiveReplies, enabled: Bool, handsFree: Bool = false) -> Bool {
    guard on else { return false }
    // Silent replies need somewhere to appear, even with EditR in front; hands-free lives in it.
    return handsFree || replies == .bubble || (enabled && !active)
  }
  /// Whether Live shows at the top of the screen now.
  static var showsNow: Bool {
    shows(on: LiveVoice.shared.on, active: NSApp.isActive, replies: LiveReplies.saved, enabled: enabled, handsFree: HandsFree.shared.on)
  }

  /// Looks again whether to show, after Live or hands-free started or ended.
  func watch() { UsRBanner.shared.watch() }
}
