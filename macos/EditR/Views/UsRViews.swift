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
  @State private var showingCrew = false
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
      if room.computerUse == .crew {
        let workers = UsRCrewMember.workers(session.crew).count
        Button("Crew: \(workers) Worker\(workers == 1 ? "" : "s")…", systemImage: "person.3") { showingCrew = true }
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
    .popover(isPresented: $showingCrew) {
      VStack(alignment: .leading, spacing: 12) {
        Text("Crew").editrFont(.title3).bold()
        Text("The driver leads; each worker takes a task and works in its own app.").editrFont(.callout).foregroundStyle(.secondary)
        CrewEditor()
      }
      .padding(16).frame(width: 400)
    }
  }

  private var handsChoices: [UsRSession.Hands] {
    UsRSession.handsChoices(installed: installed, current: session.hands)
  }

  /// Why a mode can't be chosen now, or nil.
  private func problem(_ mode: UsRMode) -> String? { mode.problem(hasDriver: room.driver != nil, mageLoaded: model != nil) }
}

extension UsRMode {
  /// Why this mode can't be chosen in a chat now, or nil: from the Mac's menu and from phones.
  func problem(hasDriver: Bool, mageLoaded: Bool) -> String? {
    switch self {
    case .off, .hands: return nil
    case .direct: return hasDriver ? nil : "Add Claude Code, Codex or Gemini to the chat to drive."
    case .tandem, .crew: return hasDriver ? nil : "Add Claude Code, Codex or Gemini to the chat to lead."
    case .hybrid:
      if !hasDriver { return "Add Claude Code, Codex or Gemini to the chat to plan." }
      return mageLoaded ? nil : "Load Mage-VL-Cowork in LM Studio."
    case .onDevice: return mageLoaded ? nil : "Load Mage-VL-Cowork in LM Studio."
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

  private var styleChanges: AnyCancellable?

  func watch() {
    guard watching == nil else { return }
    styleChanges = NotificationCenter.default.publisher(for: UserDefaults.didChangeNotification).receive(on: RunLoop.main)
      .sink { [weak self] _ in MainActor.assumeIsolated { self?.refresh() } }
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
    if session.acting != nil || session.pending != nil || session.crewActive > 0 {
      if banner == nil {
        banner = panel(NSSize(width: 520, height: 44), level: .statusBar)
        banner?.contentView = NSHostingView(rootView: UsRBannerView())
      }
      // The banner's width follows the stop style chosen in Settings.
      let size = banner?.contentView?.fittingSize ?? NSSize(width: 520, height: 44)
      banner?.setContentSize(size)
      let frame = screen.visibleFrame
      banner?.setFrameOrigin(NSPoint(x: frame.midX - size.width / 2, y: frame.maxY - size.height - 8))
      banner?.orderFrontRegardless()
    } else {
      banner?.orderOut(nil)
    }
    // An approval, in the middle of the screen; hands-free asks in the Live bubble instead.
    if let pending = session.pending, !HandsFree.shared.on {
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
    if session.showPointer, !session.pointers.isEmpty {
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

/// How the banner offers a way out of Computer Use, from Settings. ⌃⌥Esc always stops it.
enum UsRStopStyle: String, CaseIterable, Sendable {
  /// A Stop button, with the shortcut beside it.
  case both
  /// The shortcut hint alone, which is also a button.
  case clickableHint
  /// A Stop button alone.
  case button
  /// The shortcut hint alone, not clickable: stop with the keys.
  case hint

  static let key = "usrStopStyle"
  static var saved: UsRStopStyle { UsRStopStyle(rawValue: UserDefaults.standard.string(forKey: key) ?? "") ?? .both }

  var title: String {
    switch self {
    case .both: "Stop button and shortcut"
    case .clickableHint: "Shortcut you can click"
    case .button: "Stop button only"
    case .hint: "Shortcut only"
    }
  }
  var showsButton: Bool { self == .both || self == .button }
  var showsHint: Bool { self != .button }
}

/// The keys that stop Computer Use, drawn as keycaps: ⌃ ⌥ esc.
struct UsRStopKeys: View {
  var tint: Color = .orange
  var body: some View {
    HStack(spacing: 3) {
      ForEach(["⌃", "⌥", "esc"], id: \.self) { key in
        Text(key).font(.system(size: 11, weight: .semibold, design: .rounded))
          .foregroundStyle(tint)
          .padding(.horizontal, 5).frame(minWidth: 18, minHeight: 18)
          .background(.white, in: RoundedRectangle(cornerRadius: 4, style: .continuous))
          .shadow(color: .black.opacity(0.15), radius: 0, y: 1)
      }
    }
  }
}

/// The banner's Stop button: white on the orange, like the shortcut bubble.
struct UsRStopLabel: View {
  var body: some View {
    Label("Stop", systemImage: "stop.fill").labelStyle(.titleAndIcon)
      .font(.system(size: 12, weight: .semibold)).foregroundStyle(.orange)
      .padding(.horizontal, 12).padding(.vertical, 6)
      .background(.white, in: Capsule())
      .contentShape(Capsule())
  }
}

private struct UsRBannerView: View {
  @ObservedObject var session = UsRSession.shared
  @ObservedObject var voice = LiveVoice.shared
  @AppStorage(UsRStopStyle.key) private var styleName = UsRStopStyle.both.rawValue
  @State private var hovering = false
  private var style: UsRStopStyle { UsRStopStyle(rawValue: styleName) ?? .both }

  var body: some View {
    HStack(spacing: 10) {
      Image(systemName: "cursorarrow.rays").foregroundStyle(.white)
      VStack(alignment: .leading, spacing: 1) {
        Text(headline).bold()
        Text(status).lineLimit(1).truncationMode(.tail).opacity(0.85)
      }
      .foregroundStyle(.white).editrFont(.caption)
      .frame(width: 250, alignment: .leading)
      if voice.on {
        Image(systemName: voice.muted ? "mic.slash.fill" : "mic.fill").foregroundStyle(.white)
          .opacity(voice.muted ? 0.6 : 0.6 + Double(voice.level) * 0.4)
          .help(voice.muted ? "Live is muted" : "Live is listening: talk to steer, or say pause or stop")
      }
      if style.showsHint { hint }
      if style.showsButton {
        Button { session.stop() } label: { UsRStopLabel() }.buttonStyle(.plain)
          .help(stopHelp)
      }
    }
    .padding(.leading, 14).padding(.trailing, 8).padding(.vertical, 6)
    .frame(height: 44)
    .background(Color.orange.gradient, in: Capsule())
    .fixedSize()
  }

  /// The bubble that says how to stop; a button too when the style says so.
  @ViewBuilder private var hint: some View {
    let bubble = HStack(spacing: 6) {
      UsRStopKeys()
      Text("to stop").font(.system(size: 11, weight: .medium)).foregroundStyle(.white)
      if style == .clickableHint {
        Image(systemName: "stop.circle.fill").font(.system(size: 15)).foregroundStyle(.white)
      }
    }
    .padding(.horizontal, 8).padding(.vertical, 5)
    .background(.white.opacity(hovering && style == .clickableHint ? 0.35 : 0.2), in: Capsule())
    .overlay(Capsule().strokeBorder(.white.opacity(0.35), lineWidth: 0.5))
    if style == .clickableHint {
      Button { session.stop() } label: { bubble }
        .buttonStyle(.plain).onHover { hovering = $0 }
        .help(stopHelp)
        .accessibilityLabel("Stop Computer Use")
    } else {
      bubble.help(stopHelp).accessibilityLabel("Press Control Option Escape to stop Computer Use")
    }
  }

  private var headline: String {
    if session.paused { return "Computer Use is paused" }
    if session.borrowing != nil { return "Borrowing your screen for a moment" }
    if session.crewActive > 1 { return session.worksInBackground ? "A crew is working in the background" : "A crew is taking turns on this Mac" }
    return session.worksInBackground ? "AI is working in the background" : "AI is using this Mac"
  }
  private var status: String {
    if session.pending != nil { return "Waiting for your answer" }
    if session.paused { return voice.on ? "Say “continue” to go on" : "Press Stop, or continue from the chat" }
    if let borrowing = session.borrowing { return borrowing }
    if voice.on, !voice.heard.isEmpty { return "You: " + voice.heard }
    return session.acting ?? (session.crewActive > 0 ? "\(session.crewActive) worker\(session.crewActive == 1 ? " is" : "s are") at work" : "")
  }

  private var stopHelp: String {
    "Stop Computer Use (⌃⌥Esc)." + (session.worksInBackground ? "" : " Using the mouse or keyboard yourself also stops it.")
  }
}

/// Where the AI points: an orange pointer with the AI's name, gliding to each new spot.
private struct UsRPointerView: View {
  @ObservedObject var session = UsRSession.shared
  /// Crew workers get their own colours, so you can tell their pointers apart.
  static let colors: [Color] = [.orange, .pink, .purple, .teal, .indigo, .green, .brown, .cyan]
  var body: some View {
    GeometryReader { _ in
      let pointers = session.pointers.sorted { $0.value.label < $1.value.label }
      ForEach(Array(pointers.enumerated()), id: \.element.key) { index, entry in
        let color = Self.colors[index % Self.colors.count]
        HStack(alignment: .top, spacing: 2) {
          Image(systemName: "cursorarrow").font(.system(size: 26, weight: .bold))
            .foregroundStyle(color).shadow(color: .black.opacity(0.4), radius: 2)
          Text(entry.value.label).font(.system(size: 11, weight: .semibold)).foregroundStyle(.white)
            .padding(.horizontal, 6).padding(.vertical, 2).background(color, in: Capsule())
            .offset(y: 18)
        }
        .fixedSize()
        .position(x: entry.value.point.x + 40, y: entry.value.point.y + 16)
        .animation(.easeInOut(duration: 0.35), value: entry.value.point.x)
        .animation(.easeInOut(duration: 0.35), value: entry.value.point.y)
      }
    }
    .ignoresSafeArea()
  }
}

/// The crew's workers: which models, how many of each, and how many fit in memory now.
struct CrewEditor: View {
  @ObservedObject var session = UsRSession.shared
  @State private var installed: Set<AICommand.Kind> = []
  @State private var mageLoaded = false
  @State private var available: UInt64 = UsRCrewMember.availableBytes()

  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      ForEach($session.crew) { $member in
        HStack {
          Image(systemName: member.isLocal ? "desktopcomputer" : "cloud").foregroundStyle(.secondary).frame(width: 18)
          Text(member.name)
          Spacer()
          Stepper(value: $member.count, in: 1...(member.isLocal ? 4 : 8)) { Text("× \(member.count)").monospacedDigit() }
            .fixedSize()
          Button("Remove", systemImage: "minus.circle") { session.crew.removeAll { $0.id == member.id } }
            .labelStyle(.iconOnly).buttonStyle(.borderless).disabled(session.crew.count == 1)
        }
      }
      Menu("Add a Worker", systemImage: "plus") {
        Button("Mage (on this Mac)") { add(.mage) }
        Divider()
        ForEach(UsRSession.handsChoices(installed: installed, current: .haiku), id: \.self) { hands in
          Button(hands.name) { add(.cloud(hands)) }
        }
      }
      .fixedSize()
      Text(fitNote).editrFont(.caption).foregroundStyle(fits ? AnyShapeStyle(.secondary) : AnyShapeStyle(.orange))
        .fixedSize(horizontal: false, vertical: true)
      if !session.worksInBackground {
        Label("Turn on Work in the Background so the crew works at the same time. In the foreground they take turns.", systemImage: "info.circle")
          .editrFont(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
      }
    }
    .task {
      installed = Set(await Task.detached { AICommand.installed() }.value.map(\.kind))
      mageLoaded = await UsRDriver.model() != nil
      available = UsRCrewMember.availableBytes()
    }
  }

  private func add(_ member: UsRCrewMember) {
    if let index = session.crew.firstIndex(where: { $0.id == member.id }) {
      session.crew[index].count += 1
    } else {
      session.crew.append(member)
    }
  }
  private var room: (local: Int, cloud: Int) { UsRCrewMember.room(for: session.crew, available: available, mageLoaded: mageLoaded) }
  private var fits: Bool { UsRCrewMember.fitted(session.crew, room: room) == session.crew }
  private var fitNote: String {
    let total = session.crew.reduce(0) { $0 + $1.count }
    let gigabytes = String(format: "%.1f", Double(available) / 1_073_741_824)
    if fits {
      return "\(total) worker\(total == 1 ? "" : "s"). \(gigabytes) GB free now: room for up to \(room.local) on this Mac and \(room.cloud) in the cloud."
        + (session.crew.contains(where: \.isLocal) ? " LM Studio runs as many Mage tasks at once as its Max Concurrent Predictions allows; the rest wait." : "")
    }
    let fitted = UsRCrewMember.fitted(session.crew, room: room).reduce(0) { $0 + $1.count }
    return "Only \(fitted) of \(total) workers fit in the \(gigabytes) GB free now, so the crew starts with \(fitted). This keeps your Mac from swapping."
  }
}
