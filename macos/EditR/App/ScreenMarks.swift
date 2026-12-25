import AppKit
import ApplicationServices
import SwiftUI

/// The owner's own marks: they click something on the screen, or drag a box around it, then type
/// what they want to say or just talk. The mark goes with their next words to the AI that drives,
/// by name, and the AI's next screenshot says where it is.
@MainActor final class ScreenMarks: ObservableObject {
  static let shared = ScreenMarks()

  /// The chat waiting for the owner to click something.
  @Published private(set) var pointing = false
  /// The mark whose words are being typed.
  @Published private(set) var writing: Int?
  private(set) weak var room: WavRRoom?
  /// What was marked and not yet sent, by the mark's number.
  private var unsent: [(number: Int, what: String)] = []
  private var capture: NSPanel?
  private var field: NSPanel?
  /// Whether pointing paused the AI, so it carries on afterwards.
  private var pausedAI = false
  /// Whether EditR's windows were hidden for this mark.
  private var hidEditR = false

  /// Whether a chat has a driver that can use marks: Claude, Codex or Gemini, with Computer Use on.
  static func works(in room: WavRRoom?) -> Bool {
    guard let room, room.live, room.computerUse.hasDriver, case .command = room.driver?.engine else { return false }
    return true
  }
  /// A, B, C… so the owner's marks can't be mixed up with the AI's numbers.
  nonisolated static func letter(_ number: Int) -> String { String(UnicodeScalar(UInt8(64 + min(max(number, 1), 26)))) }

  // MARK: Pointing

  func begin(_ room: WavRRoom) {
    guard Self.works(in: room), !pointing, let screen = NSScreen.screens.first else { return }
    finishWriting()
    self.room = room
    pointing = true
    let usr = UsRSession.shared
    usr.ownerIsPointing(true)
    if usr.isBusy, !usr.paused { usr.pause(); pausedAI = true }
    // What the owner wants to mark is under EditR.
    if !NSApp.isHidden, NSApp.windows.contains(where: { $0.isVisible && !($0 is NSPanel) }) {
      hidEditR = true
      NSApp.hide(nil)
    }
    let panel = MarkPanel(contentRect: screen.frame, styleMask: [.nonactivatingPanel, .borderless], backing: .buffered, defer: false)
    // Under the banner, so Stop and an approval stay within reach.
    Self.float(panel, level: NSWindow.Level(rawValue: NSWindow.Level.statusBar.rawValue - 1))
    let view = MarkCapture(frame: CGRect(origin: .zero, size: screen.frame.size))
    view.done = { [weak self] rect in self?.chose(rect) }
    panel.contentView = view
    panel.setFrame(screen.frame, display: true)
    capture = panel
    panel.makeKeyAndOrderFront(nil)
    panel.makeFirstResponder(view)
  }
  func cancel() {
    guard pointing else { return }
    endCapture()
    restoreEditR()
  }
  private func endCapture() {
    capture?.orderOut(nil)
    capture = nil
    pointing = false
    UsRSession.shared.ownerIsPointing(false)
    if pausedAI { UsRSession.shared.resume() }
    pausedAI = false
  }
  private func restoreEditR() {
    if hidEditR { UsRSession.shared.restoreWindows() }
    hidEditR = false
  }

  /// The owner clicked (an empty box) or dragged a box, in the display's points from its top left.
  private func chose(_ rect: CGRect?) {
    endCapture()
    guard let rect, let room else { return restoreEditR() }
    let point = CGPoint(x: rect.midX, y: rect.midY)
    guard let app = Self.app(at: point), !UsRGuard.isNeverAllowed(app.bundleIdentifier ?? "") else {
      LiveVoice.shared.issue = "EditR doesn't share anything from there with AIs."
      return restoreEditR()
    }
    let pid = app.processIdentifier
    let dragged = rect.width > 8 || rect.height > 8
    let frame = dragged ? rect : ScreenNotes.control(at: point, in: pid) ?? CGRect(x: point.x - 20, y: point.y - 20, width: 40, height: 40)
    let target = UsRScreen.target(at: point, in: pid)
    let name = target?.subrole == "AXSecureTextField" ? "" : target?.title ?? ""
    // Marks follow the app they're in, which has to be the one in front.
    if NSWorkspace.shared.frontmostApplication?.processIdentifier != pid { app.activate() }
    let mark = ScreenNotes.shared.mark(at: frame, pid: pid)
    unsent.removeAll { $0.number == mark.number }
    unsent.append((mark.number, Self.describe(name: name, role: target?.role ?? "", app: app.localizedName ?? "an app", area: dragged)))
    UsRBanner.shared.watch()
    write(mark, live: LiveVoice.shared.on && LiveVoice.shared.room === room)
  }
  /// The app whose window is on top at a point, leaving EditR's own out.
  private static func app(at point: CGPoint) -> NSRunningApplication? {
    let own = ProcessInfo.processInfo.processIdentifier
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
    for window in list {
      guard let pid = window[kCGWindowOwnerPID as String] as? pid_t, pid != own, (window[kCGWindowLayer as String] as? Int ?? 0) == 0,
        window[kCGWindowAlpha as String] as? Double ?? 1 > 0, let box = window[kCGWindowBounds as String] as? NSDictionary,
        let frame = CGRect(dictionaryRepresentation: box), frame.contains(point) else { continue }
      return NSRunningApplication(processIdentifier: pid)
    }
    return nil
  }
  /// What was marked, in words: the button “Sync” in Safari.
  nonisolated static func describe(name: String, role: String, app: String, area: Bool) -> String {
    let kinds = [
      "AXButton": "the button", "AXMenuButton": "the menu", "AXPopUpButton": "the menu", "AXCheckBox": "the checkbox", "AXRadioButton": "the option",
      "AXLink": "the link", "AXTextField": "the field", "AXTextArea": "the text", "AXStaticText": "the text", "AXImage": "the picture", "AXTab": "the tab",
    ]
    let words = (try? ScreenNotes.checked(String(name.prefix(ScreenNotes.longest)))) ?? ""
    if area { return "an area in \(app)" + (words.isEmpty ? "" : ", around “\(words)”") }
    guard !words.isEmpty else { return (kinds[role].map { $0.replacingOccurrences(of: "the ", with: "a ") } ?? "a spot") + " in \(app)" }
    return "\(kinds[role].map { $0 + " " } ?? "")“\(words)” in \(app)"
  }

  // MARK: Words for a mark

  private func write(_ mark: ScreenNotes.Note, live: Bool) {
    guard let screen = NSScreen.screens.first else { return }
    writing = mark.number
    let panel = MarkPanel(contentRect: .zero, styleMask: [.nonactivatingPanel, .borderless], backing: .buffered, defer: false)
    Self.float(panel, level: .statusBar)
    panel.hasShadow = true
    let host = NSHostingView(rootView: MarkField(letter: Self.letter(mark.number), live: live,
      send: { [weak self] in self?.send($0, for: mark.number) }, cancel: { [weak self] in self?.dropped(mark.number) }))
    panel.contentView = host
    let size = host.fittingSize, area = screen.visibleFrame
    // Below what was marked, or above it near the bottom of the screen; AppKit counts from the bottom.
    let top = screen.frame.maxY - mark.target.maxY - 14
    let y = top - size.height > area.minY ? top - size.height : screen.frame.maxY - mark.target.minY + 14
    panel.setFrame(NSRect(
      x: min(max(mark.target.midX - size.width / 2, area.minX + 8), area.maxX - size.width - 8),
      y: min(max(y, area.minY + 8), area.maxY - size.height - 8), width: size.width, height: size.height), display: true)
    field = panel
    panel.makeKeyAndOrderFront(nil)
  }
  private func finishWriting() {
    field?.orderOut(nil)
    field = nil
    writing = nil
  }
  private func send(_ text: String, for number: Int) {
    let words = text.trimmingCharacters(in: .whitespacesAndNewlines)
    let live = LiveVoice.shared.on && LiveVoice.shared.room === room
    // In Live, Return on its own keeps the mark for what the owner says next.
    guard !words.isEmpty else { return live ? finishWriting() : dropped(number) }
    finishWriting()
    ScreenNotes.shared.write(words, on: number)
    if room?.steer(words) != true { LiveVoice.shared.issue = "That didn't send. Try again in the chat." }
    restoreEditR()
  }
  private func dropped(_ number: Int) {
    finishWriting()
    unsent.removeAll { $0.number == number }
    ScreenNotes.shared.unmark(number)
    restoreEditR()
  }
  /// The owner cleared everything, or Computer Use stopped.
  func forget() {
    if pointing { cancel() }
    finishWriting()
    unsent = []
    restoreEditR()
  }

  // MARK: Sending

  /// The owner's words with what they marked since their last message, for the chat they marked it in.
  func attached(to text: String, in room: WavRRoom) -> String {
    guard room === self.room, !unsent.isEmpty, Self.works(in: room) else { return text }
    return text + Self.note(unsent.map { (Self.letter($0.number), $0.what) })
  }
  /// Those words were sent.
  func sent(in room: WavRRoom) {
    guard room === self.room, !unsent.isEmpty else { return }
    unsent = []
    finishWriting()
    // The owner said it instead of typing, so nothing is left to wait for.
    restoreEditR()
  }
  nonisolated static func note(_ marks: [(letter: String, what: String)]) -> String {
    "\n\n[I marked on my screen: " + marks.map { "\($0.letter), \($0.what)" }.joined(separator: "; ") + "]"
  }

  private static func float(_ panel: NSPanel, level: NSWindow.Level) {
    panel.level = level
    panel.isOpaque = false
    panel.backgroundColor = .clear
    panel.hasShadow = false
    panel.canHide = false
    panel.hidesOnDeactivate = false
    panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
  }
}

/// Takes keys without bringing EditR forward.
private final class MarkPanel: NSPanel {
  override var canBecomeKey: Bool { true }
}

/// Covers the main display for one click or one dragged box. Esc or a right click cancels.
private final class MarkCapture: NSView {
  var done: ((CGRect?) -> Void)?
  private var start: CGPoint?
  private var box = CGRect.zero
  override var isFlipped: Bool { true }
  override var acceptsFirstResponder: Bool { true }
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
  override func resetCursorRects() { addCursorRect(bounds, cursor: .crosshair) }

  override func mouseDown(with event: NSEvent) {
    start = convert(event.locationInWindow, from: nil)
    box = .zero
  }
  override func mouseDragged(with event: NSEvent) {
    guard let start else { return }
    let now = convert(event.locationInWindow, from: nil)
    box = CGRect(x: min(start.x, now.x), y: min(start.y, now.y), width: abs(now.x - start.x), height: abs(now.y - start.y))
    needsDisplay = true
  }
  override func mouseUp(with event: NSEvent) {
    guard let start else { return }
    let dragged = box.width > 8 || box.height > 8
    done?(dragged ? box : CGRect(origin: start, size: .zero))
  }
  override func rightMouseDown(with event: NSEvent) { done?(nil) }
  override func keyDown(with event: NSEvent) {
    if event.keyCode == 53 { done?(nil) }
  }

  override func draw(_ dirtyRect: NSRect) {
    // Enough of a tint to show the click will be caught, and to catch it.
    NSColor.black.withAlphaComponent(0.14).setFill()
    bounds.fill()
    if box.width > 1 || box.height > 1 {
      NSColor.systemBlue.withAlphaComponent(0.15).setFill()
      box.fill()
      NSColor.systemBlue.setStroke()
      let line = NSBezierPath(roundedRect: box, xRadius: 6, yRadius: 6)
      line.lineWidth = 3
      line.stroke()
    }
    let hint = NSAttributedString(string: "Click what you mean, or drag a box around it. Esc cancels.", attributes: [
      .font: NSFont.systemFont(ofSize: 14, weight: .semibold), .foregroundColor: NSColor.white,
    ])
    let size = hint.size()
    let pill = CGRect(x: bounds.midX - size.width / 2 - 16, y: bounds.maxY - 130, width: size.width + 32, height: size.height + 16)
    NSColor.systemBlue.setFill()
    NSBezierPath(roundedRect: pill, xRadius: pill.height / 2, yRadius: pill.height / 2).fill()
    hint.draw(at: CGPoint(x: pill.minX + 16, y: pill.minY + 8))
  }
}
