import Carbon.HIToolbox
import SwiftUI

/// Carbon registers only the chosen chord. No keyboard monitoring or
/// Accessibility permission is needed to open the prompt.
@MainActor final class QuickAccess: ObservableObject {
  static let shared = QuickAccess()
  enum Action: UInt32, CaseIterable { case computer = 1, capture = 2, talk = 3, live = 4
    var title: String {
      switch self {
      case .computer: "Computer Use"
      case .capture: "Quick capture"
      case .talk: "Push to talk (dictate)"
      case .live: "Push to Live"
      }
    }
  }
  struct Chord: Identifiable {
    let key: Int
    let name: String
    var id: Int { key }
  }
  static let choices = [
    Chord(key: kVK_Space, name: "Space"), Chord(key: kVK_ANSI_Q, name: "Q"),
    Chord(key: kVK_ANSI_E, name: "E"), Chord(key: kVK_ANSI_R, name: "R"),
    Chord(key: kVK_ANSI_C, name: "C"), Chord(key: kVK_ANSI_K, name: "K")
  ]
  private var handler: EventHandlerRef?
  private var registrations: [Action: EventHotKeyRef] = [:]
  @Published private(set) var keys: [Action: Int] = [:]
  @Published private(set) var issue = ""
  private var panel: NSPanel?
  var mainWindow: OpenWindowAction?
  func showMain() {
    NSApp.setActivationPolicy(.regular)
    mainWindow?(id: "main")
    NSApp.activate()
  }
  private var stopMonitor: Any?
  func install() {
    guard handler == nil else { return }
    var specs = [kEventHotKeyPressed, kEventHotKeyReleased].map {
      EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32($0))
    }
    let status = InstallEventHandler(GetApplicationEventTarget(), { _, event, _ in
      guard let event else { return OSStatus(eventNotHandledErr) }
      var key = EventHotKeyID(signature: 0, id: 0)
      let result = GetEventParameter(event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID),
        nil, MemoryLayout<EventHotKeyID>.size, nil, &key)
      guard result == noErr, key.signature == 0x45645251, let action = Action(rawValue: key.id)
      else { return OSStatus(eventNotHandledErr) }
      let pressed = GetEventKind(event) == UInt32(kEventHotKeyPressed)
      Task { @MainActor in
        if action == .talk {
          if pressed { PushToTalk.shared.press() } else { PushToTalk.shared.release() }
        } else if action == .live {
          if pressed { LiveVoice.shared.pushed() }
        } else if pressed { QuickAccess.shared.open(action) }
      }
      return noErr
    }, 2, &specs, nil, &handler)
    guard status == noErr else { issue = "Shortcuts aren’t available."; return }
    for action in Action.allCases {
      if let key = UserDefaults.standard.object(forKey: preference(action)) as? Int {
        register(action, key: key, save: false)
      }
    }
  }
  private func preference(_ action: Action) -> String { "quickAccess.\(action.rawValue)" }
  func register(_ action: Action, key: Int, save: Bool = true) {
    guard key != keys[action] else { return }
    guard handler != nil else { issue = "Shortcuts aren’t available."; return }
    var next: EventHotKeyRef?
    if key != -1 {
      guard Self.choices.contains(where: { $0.key == key }), !keys.values.contains(key),
        RegisterEventHotKey(UInt32(key), UInt32(controlKey | optionKey),
          EventHotKeyID(signature: 0x45645251, id: action.rawValue),
          GetApplicationEventTarget(), 0, &next) == noErr, next != nil else {
        issue = "That shortcut is unavailable. Try another."
        return
      }
    }
    if let old = registrations[action] { UnregisterEventHotKey(old) }
    registrations[action] = next
    keys[action] = key == -1 ? nil : key
    if save { UserDefaults.standard.set(keys[action], forKey: preference(action)) }
    issue = ""
  }

  func open(_ action: Action) {
    if let panel { panel.makeKeyAndOrderFront(nil); return }
    guard Brain.shared.vault != nil else { NSSound.beep(); return }
    let app = NSWorkspace.shared.frontmostApplication
    let panel = CapturePanel(contentRect: NSRect(x: 0, y: 0, width: 490, height: 280),
      styleMask: [.nonactivatingPanel, .borderless], backing: .buffered, defer: false)
    panel.level = .floating
    panel.isFloatingPanel = true
    panel.hidesOnDeactivate = false
    panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
    panel.isOpaque = false
    panel.backgroundColor = .clear
    panel.hasShadow = true
    panel.isReleasedWhenClosed = false
    panel.contentView = NSHostingView(rootView: CaptureView(action: action, app: app)
      .environmentObject(Brain.shared).modifier(WindowTheme()))
    self.panel = panel
    stopMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
      if UsRSession.shared.emergencyStop(key: event.keyCode, flags: event.modifierFlags) {
        QuickAccess.shared.close()
        return nil
      }
      return event
    }
    panel.center()
    panel.makeKeyAndOrderFront(nil)
  }
  func close() {
    panel?.close()
    panel = nil
    if let stopMonitor { NSEvent.removeMonitor(stopMonitor) }
    stopMonitor = nil
  }

  static func newSolo(files: [URL]) {
    guard !files.isEmpty else { return }
    let brain = Brain.shared
    guard brain.vault != nil else { brain.error = "Choose a memory folder first."; return }
    let item = brain.chat.freshSolo()
    brain.area = .chat
    shared.showMain()
    Task {
      for url in files.prefix(ChatFiles.maxPerMessage) {
        do {
          let file = try await Task.detached { try ChatFiles.add(url) }.value
          guard item.room.live else { return }
          item.room.attach([file])
        } catch { item.room.issue = error.localizedDescription }
      }
      if files.count > ChatFiles.maxPerMessage { item.room.issue = "Only the first ten files were added." }
    }
  }
}

private final class CapturePanel: NSPanel {
  override var canBecomeKey: Bool { true }
}
