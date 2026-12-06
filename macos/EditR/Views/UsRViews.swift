import AppKit
import Combine
import SwiftUI

/// The chat header's Computer Use menu: Off, Direct, Hybrid or On-Device, what each needs, and
/// the steps taken so far.
struct ComputerUseMenu: View {
  @ObservedObject var room: WavRRoom
  @ObservedObject var session = UsRSession.shared
  var councilOn: Bool
  @State private var model: String?
  @State private var showingSteps = false

  var body: some View {
    Menu {
      Picker("Computer Use", selection: $room.computerUse) {
        ForEach(UsRMode.allCases, id: \.self) { mode in
          Text(mode.title).tag(mode).disabled(problem(mode) != nil)
        }
      }
      .pickerStyle(.inline)
      if let problem = problem(room.computerUse == .off ? .hybrid : room.computerUse) {
        Text(problem)
      }
      if let driver = room.driver, room.computerUse == .direct || room.computerUse == .hybrid {
        Text("\(driver.name) drives")
      }
      Divider()
      Button("Steps…", systemImage: "list.bullet") { showingSteps = true }.disabled(session.log.isEmpty)
      if !UsRScreen.canSeeScreen || !UsRScreen.canControl {
        Button("Give EditR Screen and Accessibility Permission…") { UsRScreen.requestPermissions() }
      }
    } label: {
      Label(room.computerUse == .off ? "Computer Use" : room.computerUse.title, systemImage: "cursorarrow.rays")
        .foregroundStyle(room.computerUse == .off ? AnyShapeStyle(.secondary) : AnyShapeStyle(.orange))
    }
    .menuStyle(.borderlessButton).fixedSize()
    .help(room.computerUse.detail)
    .disabled(councilOn)
    .task { model = await UsRDriver.model() }
    .onAppear { UsRBanner.shared.watch() }
    .popover(isPresented: $showingSteps) { UsRSteps(log: session.log).frame(width: 380, height: 320) }
    .sheet(
      item: Binding(get: { session.pending }, set: { if $0 == nil, session.pending != nil { session.respond(.deny) } })
    ) { UsRApprovalSheet(approval: $0) }
  }

  /// Why a mode can't be chosen now, or nil.
  private func problem(_ mode: UsRMode) -> String? {
    switch mode {
    case .off: return nil
    case .direct: return room.driver == nil ? "Add Claude Code, Codex or Gemini to the chat to drive." : nil
    case .hybrid:
      if room.driver == nil { return "Add Claude Code, Codex or Gemini to the chat to plan." }
      return model == nil ? "Load Mage-VL-Cowork in LM Studio." : nil
    case .onDevice: return model == nil ? "Load Mage-VL-Cowork in LM Studio." : nil
    }
  }
}

/// The owner's yes or no to one Computer Use request.
struct UsRApprovalSheet: View {
  let approval: UsRSession.Approval
  var body: some View {
    VStack(alignment: .leading, spacing: 14) {
      Label(approval.title, systemImage: "cursorarrow.rays").editrFont(.title3).bold()
      Text(approval.step).editrFont(.callout)
      Text(approval.message).editrFont(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
      if let data = approval.picture, let image = NSImage(data: data) {
        Image(nsImage: image).resizable().aspectRatio(contentMode: .fit).frame(maxHeight: 260)
          .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
      }
      HStack {
        Button("Deny", role: .cancel) { UsRSession.shared.respond(.deny) }.keyboardShortcut(.cancelAction)
        Spacer()
        if case .confirm = approval.kind {
          Button("Allow") { UsRSession.shared.respond(.once) }.keyboardShortcut(.defaultAction)
        } else {
          Button("Allow Once") { UsRSession.shared.respond(.once) }
          Button("Allow in This Chat") { UsRSession.shared.respond(.chat) }.keyboardShortcut(.defaultAction)
        }
      }
    }
    .padding(20).frame(width: 460)
  }
}

struct UsRSteps: View {
  let log: [UsRSession.Step]
  var body: some View {
    List(log.reversed()) { step in
      HStack(alignment: .firstTextBaseline) {
        Text(step.text).editrFont(.callout)
        Spacer()
        Text(step.date, style: .time).editrFont(.caption).foregroundStyle(.secondary)
      }
    }
  }
}

/// "AI is using this Mac" with Stop, floating at the top of the screen while Computer Use acts.
@MainActor final class UsRBanner {
  static let shared = UsRBanner()
  private var panel: NSPanel?
  private var watching: AnyCancellable?

  func watch() {
    guard watching == nil else { return }
    watching = UsRSession.shared.$acting.receive(on: RunLoop.main).sink { [weak self] step in
      self?.show(step)
    }
  }

  private func show(_ step: String?) {
    guard step != nil else {
      panel?.orderOut(nil)
      return
    }
    if panel == nil {
      let panel = NSPanel(
        contentRect: NSRect(x: 0, y: 0, width: 520, height: 44), styleMask: [.nonactivatingPanel, .borderless],
        backing: .buffered, defer: false)
      panel.level = .statusBar
      panel.isOpaque = false
      panel.backgroundColor = .clear
      panel.hasShadow = true
      panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary]
      panel.contentView = NSHostingView(rootView: UsRBannerView())
      self.panel = panel
    }
    guard let panel, let screen = NSScreen.main else { return }
    let frame = screen.visibleFrame
    panel.setFrameOrigin(NSPoint(x: frame.midX - panel.frame.width / 2, y: frame.maxY - panel.frame.height - 8))
    panel.orderFrontRegardless()
  }
}

private struct UsRBannerView: View {
  @ObservedObject var session = UsRSession.shared
  var body: some View {
    HStack(spacing: 10) {
      Image(systemName: "cursorarrow.rays").foregroundStyle(.white)
      VStack(alignment: .leading, spacing: 1) {
        Text("AI is using this Mac").bold()
        Text(session.acting ?? "").lineLimit(1).truncationMode(.tail).opacity(0.85)
      }
      .foregroundStyle(.white).editrFont(.caption)
      Spacer(minLength: 8)
      Button("Stop") { session.stop() }.buttonStyle(.borderedProminent).tint(.white.opacity(0.25))
        .help("Stop Computer Use (⌃⌥Esc). Moving the mouse or typing also stops it.")
    }
    .padding(.horizontal, 14).padding(.vertical, 6)
    .frame(width: 520, height: 44)
    .background(Color.orange.gradient, in: Capsule())
  }
}
