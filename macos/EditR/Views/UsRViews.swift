import AppKit
import Combine
import SwiftUI

/// The chat header's Computer Use menu: the mode, which AI drives, Tandem's small model,
/// working in the background, showing the AI's pointer, and the steps taken so far.
struct ComputerUseMenu: View {
  @ObservedObject var room: WavRRoom
  @ObservedObject var session = UsRSession.shared
  var councilOn: Bool
  @State private var model: String?
  @State private var showingSteps = false
  @State private var installed: Set<AICommand.Kind> = []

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
      if room.computerUse.hasDriver, room.drivers.count > 1 {
        Picker("Driver", selection: Binding(get: { room.driver?.id ?? "" }, set: { room.driverID = $0 })) {
          ForEach(room.drivers, id: \.id) { Text($0.name).tag($0.id) }
        }
      } else if room.computerUse.hasDriver, let driver = room.driver {
        Text("\(driver.name) drives")
      }
      if room.computerUse == .tandem {
        Picker("Hands", selection: $session.hands) {
          ForEach(handsChoices, id: \.self) { Text($0.name).tag($0) }
        }
      }
      Divider()
      Toggle("Work in the Background", isOn: $session.background)
      Toggle("Show AI Pointer", isOn: $session.showPointer)
      Button("Steps…", systemImage: "list.bullet") { showingSteps = true }.disabled(session.log.isEmpty)
      if !UsRScreen.canSeeScreen || !UsRScreen.canControl {
        Button("Give EditR Screen and Accessibility Permission…") { UsRScreen.requestPermissions() }
      }
    } label: {
      Label(room.computerUse == .off ? "Computer Use" : room.computerUse.title, systemImage: "cursorarrow.rays")
        .foregroundStyle(room.computerUse == .off ? AnyShapeStyle(.secondary) : AnyShapeStyle(.orange))
    }
    .menuStyle(.borderlessButton).fixedSize()
    .help(room.computerUse.detail + (session.background ? " In the background: one app's window, without your pointer or keyboard." : ""))
    .disabled(councilOn)
    .task {
      model = await UsRDriver.model()
      installed = Set(await Task.detached { AICommand.installed() }.value.map(\.kind))
    }
    .onAppear { UsRBanner.shared.watch() }
    .popover(isPresented: $showingSteps) { UsRSteps(log: session.log).frame(width: 380, height: 320) }
  }

  private var handsChoices: [UsRSession.Hands] {
    UsRSession.handsChoices(installed: installed, current: session.hands)
  }

  /// Why a mode can't be chosen now, or nil.
  private func problem(_ mode: UsRMode) -> String? {
    switch mode {
    case .off, .hands: return nil
    case .direct: return room.driver == nil ? "Add Claude Code, Codex or Gemini to the chat to drive." : nil
    case .tandem: return room.driver == nil ? "Add Claude Code, Codex or Gemini to the chat to plan." : nil
    case .hybrid:
      if room.driver == nil { return "Add Claude Code, Codex or Gemini to the chat to plan." }
      return model == nil ? "Load Mage-VL-Cowork in LM Studio." : nil
    case .onDevice: return model == nil ? "Load Mage-VL-Cowork in LM Studio." : nil
    }
  }
}

/// The owner's yes or no to one Computer Use request.
struct UsRApprovalView: View {
  let approval: UsRSession.Approval
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      Label(approval.title, systemImage: "cursorarrow.rays").editrFont(.title3).bold()
      Text(approval.step).editrFont(.callout)
      Text(approval.message).editrFont(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
      if let data = approval.picture, let image = NSImage(data: data) {
        Image(nsImage: image).resizable().aspectRatio(contentMode: .fit).frame(maxHeight: 240)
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
    .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    .overlay(RoundedRectangle(cornerRadius: 16, style: .continuous).strokeBorder(Color.orange.opacity(0.6), lineWidth: 2))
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

/// A floating panel that can take clicks and keys without bringing EditR forward.
private final class FloatingPanel: NSPanel {
  override var canBecomeKey: Bool { true }
}

/// The panels Computer Use floats above every app, so they show while EditR steps aside: the
/// banner with Stop, approvals, and the AI's pointer.
@MainActor final class UsRBanner {
  static let shared = UsRBanner()
  private var banner: NSPanel?
  private var approval: NSPanel?
  private var pointer: NSPanel?
  private var watching: AnyCancellable?

  func watch() {
    guard watching == nil else { return }
    watching = UsRSession.shared.objectWillChange.receive(on: RunLoop.main).sink { [weak self] _ in
      // objectWillChange fires before the change; look once it has happened.
      DispatchQueue.main.async { MainActor.assumeIsolated { self?.refresh() } }
    }
  }

  private func panel(_ size: NSSize, level: NSWindow.Level, clickThrough: Bool = false, key: Bool = false) -> NSPanel {
    let rect = NSRect(origin: .zero, size: size)
    let panel: NSPanel =
      key
      ? FloatingPanel(contentRect: rect, styleMask: [.nonactivatingPanel, .borderless], backing: .buffered, defer: false)
      : NSPanel(contentRect: rect, styleMask: [.nonactivatingPanel, .borderless], backing: .buffered, defer: false)
    panel.level = level
    panel.isOpaque = false
    panel.backgroundColor = .clear
    panel.hasShadow = !clickThrough
    panel.ignoresMouseEvents = clickThrough
    panel.canHide = false
    panel.hidesOnDeactivate = false
    panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
    return panel
  }

  private func refresh() {
    let session = UsRSession.shared
    guard let screen = NSScreen.screens.first else { return }
    // The banner with Stop.
    if session.acting != nil || session.pending != nil {
      if banner == nil {
        banner = panel(NSSize(width: 520, height: 44), level: .statusBar)
        banner?.contentView = NSHostingView(rootView: UsRBannerView())
      }
      let frame = screen.visibleFrame
      banner?.setFrameOrigin(NSPoint(x: frame.midX - 260, y: frame.maxY - 52))
      banner?.orderFrontRegardless()
    } else {
      banner?.orderOut(nil)
    }
    // An approval, in the middle of the screen.
    if let pending = session.pending {
      let view = NSHostingView(rootView: UsRApprovalView(approval: pending))
      let size = view.fittingSize
      if approval == nil { approval = panel(size, level: .modalPanel, key: true) }
      approval?.contentView = view
      approval?.setContentSize(size)
      approval?.setFrameOrigin(NSPoint(x: screen.visibleFrame.midX - size.width / 2, y: screen.visibleFrame.midY - size.height / 2))
      approval?.orderFrontRegardless()
      approval?.makeKey()
    } else {
      approval?.orderOut(nil)
    }
    // The AI's pointer, over the main display.
    if session.showPointer, session.pointer != nil {
      if pointer == nil {
        pointer = panel(screen.frame.size, level: .screenSaver, clickThrough: true)
        pointer?.contentView = NSHostingView(rootView: UsRPointerView())
      }
      pointer?.setFrame(screen.frame, display: false)
      pointer?.orderFrontRegardless()
    } else {
      pointer?.orderOut(nil)
    }
  }
}

private struct UsRBannerView: View {
  @ObservedObject var session = UsRSession.shared
  var body: some View {
    HStack(spacing: 10) {
      Image(systemName: "cursorarrow.rays").foregroundStyle(.white)
      VStack(alignment: .leading, spacing: 1) {
        Text(session.background ? "AI is working in the background" : "AI is using this Mac").bold()
        Text(session.pending != nil ? "Waiting for your answer" : session.acting ?? "").lineLimit(1).truncationMode(.tail).opacity(0.85)
      }
      .foregroundStyle(.white).editrFont(.caption)
      Spacer(minLength: 8)
      Button("Stop") { session.stop() }.buttonStyle(.borderedProminent).tint(.white.opacity(0.25))
        .help("Stop Computer Use (⌃⌥Esc). In the foreground, moving the mouse or typing also stops it.")
    }
    .padding(.horizontal, 14).padding(.vertical, 6)
    .frame(width: 520, height: 44)
    .background(Color.orange.gradient, in: Capsule())
  }
}

/// Where the AI points: an orange pointer with the AI's name, gliding to each new spot.
private struct UsRPointerView: View {
  @ObservedObject var session = UsRSession.shared
  var body: some View {
    GeometryReader { _ in
      if let pointer = session.pointer {
        HStack(alignment: .top, spacing: 2) {
          Image(systemName: "cursorarrow").font(.system(size: 26, weight: .bold))
            .foregroundStyle(.orange).shadow(color: .black.opacity(0.4), radius: 2)
          Text(pointer.label).font(.system(size: 11, weight: .semibold)).foregroundStyle(.white)
            .padding(.horizontal, 6).padding(.vertical, 2).background(Color.orange, in: Capsule())
            .offset(y: 18)
        }
        .fixedSize()
        .position(x: pointer.point.x + 40, y: pointer.point.y + 16)
        .animation(.easeInOut(duration: 0.35), value: pointer.point.x)
        .animation(.easeInOut(duration: 0.35), value: pointer.point.y)
      }
    }
    .ignoresSafeArea()
  }
}
