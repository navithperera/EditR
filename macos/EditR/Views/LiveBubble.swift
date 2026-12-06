import AppKit
import Combine
import SwiftUI

/// A panel that takes clicks without bringing EditR forward.
private final class BubblePanel: NSPanel {
  override var canBecomeKey: Bool { false }
}

/// Live voice's floating bubble: while EditR is behind other windows, or always when replies go
/// to the bubble instead of being read aloud, it shows what EditR hears and the latest reply,
/// with buttons to mute, stop it speaking, open EditR or end Live. It can be dragged anywhere and
/// remembers where.
@MainActor final class LiveBubble {
  static let shared = LiveBubble()
  /// Settings: show the bubble when EditR isn't in front.
  static let key = "liveBubble"
  static var enabled: Bool { UserDefaults.standard.object(forKey: key) as? Bool ?? true }
  private static let originKey = "liveBubbleOrigin"

  private var panel: NSPanel?
  private var watching: [AnyCancellable] = []

  func watch() {
    if watching.isEmpty {
      let center = NotificationCenter.default
      for name in [NSApplication.didBecomeActiveNotification, NSApplication.didResignActiveNotification, UserDefaults.didChangeNotification] {
        watching.append(center.publisher(for: name).receive(on: RunLoop.main).sink { [weak self] _ in
          MainActor.assumeIsolated { self?.refresh() }
        })
      }
      watching.append(LiveVoice.shared.$on.receive(on: RunLoop.main).sink { [weak self] _ in
        // $on publishes before the change; look once it has happened.
        DispatchQueue.main.async { MainActor.assumeIsolated { self?.refresh() } }
      })
      watching.append(HandsFree.shared.$on.receive(on: RunLoop.main).sink { [weak self] _ in
        DispatchQueue.main.async { MainActor.assumeIsolated { self?.refresh() } }
      })
    }
    refresh()
  }

  /// Whether the bubble shows, given Live and Settings.
  static func shows(on: Bool, active: Bool, replies: LiveReplies, enabled: Bool, handsFree: Bool = false) -> Bool {
    guard on else { return false }
    // Silent replies need somewhere to appear, even with EditR in front; hands-free lives in it.
    return handsFree || replies == .bubble || (enabled && !active)
  }
  /// The bubble's size: hands-free has room for what the AI does, approvals and choices.
  static func size(handsFree: Bool) -> NSSize { handsFree ? NSSize(width: 400, height: 340) : NSSize(width: 340, height: 180) }

  private func refresh() {
    let handsFree = HandsFree.shared.on
    guard Self.shows(on: LiveVoice.shared.on, active: NSApp.isActive, replies: LiveReplies.saved, enabled: Self.enabled, handsFree: handsFree) else {
      panel?.orderOut(nil)
      return
    }
    if panel == nil { panel = makePanel() }
    if let panel, panel.frame.size != Self.size(handsFree: handsFree) {
      // Grow or shrink from the bottom-right corner, so it stays where it was put.
      let old = panel.frame
      let size = Self.size(handsFree: handsFree)
      panel.setFrame(NSRect(x: old.maxX - size.width, y: old.minY, width: size.width, height: size.height), display: true)
    }
    panel?.orderFrontRegardless()
  }

  private func makePanel() -> NSPanel {
    let size = Self.size(handsFree: HandsFree.shared.on)
    let panel = BubblePanel(contentRect: NSRect(origin: .zero, size: size), styleMask: [.nonactivatingPanel, .borderless], backing: .buffered, defer: false)
    panel.level = .floating
    panel.isOpaque = false
    panel.backgroundColor = .clear
    panel.hasShadow = true
    panel.isMovableByWindowBackground = true
    panel.canHide = false
    panel.hidesOnDeactivate = false
    panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
    panel.contentView = NSHostingView(rootView: LiveBubbleView())
    panel.setContentSize(size)
    let frame = NSScreen.main?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
    var origin = NSPoint(x: frame.maxX - size.width - 20, y: frame.minY + 20)
    if let saved = UserDefaults.standard.string(forKey: Self.originKey) {
      let point = NSPointFromString(saved)
      // Only where some screen still shows it.
      if NSScreen.screens.contains(where: { $0.visibleFrame.insetBy(dx: -40, dy: -40).contains(point) }) { origin = point }
    }
    panel.setFrameOrigin(origin)
    watching.append(NotificationCenter.default.publisher(for: NSWindow.didMoveNotification, object: panel).sink { [weak panel] _ in
      MainActor.assumeIsolated {
        guard let origin = panel?.frame.origin else { return }
        UserDefaults.standard.set(NSStringFromPoint(origin), forKey: Self.originKey)
      }
    })
    return panel
  }
}

private struct LiveBubbleView: View {
  @ObservedObject var voice = LiveVoice.shared
  @ObservedObject var usr = UsRSession.shared
  @ObservedObject var handsFree = HandsFree.shared
  @Environment(\.accessibilityReduceMotion) private var reduced

  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      HStack(spacing: 8) {
        LiveMeter(level: voice.level, active: !voice.muted, reduced: reduced)
        Text(state).editrFont(.caption).bold()
        Spacer(minLength: 4)
        if voice.speaking {
          Button("Stop speaking", systemImage: "speaker.slash.fill") { voice.interruptSpeaking() }
            .help("Stop reading this reply aloud")
        }
        Button(voice.muted ? "Unmute" : "Mute", systemImage: voice.muted ? "mic.slash.fill" : "mic.fill") { voice.muted.toggle() }
          .help(voice.muted ? "Listen again" : "Stop listening for now; Live stays on")
        Button("Open EditR", systemImage: "macwindow") { open() }
          .help("Bring EditR to the front")
        Button("End Live", systemImage: "xmark.circle.fill") { voice.stop() }
          .help("End Live voice")
      }
      .labelStyle(.iconOnly).buttonStyle(.borderless)
      if !voice.heard.isEmpty {
        Text(voice.heard).editrFont(.caption).foregroundStyle(.secondary).lineLimit(2).truncationMode(.head)
      }
      if handsFree.on, let acting = usr.acting {
        Label(acting, systemImage: "cursorarrow.rays").editrFont(.caption).foregroundStyle(.orange).lineLimit(2)
      } else if handsFree.on, let room = handsFree.room, !room.typing.isEmpty, voice.heard.isEmpty {
        Label("\(room.typing.sorted().joined(separator: ", ")) is thinking…", systemImage: "ellipsis.bubble")
          .editrFont(.caption).foregroundStyle(.secondary)
      }
      if handsFree.on, let pending = usr.pending {
        BubbleApproval(approval: pending)
      } else if let reply = voice.lastReply {
        ScrollView {
          VStack(alignment: .leading, spacing: 2) {
            Text(reply.sender).editrFont(.caption).bold().foregroundStyle(.orange)
            Text(LocalizedStringKey(reply.text)).editrFont(.caption).textSelection(.enabled)
              .frame(maxWidth: .infinity, alignment: .leading)
          }
        }
        .frame(maxHeight: .infinity)
        // The AI asks the owner to pick: each option is a button, or say it.
        let choices = handsFree.on ? HandsFree.choices(in: reply.text) : []
        if !choices.isEmpty {
          ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
              ForEach(choices, id: \.self) { choice in
                Button(choice) { handsFree.room?.steer(choice) }.controlSize(.small)
              }
            }
          }
        }
      } else {
        Text(hint).editrFont(.caption).foregroundStyle(.secondary).frame(maxHeight: .infinity, alignment: .top)
      }
    }
    .padding(12)
    .frame(width: LiveBubble.size(handsFree: handsFree.on).width, height: LiveBubble.size(handsFree: handsFree.on).height, alignment: .topLeading)
    .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
    .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Color.orange.opacity(0.4), lineWidth: 1))
  }

  private var state: String {
    if handsFree.on, usr.pending != nil { return "Waiting for you" }
    if voice.loading { return "Loading Parakeet…" }
    if voice.speaking { return "Speaking…" }
    if voice.muted { return "Live is muted" }
    if usr.paused { return "Computer Use is paused" }
    return voice.heard.isEmpty ? "Live: listening" : "Hearing you…"
  }
  private var hint: String {
    if !voice.issue.isEmpty { return voice.issue }
    if handsFree.on {
      return "Hands-free: say what to do on your Mac, then watch it work. Say “pause” or “stop” any time; ⌃⌥Esc stops it too."
    }
    return "Talk and pause; it's sent to the chat. Replies show here" + (LiveVoice.readsReplies ? " and are read aloud." : ".")
  }
  private func open() {
    NSApp.activate()
    if let window = NSApp.windows.first(where: { $0.canBecomeMain && !($0 is NSPanel) }) { window.makeKeyAndOrderFront(nil) }
  }
}

/// A Computer Use approval inside the hands-free bubble: say "allow" or "deny", or click.
private struct BubbleApproval: View {
  let approval: UsRSession.Approval
  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      Label(approval.title, systemImage: "hand.raised.fill").editrFont(.callout).bold()
      Text(approval.step).editrFont(.caption).lineLimit(3)
      Text(approval.message).editrFont(.caption).foregroundStyle(.secondary).lineLimit(3)
      if let data = approval.picture, let image = NSImage(data: data) {
        Image(nsImage: image).resizable().aspectRatio(contentMode: .fit).frame(maxHeight: 90)
          .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
      }
      Spacer(minLength: 0)
      HStack {
        Button("Deny", role: .cancel) { UsRSession.shared.respond(.deny) }
        Spacer()
        if case .confirm = approval.kind {
          Button("Allow") { UsRSession.shared.respond(.once) }.buttonStyle(.borderedProminent)
        } else {
          Button("Once") { UsRSession.shared.respond(.once) }
          Button("In This Chat") { UsRSession.shared.respond(.chat) }.buttonStyle(.borderedProminent)
        }
      }
      .controlSize(.small)
      Text(approvalHint).editrFont(.caption2).foregroundStyle(.secondary)
    }
    .frame(maxHeight: .infinity, alignment: .top)
  }
  private var approvalHint: String {
    if case .confirm = approval.kind { return "Or say “allow” or “deny”." }
    return "Or say “allow”, “always” for this chat, or “deny”."
  }
}
