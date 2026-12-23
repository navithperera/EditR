import AppKit
import ApplicationServices
import SwiftUI

/// Notes a cloud driver (Claude, Codex or Gemini) puts on the owner's screen: an outline around
/// something, with a short text box beside it. They never take clicks, there's a limit to how many
/// show at once, and each goes when what it points at moves, or the owner switches apps or clears them.
/// The owner's own marks (see ScreenMarks) are drawn and watched here too, in blue, with letters.
@MainActor final class ScreenNotes: ObservableObject {
  static let shared = ScreenNotes()

  nonisolated static let enabledKey = "usrNotes"
  nonisolated static let limitKey = "usrNotesLimit"
  nonisolated static let limits = 1...8
  /// The longest a note may be, in characters.
  nonisolated static let longest = 120
  /// The driver's tools for notes, beside its mode's own.
  nonisolated static let tools = ["annotate", "clear_notes"]
  nonisolated static var enabled: Bool { UserDefaults.standard.object(forKey: enabledKey) as? Bool ?? true }
  nonisolated static var limit: Int {
    let saved = UserDefaults.standard.object(forKey: limitKey) as? Int ?? 5
    return min(max(saved, limits.lowerBound), limits.upperBound)
  }

  struct Note: Identifiable, Equatable {
    /// 1 up to the limit: what the AI and the owner call it. The owner's marks count on their own.
    let number: Int
    var text: String
    /// The AI that wrote it.
    let author: String
    /// What it points at, in global screen points (top-left origin).
    let target: CGRect
    /// The owner made it, not an AI.
    var mine = false
    /// The control it's tied to, when the app names one there.
    fileprivate var anchor: Anchor?
    fileprivate var misses = 0
    var id: Int { mine ? -number : number }
    var label: String { mine ? ScreenMarks.letter(number) : "\(number)" }
    static func == (a: Note, b: Note) -> Bool { a.id == b.id && a.text == b.text && a.target == b.target && a.author == b.author }
  }
  /// An Accessibility element, read off the main thread. The API is safe to call from any thread.
  fileprivate struct Anchor: @unchecked Sendable { let element: AXUIElement }
  /// The front window as it was when the notes were made.
  private struct Window: Equatable, Sendable {
    var title: String?
    var frame: CGRect?
  }

  @Published private(set) var notes: [Note] = []
  /// The owner has EditR in front, so the notes wait underneath until they go back to the app.
  @Published private(set) var covered = false
  /// Called when the last note goes, so EditR's own windows can come back.
  var onEmpty: (() -> Void)?
  private var pid: pid_t?
  private var window = Window()
  private var watching: Task<Void, Never>?
  private var switches: NSObjectProtocol?

  // MARK: Adding and removing

  /// Puts a note beside `target` in the app `pid`. Refuses when the limit is reached, so a note
  /// never vanishes while the owner reads it.
  func add(_ raw: String, at target: CGRect, author: String, pid: pid_t?) throws -> Note {
    let text = try Self.checked(raw)
    if pid != self.pid { clear(restoring: false) }
    let theirs = notes.filter { !$0.mine }
    guard let number = Self.freeNumber(theirs.map(\.number), limit: Self.limit) else {
      throw UsRScreen.Failure(message: "\(theirs.count) notes are on the screen, the most the owner allows. Remove one with clear_notes first.")
    }
    return place(number, text, target, author, pid: pid, mine: false)
  }
  private func place(_ number: Int, _ text: String, _ target: CGRect, _ author: String, pid: pid_t?, mine: Bool) -> Note {
    self.pid = pid
    let note = Note(number: number, text: text, author: author, target: target, mine: mine,
      anchor: pid.flatMap { Self.anchor(at: CGPoint(x: target.midX, y: target.midY), in: $0, about: target) })
    if notes.isEmpty { window = pid.map(Self.window) ?? Window() }
    covered = false
    notes.append(note)
    if pid != nil { watch() }
    return note
  }
  @discardableResult func remove(_ number: Int) -> Bool {
    guard notes.contains(where: { $0.id == number }) else { return false }
    keep { $0.id != number }
    return true
  }
  /// Removes the AI's notes; the owner's marks are the owner's to remove.
  func clearAINotes() { keep(\.mine) }

  /// Puts the owner's mark on something. At the limit, their oldest mark makes way.
  func mark(at target: CGRect, pid: pid_t?) -> Note {
    if pid != self.pid { clear(restoring: false) }
    let mine = notes.filter(\.mine)
    if mine.count >= Self.limit, let oldest = mine.first { notes.removeAll { $0.id == oldest.id } }
    let number = Self.freeNumber(notes.filter(\.mine).map(\.number), limit: Self.limit) ?? 1
    return place(number, "", target, "you", pid: pid, mine: true)
  }
  /// The owner's words on their mark, cut to fit; the AI gets all of them in the message.
  func write(_ raw: String, on number: Int) {
    guard let index = notes.firstIndex(where: { $0.mine && $0.number == number }) else { return }
    let short = raw.count > Self.longest ? raw.prefix(Self.longest - 1) + "…" : raw[...]
    notes[index].text = (try? Self.checked(String(short))) ?? ""
  }
  func unmark(_ number: Int) { keep { !($0.mine && $0.number == number) } }
  /// Where the owner's marks are in a screenshot, in its pixels, for the AI that looks at it.
  func marks(in shot: UsRScreen.Shot) -> String {
    let scaleX = Double(shot.width) / max(shot.bounds.width, 1), scaleY = Double(shot.height) / max(shot.bounds.height, 1)
    let places = notes.filter { $0.mine && shot.bounds.contains(CGPoint(x: $0.target.midX, y: $0.target.midY)) }.map { note in
      let x = Int(((note.target.midX - shot.bounds.minX) * scaleX).rounded()), y = Int(((note.target.midY - shot.bounds.minY) * scaleY).rounded())
      return "\(note.label) at \(x), \(y), \(Int((note.target.width * scaleX).rounded()))×\(Int((note.target.height * scaleY).rounded()))"
    }
    return places.isEmpty ? "" : " The owner marked: " + places.joined(separator: "; ") + " (middle, then size)."
  }

  func clear(restoring: Bool = true) {
    guard !notes.isEmpty else { return }
    notes = []
    ended(restoring: restoring)
  }
  /// The page moved under the notes: those not tied to a control no longer point at anything.
  func scrolled() {
    if notes.contains(where: { $0.anchor == nil }) { keep { $0.anchor != nil } }
  }
  private func keep(_ test: (Note) -> Bool) {
    let left = notes.filter(test)
    guard left.count != notes.count else { return }
    notes = left
    if left.isEmpty { ended(restoring: true) }
  }
  private func ended(restoring: Bool) {
    watching?.cancel()
    watching = nil
    pid = nil
    covered = false
    if let switches { NSWorkspace.shared.notificationCenter.removeObserver(switches) }
    switches = nil
    if restoring { onEmpty?() }
  }

  /// What the AI is told is on the screen now.
  var summary: String {
    let theirs = notes.filter { !$0.mine }.sorted { $0.number < $1.number }
    guard !theirs.isEmpty else { return "No notes are on the screen." }
    return "\(theirs.count) of \(Self.limit) notes on the screen: "
      + theirs.map { "\($0.number)\($0.text.isEmpty ? "" : " “\($0.text)”")" }.joined(separator: ", ") + "."
  }

  // MARK: Rules

  /// A note's words on one line, without control or direction-changing characters, or why not.
  nonisolated static func checked(_ raw: String) throws -> String {
    let hidden: Set<Unicode.GeneralCategory> = [.control, .format, .privateUse, .surrogate, .unassigned]
    let plain = String(String.UnicodeScalarView(raw.unicodeScalars.map {
      hidden.contains($0.properties.generalCategory) && $0.value != 0x200D ? " " : $0
    }))
    let text = plain.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    guard text.count <= longest else {
      throw UsRScreen.Failure(message: "That note is \(text.count) characters. Keep it to \(longest), and say the rest in your reply.")
    }
    return text
  }
  nonisolated static func freeNumber(_ used: [Int], limit: Int) -> Int? {
    used.count >= limit ? nil : (1...limit).first { !used.contains($0) }
  }

  // MARK: Layout

  nonisolated static let boxWidth: CGFloat = 250
  /// How big a note's box is: its words at 13 points, and the AI's name below them.
  nonisolated static func boxSize(_ text: String) -> CGSize {
    guard !text.isEmpty else { return CGSize(width: 220, height: 34) }
    let words = (text as NSString).boundingRect(
      with: CGSize(width: boxWidth - 58, height: 1000), options: [.usesLineFragmentOrigin, .usesFontLeading],
      attributes: [.font: NSFont.systemFont(ofSize: 13, weight: .medium)])
    return CGSize(width: boxWidth, height: ceil(words.height) + 40)
  }
  /// Where each note's box goes: beside what it points at, inside `area`, and off the other
  /// boxes, the outlines and EditR's banner. `area` and `banner` are in the same points as targets.
  nonisolated static func layout(_ items: [(target: CGRect, size: CGSize)], in area: CGRect, banner: CGRect) -> [CGRect] {
    var placed: [CGRect] = []
    let outlines = items.map { $0.target.insetBy(dx: -5, dy: -5) }
    func overlap(_ a: CGRect, _ b: CGRect) -> CGFloat {
      let shared = a.intersection(b)
      return shared.isNull ? 0 : shared.width * shared.height
    }
    for item in items {
      let t = item.target, size = item.size, gap: CGFloat = 22
      var spots: [CGPoint] = []
      for step in 0..<9 {
        // The nearest places first, then further along each side: 0, down, up, further down…
        let shift = CGFloat((step + 1) / 2) * (step % 2 == 0 ? -1 : 1) * (size.height + 10)
        let slide = CGFloat((step + 1) / 2) * (step % 2 == 0 ? -1 : 1) * (size.width / 2)
        spots.append(CGPoint(x: t.maxX + gap, y: t.midY - size.height / 2 + shift))
        spots.append(CGPoint(x: t.minX - gap - size.width, y: t.midY - size.height / 2 + shift))
        spots.append(CGPoint(x: t.midX - size.width / 2 + slide, y: t.maxY + gap))
        spots.append(CGPoint(x: t.midX - size.width / 2 + slide, y: t.minY - gap - size.height))
      }
      let boxes = spots.map { spot in
        CGRect(
          x: min(max(spot.x, area.minX + 8), max(area.maxX - size.width - 8, area.minX + 8)),
          y: min(max(spot.y, area.minY + 8), max(area.maxY - size.height - 8, area.minY + 8)),
          width: size.width, height: size.height)
      }
      func cost(_ box: CGRect) -> CGFloat {
        let others = placed.reduce(0) { $0 + overlap(box.insetBy(dx: -4, dy: -4), $1) }
        return (others + overlap(box, banner)) * 10 + outlines.reduce(0) { $0 + overlap(box, $1) }
      }
      let best = boxes.enumerated().min { a, b in
        let x = cost(a.element), y = cost(b.element)
        return x == y ? a.offset < b.offset : x < y
      }
      placed.append(best?.element ?? CGRect(origin: t.origin, size: size))
    }
    return placed
  }

  // MARK: Watching what they point at

  private func watch() {
    if switches == nil {
      switches = NSWorkspace.shared.notificationCenter.addObserver(
        forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main
      ) { note in
        let front = (note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication)?.processIdentifier
        MainActor.assumeIsolated {
          let shared = ScreenNotes.shared
          if front == shared.pid {
            shared.covered = false
          } else if front == ProcessInfo.processInfo.processIdentifier {
            // The owner brought EditR forward, so nothing waits for the notes to go any more.
            if !UsRSession.shared.isBusy { shared.onEmpty?() }
            shared.covered = true
          } else {
            shared.clear()
          }
        }
      }
    }
    guard watching == nil else { return }
    watching = Task { [weak self] in
      while !Task.isCancelled {
        try? await Task.sleep(for: .milliseconds(500))
        guard !Task.isCancelled, let self, let pid = self.pid else { return }
        let anchors = self.notes.compactMap { note in note.anchor.map { (note.id, $0) } }
        let (now, frames) = await Task.detached {
          (Self.window(pid), Dictionary(anchors.map { ($0.0, Self.frame($0.1.element)) }, uniquingKeysWith: { a, _ in a }))
        }.value
        guard !Task.isCancelled, pid == self.pid else { return }
        self.check(window: now, frames: frames)
      }
    }
  }
  /// Drops notes whose control moved or went. One missed reading can be a busy app, so it takes two.
  private func check(window now: Window, frames: [Int: CGRect?]) {
    let moved = now.frame != nil && now != window
    var left: [Note] = []
    for var note in notes {
      if note.anchor != nil {
        guard let read = frames[note.id] else { left.append(note); continue }  // Added since.
        let still = read.map { Self.near($0, note.target) } ?? false
        note.misses = still ? 0 : note.misses + 1
        if note.misses < 2 { left.append(note) }
      } else if !moved {
        left.append(note)
      }
    }
    let changed = left.count != notes.count
    // Counting a miss isn't worth redrawing for, but it must be kept.
    if changed || left.map(\.misses) != notes.map(\.misses) { notes = left }
    if left.isEmpty, changed { ended(restoring: true) }
  }
  nonisolated static func near(_ a: CGRect, _ b: CGRect) -> Bool {
    abs(a.minX - b.minX) < 3 && abs(a.minY - b.minY) < 3 && abs(a.width - b.width) < 6 && abs(a.height - b.height) < 6
  }

  /// The control at `point`, when it's the thing the note is about rather than a whole page or pane.
  private static func anchor(at point: CGPoint, in pid: pid_t, about target: CGRect) -> Anchor? {
    let app = AXUIElementCreateApplication(pid)
    AXUIElementSetMessagingTimeout(app, 0.25)
    var hit: AXUIElement?
    guard AXUIElementCopyElementAtPosition(app, Float(point.x), Float(point.y), &hit) == .success, var element = hit else { return nil }
    // The text inside a button is hit first; the note is about the button around it.
    for _ in 0..<4 {
      if let frame = frame(element), near(frame, target) { return Anchor(element: element) }
      var parent: CFTypeRef?
      guard AXUIElementCopyAttributeValue(element, kAXParentAttribute as CFString, &parent) == .success,
        let parent, CFGetTypeID(parent) == AXUIElementGetTypeID() else { return nil }
      element = unsafeDowncast(parent, to: AXUIElement.self)
    }
    return nil
  }
  /// The frame of the control at `point`, when it's small enough to outline.
  static func control(at point: CGPoint, in pid: pid_t) -> CGRect? {
    let app = AXUIElementCreateApplication(pid)
    AXUIElementSetMessagingTimeout(app, 0.25)
    var hit: AXUIElement?
    guard AXUIElementCopyElementAtPosition(app, Float(point.x), Float(point.y), &hit) == .success, let hit,
      let frame = frame(hit), frame.contains(point), frame.width <= 420, frame.height <= 160, frame.width > 3, frame.height > 3
    else { return nil }
    return frame
  }
  nonisolated private static func frame(_ element: AXUIElement) -> CGRect? {
    AXUIElementSetMessagingTimeout(element, 0.25)
    var position: CFTypeRef?, extent: CFTypeRef?
    var origin = CGPoint.zero, size = CGSize.zero
    guard AXUIElementCopyAttributeValue(element, kAXPositionAttribute as CFString, &position) == .success,
      AXUIElementCopyAttributeValue(element, kAXSizeAttribute as CFString, &extent) == .success,
      let position, let extent, CFGetTypeID(position) == AXValueGetTypeID(), CFGetTypeID(extent) == AXValueGetTypeID(),
      AXValueGetValue(unsafeDowncast(position, to: AXValue.self), .cgPoint, &origin),
      AXValueGetValue(unsafeDowncast(extent, to: AXValue.self), .cgSize, &size)
    else { return nil }
    return CGRect(origin: origin, size: size)
  }
  nonisolated private static func window(_ pid: pid_t) -> Window {
    let app = AXUIElementCreateApplication(pid)
    AXUIElementSetMessagingTimeout(app, 0.25)
    var focused: CFTypeRef?
    guard AXUIElementCopyAttributeValue(app, kAXFocusedWindowAttribute as CFString, &focused) == .success,
      let focused, CFGetTypeID(focused) == AXUIElementGetTypeID() else { return Window() }
    let element = unsafeDowncast(focused, to: AXUIElement.self)
    var title: CFTypeRef?
    _ = AXUIElementCopyAttributeValue(element, kAXTitleAttribute as CFString, &title)
    return Window(title: title as? String, frame: frame(element))
  }
}

extension UsRMode {
  /// What an AI from Claude, Codex or Gemini may call as the driver: its mode's tools, and notes
  /// on the screen while the owner allows them. Hands, crew workers and models on this Mac get none.
  var cloudTools: [String] { hasDriver && ScreenNotes.enabled ? tools + ScreenNotes.tools : tools }
}
