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
  @Environment(\.theme) private var theme
  var body: some View {
    Button { voice.wake() } label: {
      Image(systemName: "waveform").font(.system(size: 17, weight: .semibold)).foregroundStyle(theme.barInk)
        .frame(width: hovering ? 52 : 40, height: 48)
        .modifier(RestBackground())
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

private struct RestBackground: ViewModifier {
  @Environment(\.theme) private var theme
  @Environment(\.accessibilityReduceTransparency) private var opaque
  func body(content: Content) -> some View {
    let radius: CGFloat = theme.style == .folio ? 8 : 16
    let shape = UnevenRoundedRectangle(topLeadingRadius: radius, bottomLeadingRadius: radius, style: .continuous)
    switch theme.style {
    case .native where !opaque: content.glassEffect(.regular.tint(.orange.opacity(0.3)), in: shape)
    case .native: content.background(theme.canvas, in: shape).overlay(shape.strokeBorder(.orange, lineWidth: 1.5))
    case .folio: content.background(theme.canvas, in: shape).overlay(shape.strokeBorder(theme.swatch, lineWidth: 1.5))
    case .bloom: content.background(theme.primaryContainer, in: shape)
    case .retro: content.background { PixelStripes().clipShape(PixelShape(squareTrailing: true)) }
    }
  }
}
