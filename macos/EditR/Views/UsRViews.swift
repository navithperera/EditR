import AppKit
import Combine
import SwiftUI

/// The chat header's Computer Use menu: whether the chat uses the Mac, its driver (the AI that
/// plans) and its executor (what looks and clicks), working in the background, showing the
/// AI's pointer, and the steps taken so far.
struct ComputerUseMenu: View {
  @ObservedObject var room: WavRRoom
  @ObservedObject var session = UsRSession.shared
  var councilOn: Bool
  @AppStorage(ScreenNotes.enabledKey) private var addsNotes = true
  @State private var model: String?
  @State private var showingSteps = false
  @State private var showingCrew = false
  @State private var installed: Set<AICommand.Kind> = []

  var body: some View {
    Menu {
      Toggle("Use This Mac", isOn: Binding(get: { room.computerUse != .off }, set: { turn($0) }))
      if let problem = problem(room.computerUse == .off ? startMode : room.computerUse) {
        Text(problem)
      }
      if room.computerUse != .off {
        Picker("Driver", selection: Binding(get: { room.computerUse == .onDevice ? "" : room.driver?.id ?? "" }, set: { drive($0) })) {
          ForEach(room.drivers(for: .hybrid), id: \.id) { member in
            Text(member.name).tag(member.id).selectionDisabled(!canDrive(member, with: executor))
          }
          Divider()
          Text("None: the Executor Works Alone").tag("").selectionDisabled(!executor.worksAlone)
        }
        Picker("Executor", selection: Binding(get: { executor }, set: { use($0) })) {
          ForEach(UsRExecutor.choices(installed: installed), id: \.self) { choice in
            Text(choice.title).tag(choice).selectionDisabled(!allowed(choice))
          }
        }
      }
      if room.computerUse == .crew {
        let workers = UsRCrewMember.workers(session.crew).count
        Button("Crew: \(workers) Worker\(workers == 1 ? "" : "s")…", systemImage: "person.3") { showingCrew = true }
      }
      Divider()
      Toggle("Work in the Background", isOn: $session.background)
      Toggle("Show AI Pointer", isOn: $session.showPointer)
      Toggle("Let Claude, Codex or Gemini Add Notes", isOn: $addsNotes)
      Button("Mark Something on Screen…", systemImage: "hand.point.up.left") { ScreenMarks.shared.begin(room) }
        .disabled(!ScreenMarks.works(in: room))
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

  /// The executor the chat uses, or would use when turned on.
  private var executor: UsRExecutor { UsRExecutor.of(room.computerUse == .off ? startMode : room.computerUse) ?? .driver }
  /// The mode turning Computer Use on starts in: new chats' from Settings, else their executor's.
  private var startMode: UsRMode {
    let mode = UsRMode.defaultForNewChats
    return mode != .off ? mode : UsRMode(rawValue: UserDefaults.standard.string(forKey: "usrExecutorMode") ?? "") ?? .direct
  }
  private func turn(_ on: Bool) {
    guard on else {
      room.computerUse = .off
      return
    }
    // Without an AI that can drive in that mode, a model on this Mac works alone when it can.
    let mode = startMode
    if problem(mode) == nil {
      room.computerUse = mode
    } else if executor.worksAlone, problem(.onDevice) == nil {
      room.computerUse = .onDevice
    }
  }
  /// Claude, Codex and Gemini drive with any executor; a planner on this Mac only with one on this Mac.
  private func canDrive(_ member: WavRRoom.Member, with executor: UsRExecutor) -> Bool {
    if case .command = member.engine { return true }
    return executor.worksAlone
  }
  private func drive(_ id: String) {
    if id.isEmpty {
      if executor.worksAlone { room.computerUse = .onDevice }
      return
    }
    room.driverID = id
    if room.computerUse == .onDevice { room.computerUse = .hybrid }
  }
  /// Whether the chat's driver can work with an executor.
  private func allowed(_ choice: UsRExecutor) -> Bool {
    if room.computerUse == .onDevice { return choice.worksAlone }
    guard let driver = room.driver else { return choice.worksAlone }
    return canDrive(driver, with: choice)
  }
  private func use(_ choice: UsRExecutor) {
    choice.choose()
    room.computerUse = choice.mode(alone: room.computerUse == .onDevice && choice.worksAlone)
  }

  /// Why a mode can't be chosen now, or nil.
  private func problem(_ mode: UsRMode) -> String? { mode.problem(hasDriver: !room.drivers(for: mode).isEmpty, localLoaded: model != nil) }
}

extension UsRMode {
  /// Why this mode can't be chosen in a chat now, or nil: from the Mac's menu and from phones.
  @MainActor func problem(hasDriver: Bool, localLoaded: Bool) -> String? {
    switch self {
    case .off, .hands: return nil
    case .direct: return hasDriver ? nil : "Add Claude Code, Codex or Gemini to the chat to drive."
    case .tandem, .crew: return hasDriver ? nil : "Add Claude Code, Codex or Gemini to the chat to lead."
    case .hybrid:
      if !hasDriver { return "Add an AI to the chat to plan: any model, including one on this Mac." }
      return localLoaded ? nil : UsRDriver.missing
    case .onDevice: return localLoaded ? nil : UsRDriver.missing
    }
  }
}

/// The steps Computer Use took in this chat, newest first.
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
  private var pointer: NSPanel?
  private var notes: NSPanel?
  private var notesBar: NSPanel?
  private var restButton: NSPanel?
  private var watching: AnyCancellable?

  private var styleChanges: AnyCancellable?

  private var liveChanges: [AnyCancellable] = []

  func watch() {
    if watching == nil {
      styleChanges = NotificationCenter.default.publisher(for: UserDefaults.didChangeNotification).receive(on: RunLoop.main)
        .sink { [weak self] _ in MainActor.assumeIsolated { self?.refresh() } }
      watching = UsRSession.shared.objectWillChange.receive(on: RunLoop.main).sink { [weak self] _ in
        // objectWillChange fires before the change; look once it has happened.
        DispatchQueue.main.async { MainActor.assumeIsolated { self?.refresh() } }
      }
      liveChanges.append(ScreenNotes.shared.objectWillChange.receive(on: RunLoop.main).sink { [weak self] _ in
        DispatchQueue.main.async { MainActor.assumeIsolated { self?.refresh() } }
      })
      let center = NotificationCenter.default
      for name in [NSApplication.didBecomeActiveNotification, NSApplication.didResignActiveNotification] {
        liveChanges.append(center.publisher(for: name).receive(on: RunLoop.main).sink { [weak self] _ in
          MainActor.assumeIsolated { self?.refresh() }
        })
      }
      // Live changes often (the meter); the bubble's size follows a few times a second.
      liveChanges.append(
        LiveVoice.shared.objectWillChange.merge(with: HandsFree.shared.objectWillChange)
          .throttle(for: .milliseconds(120), scheduler: DispatchQueue.main, latest: true)
          .sink { [weak self] _ in DispatchQueue.main.async { MainActor.assumeIsolated { self?.refresh() } } })
    }
    refresh()
  }

  /// Computer Use is working, waiting for an answer, or leading a crew.
  static func computerShows(_ session: UsRSession) -> Bool {
    session.acting != nil || session.pending != nil || session.crewActive > 0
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

  func refresh() {
    let session = UsRSession.shared
    guard let screen = NSScreen.screens.first else { return }
    // The one bubble: Computer Use with Stop, and Live voice, approvals and choices beneath.
    // While Live rests and an AI still works, the whole bar stays, so Stop is always there.
    let resting = LiveVoice.shared.resting
    let full = Self.computerShows(session) || LiveBubble.showsNow || (resting && session.isBusy)
    if resting, !full {
      if restButton == nil {
        restButton = panel(NSSize(width: 58, height: 56), level: .statusBar)
        restButton?.hasShadow = false
        restButton?.contentView = NSHostingView(rootView: LiveRestButton().modifier(WindowTheme()))
      }
      let frame = screen.visibleFrame
      restButton?.setFrame(NSRect(x: frame.maxX - 58, y: frame.midY - 28, width: 58, height: 56), display: true)
      restButton?.orderFrontRegardless()
    } else {
      restButton?.orderOut(nil)
    }
    if full {
      if banner == nil {
        banner = panel(NSSize(width: 520, height: 44), level: .statusBar)
        banner?.contentView = NSHostingView(rootView: UsRBannerView().modifier(WindowTheme()))
      }
      // Its size follows what it shows and the stop style chosen in Settings; it grows downward.
      let size = banner?.contentView?.fittingSize ?? NSSize(width: 520, height: 44)
      let frame = screen.visibleFrame
      banner?.setFrame(NSRect(x: frame.midX - size.width / 2, y: frame.maxY - size.height - 8, width: size.width, height: size.height), display: true)
      banner?.orderFrontRegardless()
    } else {
      banner?.orderOut(nil)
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
    // The AI's notes, under the banner and approvals so they can never cover either.
    let shown = ScreenNotes.shared.covered ? [] : ScreenNotes.shared.notes
    guard !shown.isEmpty else {
      notes?.orderOut(nil)
      notes?.contentView = nil
      notesBar?.orderOut(nil)
      return
    }
    let visible = screen.visibleFrame
    let area = CGRect(x: visible.minX - screen.frame.minX, y: screen.frame.maxY - visible.maxY, width: visible.width, height: visible.height)
    let below = NSWindow.Level(rawValue: NSWindow.Level.statusBar.rawValue - 1)
    if notes == nil { notes = panel(screen.frame.size, level: below, clickThrough: true) }
    if let host = notes?.contentView as? NSHostingView<ScreenNotesView> {
      host.rootView = ScreenNotesView(notes: shown, area: area)
    } else {
      notes?.contentView = NSHostingView(rootView: ScreenNotesView(notes: shown, area: area))
    }
    notes?.setFrame(screen.frame, display: true)
    notes?.orderFrontRegardless()
    if notesBar == nil {
      notesBar = panel(NSSize(width: 240, height: 36), level: .statusBar)
      notesBar?.contentView = NSHostingView(rootView: ScreenNotesBar().modifier(WindowTheme()))
    }
    let bar = notesBar?.contentView?.fittingSize ?? NSSize(width: 240, height: 36)
    notesBar?.setFrame(NSRect(x: visible.midX - bar.width / 2, y: visible.minY + 12, width: bar.width, height: bar.height), display: true)
    notesBar?.orderFrontRegardless()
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
  @Environment(\.theme) private var theme
  var body: some View {
    HStack(spacing: 3) {
      ForEach(["⌃", "⌥", "esc"], id: \.self) { key in
        Text(key).font(.system(size: 11, weight: .semibold, design: .rounded))
          .foregroundStyle(Color(atlasRGB: 0x2A2420))
          .fixedSize().padding(.horizontal, 5).frame(minWidth: 18, minHeight: 18)
          .background(.white, in: RoundedRectangle(cornerRadius: theme.style == .retro ? 0 : 4, style: .continuous))
          .shadow(color: .black.opacity(0.15), radius: 0, y: 1)
      }
    }
  }
}

/// The banner's Stop button, in the bar's strongest colour.
struct UsRStopLabel: View {
  @Environment(\.theme) private var theme
  var body: some View {
    Label("Stop", systemImage: "stop.fill").labelStyle(.titleAndIcon)
      .font(.system(size: 12, weight: .semibold)).foregroundStyle(theme.barButton.ink)
      .padding(.horizontal, 12).padding(.vertical, 6)
      .background(theme.barButton.fill, in: theme.barButtonShape)
      .contentShape(Rectangle())
  }
}

/// The one bubble at the top of the screen, for Computer Use and Live voice: what's happening and
/// how to stop it in the orange bar, and beneath it what EditR heard, what the AI is doing, its
/// latest reply, an approval or choice waiting for the owner, and the key instructions.
private struct UsRBannerView: View {
  @ObservedObject var session = UsRSession.shared
  @ObservedObject var voice = LiveVoice.shared
  @ObservedObject var handsFree = HandsFree.shared
  @AppStorage(UsRStopStyle.key) private var styleName = UsRStopStyle.both.rawValue
  @AppStorage(LiveTalkKey.key) private var talkKey = LiveTalkKey.handsFree.rawValue
  @State private var hovering = false
  @Environment(\.theme) private var theme
  private var style: UsRStopStyle { UsRStopStyle(rawValue: styleName) ?? .both }
  /// Computer Use is working or asking, rather than Live alone.
  private var working: Bool { UsRBanner.computerShows(session) }

  var body: some View {
    VStack(spacing: 6) {
      bar
      if voice.on || session.pending != nil { card }
    }
    .fixedSize()
  }

  // MARK: The orange bar

  private var bar: some View {
    HStack(spacing: 10) {
      Image(systemName: working ? "cursorarrow.rays" : "waveform").foregroundStyle(theme.barAccent)
      VStack(alignment: .leading, spacing: 1) {
        Text(headline).bold()
        Text(status).lineLimit(1).truncationMode(.tail).opacity(0.85)
      }
      .foregroundStyle(theme.barInk).editrFont(.caption)
      .frame(width: 250, alignment: .leading)
      if voice.on {
        if voice.speaking {
          Button { voice.interruptSpeaking() } label: { Image(systemName: "speaker.slash.fill") }
            .buttonStyle(.plain).foregroundStyle(theme.barInk).help("Stop reading this reply aloud")
        }
        Button { if voice.resting { voice.wake() } else { voice.muted.toggle() } } label: {
          Image(systemName: voice.muted || voice.resting ? "mic.slash.fill" : "mic.fill")
            .opacity(voice.muted || voice.resting ? 0.6 : 0.6 + Double(voice.level) * 0.4)
        }
        .contextMenu {
          Picker("Listen", selection: $talkKey) {
            ForEach(LiveTalkKey.allCases, id: \.self) { Text($0.title).tag($0.rawValue) }
          }.pickerStyle(.inline)
        }
        .buttonStyle(.plain).foregroundStyle(theme.barInk)
        .help(voice.muted ? "Listen again" : "Mute: stop listening for now; Live stays on. Right-click for push to talk")
        if let room = voice.room, ScreenMarks.works(in: room) {
          Button { ScreenMarks.shared.begin(room) } label: { Image(systemName: "hand.point.up.left.fill") }
            .buttonStyle(.plain).foregroundStyle(theme.barInk).help("Mark something on the screen, then type or talk about it")
        }
      }
      if voice.on, !voice.resting {
        Button { voice.rest() } label: { Image(systemName: "arrow.right.to.line") }
          .buttonStyle(.plain).foregroundStyle(theme.barInk).help("Shrink Live to the side and turn the microphone off. Press the small button to talk again")
      }
      if working {
        if style.showsHint { hint }
        if style.showsButton {
          Button { session.stop() } label: { UsRStopLabel() }.buttonStyle(.plain)
            .help(stopHelp)
        }
      } else if voice.on {
        Button { voice.stop() } label: { Image(systemName: "xmark.circle.fill").font(.system(size: 17)) }
          .buttonStyle(.plain).foregroundStyle(theme.barInk).help("End Live voice")
      }
    }
    .padding(.leading, 14).padding(.trailing, 8).padding(.vertical, 6)
    .frame(height: 44)
    .liveBar(level: voice.on ? (voice.listens ? voice.level : 0) : nil)
  }

  /// The bubble that says how to stop; a button too when the style says so.
  @ViewBuilder private var hint: some View {
    let bubble = HStack(spacing: 6) {
      UsRStopKeys()
      Text("to stop").font(.system(size: 11, weight: .medium)).foregroundStyle(theme.barInk)
      if style == .clickableHint {
        Image(systemName: "stop.circle.fill").font(.system(size: 15)).foregroundStyle(theme.barInk)
      }
    }
    .padding(.horizontal, 8).padding(.vertical, 5)
    .background(theme.barInk.opacity(hovering && style == .clickableHint ? 0.2 : 0.1), in: theme.barButtonShape)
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
    if session.pending != nil { return "Waiting for you" }
    if working {
      if session.paused { return "Computer Use is paused" }
      if session.borrowing != nil { return "Borrowing your screen for a moment" }
      if session.crewActive > 1 { return session.worksInBackground ? "A crew is working in the background" : "A crew is taking turns on this Mac" }
      return session.worksInBackground ? "AI is working in the background" : "AI is using this Mac"
    }
    if voice.loading { return "Loading \(voice.engineInUse.name)…" }
    if voice.speaking { return "Speaking…" }
    if voice.muted { return "Live is muted" }
    if voice.talkKey != .handsFree, !voice.talking { return "Hold \(voice.talkKey.name) to talk" }
    return handsFree.on ? "Live with Computer Use" : "Live"
  }
  private var status: String {
    if let pending = session.pending { return pending.title }
    if session.paused { return voice.on ? "Say “continue” to go on" : "Press Stop, or continue from the chat" }
    if let borrowing = session.borrowing { return borrowing }
    if let acting = session.acting { return acting }
    if session.crewActive > 0 { return "\(session.crewActive) worker\(session.crewActive == 1 ? " is" : "s are") at work" }
    if voice.on, !voice.heard.isEmpty { return "Hearing you…" }
    if let room = voice.room, !room.typing.isEmpty { return "\(room.typing.sorted().joined(separator: ", ")) is thinking…" }
    return voice.on ? "Listening" : ""
  }

  private var stopHelp: String {
    "Stop Computer Use (⌃⌥Esc)." + (session.worksInBackground ? "" : " Using the mouse or keyboard yourself also stops it.")
  }

  // MARK: The card beneath

  private var card: some View {
    VStack(alignment: .leading, spacing: 8) {
      if !voice.heard.isEmpty {
        Text("“\(voice.heard)”").italic().editrFont(.callout).lineLimit(2).truncationMode(.head)
      }
      if let pending = session.pending {
        approval(pending)
      } else if let reply = voice.lastReply {
        VStack(alignment: .leading, spacing: 2) {
          Text(reply.sender).editrFont(.caption).bold().foregroundStyle(theme.barAccent == theme.barInk ? theme.primary : theme.barAccent)
          Text(LocalizedStringKey(LiveVoice.forSpeech(reply.text, limit: 420))).editrFont(.callout).lineLimit(6)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        // The AI asks the owner to pick: each option is a button, or say it.
        let choices = HandsFree.choices(in: reply.text)
        if !choices.isEmpty {
          HStack(spacing: 6) {
            ForEach(choices, id: \.self) { choice in
              Button(choice) { voice.room?.steer(choice) }.controlSize(.small)
            }
          }
        }
      }
      if !voice.issue.isEmpty {
        Label(voice.issue, systemImage: "exclamationmark.triangle").editrFont(.caption).foregroundStyle(.orange)
      }
      HStack(alignment: .firstTextBaseline, spacing: 8) {
        Text(instructions).editrFont(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        Spacer(minLength: 4)
        if voice.on {
          Button("Open EditR", systemImage: "macwindow") { open() }.labelStyle(.iconOnly).help("Bring EditR to the front")
          if working {
            Button("End Live", systemImage: "xmark.circle") { voice.stop() }.labelStyle(.iconOnly).help("End Live voice")
          }
        }
      }
      .buttonStyle(.borderless)
    }
    .padding(12)
    .frame(width: 500, alignment: .leading)
    .liveCard()
  }

  @ViewBuilder private func approval(_ pending: UsRSession.Approval) -> some View {
    VStack(alignment: .leading, spacing: 6) {
      Text(pending.step).editrFont(.callout).lineLimit(pending.isSteps ? nil : 3)
      Text(pending.message).editrFont(.caption).foregroundStyle(.secondary).lineLimit(3)
      if let data = pending.picture, let image = NSImage(data: data) {
        Image(nsImage: image).resizable().aspectRatio(contentMode: .fit).frame(maxHeight: 150)
          .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
      }
      HStack {
        Button("Deny", role: .cancel) { session.respond(.deny) }
        Spacer()
        if pending.once {
          Button(pending.isSteps ? "Run" : "Allow") { session.respond(.once) }.buttonStyle(.borderedProminent)
        } else {
          Button("Allow Once") { session.respond(.once) }
          Button("Allow in This Chat") { session.respond(.chat) }.buttonStyle(.borderedProminent)
        }
      }
    }
  }

  /// The key instructions for what's on now.
  private var instructions: String {
    if let pending = session.pending {
      guard voice.on else { return "Choose below. Computer Use waits for your answer." }
      if pending.once { return "Say “allow” or “deny”, or click." }
      return "Say “allow”, “always” for this chat, or “deny”, or click."
    }
    if working {
      let stop = session.worksInBackground ? "⌃⌥Esc stops it." : "⌃⌥Esc or moving the mouse stops it."
      return voice.on ? "Talk to steer it. Say “pause”, “continue” or “stop”. " + stop : stop
    }
    if !HandsFree.choices(in: voice.lastReply?.text ?? "").isEmpty { return "Say an option or click it." }
    return handsFree.on
      ? "Say what to do on your Mac, then watch it work."
      : "Talk and pause to send." + (LiveVoice.readsReplies && LiveVoice.interrupts ? " Talk over a reply to stop it." : "")
  }

  private func open() {
    NSApp.activate()
    if let window = NSApp.windows.first(where: { $0.canBecomeMain && !($0 is NSPanel) }) { window.makeKeyAndOrderFront(nil) }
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
  @State private var localLoaded = false
  @State private var available: UInt64 = UsRCrewMember.availableBytes()
  @ObservedObject private var lmStudio = LocalModels.shared
  /// The model on this Mac in LM Studio, whose effort the crew's workers on this Mac use.
  private var localKey: String? { UsRDriver.local.pick(from: lmStudio.models.map(\.key)) }

  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      ForEach($session.crew) { $member in
        HStack {
          Image(systemName: member.isLocal ? "desktopcomputer" : "cloud").foregroundStyle(.secondary).frame(width: 18)
          Text(member.name)
          Spacer()
          EffortPicker(engine: member.isLocal ? UsREffort.lmStudio : member.engine, model: member.isLocal ? localKey ?? member.model : member.model)
            .labelsHidden().fixedSize().help("How hard \(member.name) thinks")
          Stepper(value: $member.count, in: 1...(member.isLocal ? 4 : 8)) { Text("× \(member.count)").monospacedDigit() }
            .fixedSize()
          Button("Remove", systemImage: "minus.circle") { session.crew.removeAll { $0.id == member.id } }
            .labelStyle(.iconOnly).buttonStyle(.borderless).disabled(session.crew.count == 1)
        }
      }
      Menu("Add a Worker", systemImage: "plus") {
        Button("This Mac (\(UsRDriver.local.title))") { add(.local) }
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
      localLoaded = await UsRDriver.model() != nil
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
  private var room: (local: Int, cloud: Int) { UsRCrewMember.room(for: session.crew, available: available, localLoaded: localLoaded) }
  private var fits: Bool { UsRCrewMember.fitted(session.crew, room: room) == session.crew }
  private var fitNote: String {
    let total = session.crew.reduce(0) { $0 + $1.count }
    let gigabytes = String(format: "%.1f", Double(available) / 1_073_741_824)
    if fits {
      return "\(total) worker\(total == 1 ? "" : "s"). \(gigabytes) GB free now: room for up to \(room.local) on this Mac and \(room.cloud) in the cloud."
        + (session.crew.contains(where: \.isLocal) ? " LM Studio runs as many tasks on this Mac at once as its Max Concurrent Predictions allows; the rest wait." : "")
    }
    let fitted = UsRCrewMember.fitted(session.crew, room: room).reduce(0) { $0 + $1.count }
    return "Only \(fitted) of \(total) workers fit in the \(gigabytes) GB free now, so the crew starts with \(fitted). This keeps your Mac from swapping."
  }
}

/// A model's effort for Computer Use: Default, or one of the levels it offers. The level is kept
/// per model, so it holds wherever that model drives or executes.
struct EffortPicker: View {
  let engine: String
  let model: String
  var title = "Effort"
  var detail = ""
  @State private var level = ""
  var body: some View {
    let levels = UsREffort.levels(engine, model)
    if !levels.isEmpty {
      Picker(selection: Binding(get: { level }, set: { level = $0; UsREffort.set($0, engine, model) })) {
        Text(UsREffort.title("")).tag("")
        ForEach(levels, id: \.self) { Text(UsREffort.title($0)).tag($0) }
      } label: {
        if detail.isEmpty {
          Text(title)
        } else {
          VStack(alignment: .leading, spacing: 2) {
            Text(title)
            Text(detail).editrFont(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
          }
        }
      }
      .onAppear { level = UsREffort.get(engine, model) }
      .onChange(of: UsREffort.id(engine, model)) { level = UsREffort.get(engine, model) }
    }
  }
}
