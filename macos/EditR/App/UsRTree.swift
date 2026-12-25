import AppKit
import ApplicationServices
import Foundation

/// Finds controls by name in an app's Accessibility tree. Menus, buttons, tabs and labelled fields
/// have exact names, so a step like “click the Send button” needs no model when the app labels the
/// control; Holo only finds what the tree doesn't show. The same names check a spot a model chose:
/// if the control there is named something else, the spot is wrong.
enum UsRTree {
  /// What a step's words say about the kind of thing, not its name: “the Send button” is “send”.
  private static let kinds: Set<String> = ["button", "field", "icon", "tab", "checkbox", "link", "menu", "folder", "shortcut", "toggle", "option", "bar"]
  /// Kinds that are never a control's whole name: “the button” names nothing, but “Menu” may be one.
  private static let nameless: Set<String> = ["button", "field", "icon", "checkbox", "link", "shortcut", "toggle", "option"]
  private static let articles: Set<String> = ["the", "a", "an"]
  /// Where a step points: “Wi-Fi in the sidebar” is “Wi-Fi”. A bare “in” is often part of a name
  /// (“Sign In”, “Show in Finder”), so it counts only with a place after it (see `key`).
  private static let places = [" in the ", " in ", " on the ", " under ", " next to ", " at the ", " inside ", " from the ", " of the "]

  /// A name with case, accents, spaces and punctuation ignored, so “Wi-Fi” matches “WiFi”.
  static func normalized(_ text: String) -> String {
    text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil).filter { $0.isLetter || $0.isNumber }
  }

  /// A step without its command: “Click on the Send button” is “the Send button”. Only one goes,
  /// so “Click Open” is still “Open”, and “Check In” and “Select All” are names, not commands.
  static func withoutCommand(_ step: String) -> String {
    step.trimmingCharacters(in: .whitespacesAndNewlines)
      .replacing(/^(?:double[- ]click|right[- ]click|click|tap|press|hit|push|(?:select|choose|check)(?!\s+(?:in|out|all|for)\b))(?:\s+on)?\s+/.ignoresCase(), with: "")
  }

  private static func words(_ text: String) -> [String] {
    text.lowercased().split(whereSeparator: { $0.isWhitespace || $0 == "," || $0 == ":" }).map(String.init)
  }
  /// The last word, when it says what kind of thing is meant. In “New Folder” and “New Tab” it
  /// doesn't: a control called “New” is something else.
  private static func endsWithKind(_ words: [String]) -> Bool {
    guard let last = words.last, kinds.contains(last) else { return false }
    return words.count != 2 || words[0] != "new" || nameless.contains(last)
  }

  /// The words of a name in a step: “click the Search field in the toolbar” is “search”. Empty
  /// when the step names nothing (“the button”).
  static func key(for step: String) -> String {
    var text = " " + words(withoutCommand(step)).joined(separator: " ") + " "
    for place in places {
      guard let range = text.range(of: place) else { continue }
      // “Sign In” and “the Sign In button” end with a name, not a place.
      if place == " in ", words(String(text[range.upperBound...])).allSatisfy(kinds.contains) { continue }
      text = String(text[..<range.lowerBound]) + " "
    }
    var left = words(text)
    while let first = left.first, articles.contains(first) { left.removeFirst() }
    while endsWithKind(left) { left.removeLast() }
    return left.joined(separator: " ")
  }

  /// What a control may be called for a step to mean it, the fullest first: “click the Sign In
  /// button” is “the sign in button”, “sign in button”, then “sign in”. No place is dropped, so
  /// “Show in Finder” is never “show”.
  static func names(for step: String) -> [String] {
    var result: [String] = []
    func add(_ words: [String]) {
      let name = words.joined(separator: " ")
      if !normalized(name).isEmpty, !result.contains(name), !(words.count == 1 && nameless.contains(name)) { result.append(name) }
    }
    var left = words(withoutCommand(step))
    add(left)
    while let first = left.first, articles.contains(first) { left.removeFirst() }
    add(left)
    while endsWithKind(left) {
      left.removeLast()
      add(left)
    }
    return result
  }

  /// Whether a step says where to look with “in the”. A name alone can't honour that: the one
  /// “Send” that has a name may not be the one in the toolbar.
  static func hasPlace(_ step: String) -> Bool { step.lowercased().contains(/\sin\s+(?:the|a|an|this|that|my)\s/) }

  /// The names to look for on the screen, the fullest first. The name without its place comes last,
  /// and only where the place wasn't an “in”.
  static func searches(for step: String) -> [String] {
    let names = Self.names(for: step), key = Self.key(for: step)
    return key.isEmpty || names.contains(key) || step.lowercased().contains(" in ") ? names : names + [key]
  }

  /// The first of `names` that something on the screen has. A shorter name never gets a turn when
  /// a fuller one is there: “New Folder” isn't “New”.
  static func named(_ candidates: [Candidate], _ names: [String], shortest: Int = 2) -> String? {
    let have = Set(candidates.flatMap { $0.names.map(normalized) })
    return names.first { normalized($0).count >= shortest && have.contains(normalized($0)) }
  }

  /// Whether what's at a spot is named like what was asked for. A control with no name of its own
  /// counts as agreeing: nothing says it's wrong.
  static func agrees(name: String?, with key: String) -> Bool {
    guard let name, !normalized(name).isEmpty else { return true }
    let have = normalized(name), want = normalized(key)
    guard !want.isEmpty else { return true }
    return have == want || (want == "send" && have == "sendmessage")
  }

  /// One control in the tree: the names it goes by, its kind, and where it is on the screen.
  struct Candidate: Equatable, Sendable {
    var names: [String]
    var role: String
    var frame: CGRect
  }

  /// The one control named exactly `key`, as a point to click, or nil when none is, or when
  /// more than one is and a guess would be a coin toss.
  /// `shortest` is 1 for names an app gives its own controls, where a pinned site called “X” is
  /// exact; text read off the screen needs 2, since a lone letter could be anything.
  static func pick(_ candidates: [Candidate], key: String, shortest: Int = 2) -> CGPoint? {
    let want = normalized(key)
    guard want.count >= shortest else { return nil }
    let hits = candidates.filter { candidate in candidate.names.contains { normalized($0) == want } }
    // A button and the label inside it are one control: a hit inside another hit's frame joins it.
    var controls: [CGRect] = []
    for hit in hits.sorted(by: { $0.frame.width * $0.frame.height > $1.frame.width * $1.frame.height }) {
      let center = CGPoint(x: hit.frame.midX, y: hit.frame.midY)
      if !controls.contains(where: { $0.contains(center) }) { controls.append(hit.frame) }
    }
    guard controls.count == 1, let frame = controls.first else { return nil }
    return CGPoint(x: frame.midX, y: frame.midY)
  }

  static func ambiguous(_ candidates: [Candidate], key: String, shortest: Int = 2) -> Bool {
    let want = normalized(key)
    guard want.count >= shortest else { return false }
    return candidates.contains { candidate in candidate.names.contains { normalized($0) == want } }
      && pick(candidates, key: key, shortest: shortest) == nil
  }

  /// The kinds of control a step can name.
  static let controlRoles: Set<String> = [
    "AXButton", "AXMenuItem", "AXMenuBarItem", "AXMenuButton", "AXPopUpButton", "AXRadioButton", "AXCheckBox", "AXTextField",
    "AXTextArea", "AXComboBox", "AXLink", "AXCell", "AXStaticText", "AXDisclosureTriangle", "AXImage", "AXTab",
  ]

  /// The controls in an app's windows and menu bar that are on `within`, reading no more than
  /// `limit` of them or for `seconds`.
  static func candidates(in pid: pid_t, within: CGRect, limit: Int = 1500, seconds: Double = 0.8, roles: Set<String> = controlRoles) -> [Candidate] {
    let app = AXUIElementCreateApplication(pid)
    AXUIElementSetMessagingTimeout(app, 0.25)
    func read<T>(_ element: AXUIElement, _ name: String) -> T? {
      var value: CFTypeRef?
      guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success, let value else { return nil }
      return value as? T
    }
    // The Dock keeps its icons in a list under the app, not in windows.
    var queue: [AXUIElement] = (read(app, kAXWindowsAttribute) as [AXUIElement]?) ?? []
    if queue.isEmpty, let children: [AXUIElement] = read(app, kAXChildrenAttribute) { queue = children }
    if let menuBar: AXUIElement = read(app, kAXMenuBarAttribute) { queue.append(menuBar) }
    let deadline = Date.now.addingTimeInterval(seconds)
    var found: [Candidate] = []
    var seen = 0
    var index = 0
    while index < queue.count, seen < limit, Date.now < deadline {
      let element = queue[index]
      index += 1
      seen += 1
      if let children: [AXUIElement] = read(element, kAXChildrenAttribute) { queue.append(contentsOf: children.prefix(max(0, limit - queue.count))) }
      guard let role: String = read(element, kAXRoleAttribute), roles.contains(role) else { continue }
      if let enabled: Bool = read(element, kAXEnabledAttribute), !enabled { continue }
      if let subrole: String = read(element, kAXSubroleAttribute), subrole == "AXSecureTextField" { continue }
      var origin = CGPoint.zero, size = CGSize.zero
      guard let position: CFTypeRef = read(element, kAXPositionAttribute), CFGetTypeID(position) == AXValueGetTypeID(),
        AXValueGetValue(unsafeDowncast(position, to: AXValue.self), .cgPoint, &origin),
        let extent: CFTypeRef = read(element, kAXSizeAttribute), CFGetTypeID(extent) == AXValueGetTypeID(),
        AXValueGetValue(unsafeDowncast(extent, to: AXValue.self), .cgSize, &size),
        size.width > 1, size.height > 1
      else { continue }
      let frame = CGRect(origin: origin, size: size)
      guard within.contains(CGPoint(x: frame.midX, y: frame.midY)) else { continue }
      let names = [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute, kAXPlaceholderValueAttribute]
        .compactMap { (key: String) -> String? in read(element, key) }
        .filter { !$0.isEmpty && $0.count <= 120 }
      if !names.isEmpty { found.append(Candidate(names: names, role: role, frame: frame)) }
    }
    return found
  }

  /// The kinds of control a click can mean; labels and text areas are left out, and so are frames
  /// bigger than a toolbar item or a row, whose centre is no better than the point itself.
  static let clickable: Set<String> = [
    "AXButton", "AXLink", "AXMenuItem", "AXMenuBarItem", "AXMenuButton", "AXPopUpButton", "AXRadioButton", "AXCheckBox",
    "AXTab", "AXCell", "AXImage", "AXDisclosureTriangle", "AXDockItem", "AXComboBox", "AXTextField",
  ]

  /// Where to click for a point a model chose: the centre of the small control it's in, or of the
  /// one control just beside it (within `reach` points, and clearly nearer than any other), else the
  /// point itself. A model that lands a little off a button, as Holo Fast does on the left of the
  /// screen, then still clicks the button, and never a neighbour it was about as close to.
  static func snap(_ point: CGPoint, to candidates: [Candidate], reach: CGFloat = 24) -> CGPoint {
    let controls = candidates.filter { clickable.contains($0.role) && $0.frame.width <= 240 && $0.frame.height <= 120 }
    if let inside = controls.filter({ $0.frame.contains(point) }).min(by: { $0.frame.width * $0.frame.height < $1.frame.width * $1.frame.height }) {
      return CGPoint(x: inside.frame.midX, y: inside.frame.midY)
    }
    func gap(_ frame: CGRect) -> CGFloat {
      hypot(max(frame.minX - point.x, 0, point.x - frame.maxX), max(frame.minY - point.y, 0, point.y - frame.maxY))
    }
    let near = controls.map { ($0.frame, gap($0.frame)) }.filter { $0.1 <= reach }.sorted { $0.1 < $1.1 }
    guard let best = near.first else { return point }
    // Two controls about as close: a guess between them could be the misclick, so keep the point.
    if near.count > 1, near[1].1 < max(best.1 * 2, 6) { return point }
    return CGPoint(x: best.0.midX, y: best.0.midY)
  }

  /// The Dock's icons, named as the Dock names them. “Click Firefox” means the Dock icon when the
  /// app in front has no control called Firefox; Dock icons show no text, so OCR can't find them.
  static func dockItems(within: CGRect) -> [Candidate] {
    guard let dock = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.dock").first else { return [] }
    return candidates(in: dock.processIdentifier, within: within, limit: 400, roles: ["AXDockItem"])
  }

  /// Presses the one Dock icon named `key` through Accessibility, as VoiceOver would, and returns
  /// its name, or nil when no single icon has it. With magnification on, the Dock is still enlarged
  /// around the last spot the pointer rested on, so icon positions read before a click are off by
  /// the time the pointer arrives; a press needs no position.
  static func pressDockItem(_ key: String) -> String? {
    guard let dock = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.dock").first else { return nil }
    let app = AXUIElementCreateApplication(dock.processIdentifier)
    AXUIElementSetMessagingTimeout(app, 0.25)
    func read<T>(_ element: AXUIElement, _ name: String) -> T? {
      var value: CFTypeRef?
      guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success, let value else { return nil }
      return value as? T
    }
    let want = normalized(key)
    guard !want.isEmpty else { return nil }
    var queue: [AXUIElement] = (read(app, kAXChildrenAttribute) as [AXUIElement]?) ?? []
    var hits: [(AXUIElement, String)] = []
    var index = 0
    while index < queue.count, index < 400 {
      let element = queue[index]
      index += 1
      if let children: [AXUIElement] = read(element, kAXChildrenAttribute) { queue.append(contentsOf: children) }
      guard (read(element, kAXRoleAttribute) as String?) == "AXDockItem", let title: String = read(element, kAXTitleAttribute),
        normalized(title) == want else { continue }
      hits.append((element, title))
    }
    guard hits.count == 1, AXUIElementPerformAction(hits[0].0, kAXPressAction as CFString) == .success else { return nil }
    return hits[0].1
  }

  /// An OCR label may be a child of a button. An explicit conflicting title always wins.
  @MainActor static func acceptsLabel(_ key: String, role: String, ownName: String?, control: String?) -> Bool {
    guard !normalized(key).isEmpty, agrees(name: control, with: key) else { return false }
    if let control, !normalized(control).isEmpty { return true }
    if let ownName, !normalized(ownName).isEmpty { return agrees(name: ownName, with: key) }
    return UsRScreen.namedRoles.contains(role)
  }

  static func contradicts(_ key: String, at point: CGPoint, labels: [Candidate]) -> Bool {
    guard !normalized(key).isEmpty else { return false }
    return labels.contains { label in
      label.frame.contains(point) && !label.names.isEmpty && !label.names.contains { agrees(name: $0, with: key) }
    }
  }
}
