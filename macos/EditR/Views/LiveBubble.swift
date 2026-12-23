import AppKit
import SwiftUI

/// When Live voice shows in the one bubble at the top of the screen (`UsRBanner`), beside
/// Computer Use: while EditR is behind other windows, always when replies are silent, and always
/// hands-free. What it heard, the latest reply and any choice the AI asks for show there.
@MainActor final class LiveBubble {
  static let shared = LiveBubble()
  /// Settings: show Live at the top of the screen when EditR isn't in front.
  static let key = "liveBubble"
  static var enabled: Bool { UserDefaults.standard.object(forKey: key) as? Bool ?? true }

  static func shows(on: Bool, active: Bool, replies: LiveReplies, enabled: Bool, handsFree: Bool = false, resting: Bool = false) -> Bool {
    // Resting, Live is the small button at the side instead.
    guard on, !resting else { return false }
    // Silent replies need somewhere to appear, even with EditR in front; hands-free lives in it.
    return handsFree || replies == .bubble || (enabled && !active)
  }
  /// Whether Live shows at the top of the screen now.
  static var showsNow: Bool {
    shows(on: LiveVoice.shared.on, active: NSApp.isActive, replies: LiveReplies.saved, enabled: enabled, handsFree: HandsFree.shared.on,
      resting: LiveVoice.shared.resting)
  }

  /// Looks again whether to show, after Live or hands-free started or ended.
  func watch() { UsRBanner.shared.watch() }
}

/// Live at rest: a small button at the right of the screen. Pressing it listens again at once.
struct LiveRestButton: View {
  @ObservedObject var voice = LiveVoice.shared
  @State private var hovering = false
  var body: some View {
    Button { voice.wake() } label: {
      Image(systemName: "waveform").font(.system(size: 17, weight: .semibold)).foregroundStyle(.white)
        .frame(width: hovering ? 52 : 40, height: 48)
        .background(Color.orange.gradient, in: UnevenRoundedRectangle(topLeadingRadius: 14, bottomLeadingRadius: 14, style: .continuous))
        .overlay(alignment: .topLeading) {
          if voice.unread { Circle().fill(.blue).stroke(.white, lineWidth: 1.5).frame(width: 12, height: 12).offset(x: -3, y: -3) }
        }
        .contentShape(Rectangle())
    }
    .buttonStyle(.plain)
    .frame(width: 58, height: 56, alignment: .trailing)
    .onHover { hovering = $0 }
    .animation(.easeOut(duration: 0.15), value: hovering)
    .help(voice.issue.isEmpty ? (voice.unread ? "Live has a reply for you. Press to open it and talk." : "Live is resting with the microphone off. Press to talk.") : voice.issue)
    .accessibilityLabel(voice.unread ? "Open Live, new reply" : "Open Live")
    .contextMenu {
      Button("Open Live") { voice.wake() }
      Button("End Live") { voice.stop() }
    }
  }
}
