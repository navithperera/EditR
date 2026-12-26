import AppKit
import ApplicationServices
import ImageIO
import ScreenCaptureKit
import UniformTypeIdentifiers

/// What UsR does on the screen: screenshots, the mouse and keyboard, and what Accessibility says
/// is where. Only `UsRSession` calls this, after the guard says yes. Every event EditR posts is
/// tagged, so the owner's own mouse and keys can be told apart and pause UsR.
@MainActor enum UsRScreen {
  /// Marks events EditR posts ("EDTR").
  static let tag: Int64 = 0x4544_5452

  /// A screenshot and how its pixels map to the screen.
  struct Shot: Sendable {
    let jpeg: Data
    let width: Int
    let height: Int
    /// The display's frame in global screen points, top-left origin, as CGEvent uses.
    let bounds: CGRect
    /// A point on the screen for a pixel in the screenshot.
    func point(_ x: Double, _ y: Double) -> CGPoint {
      CGPoint(
        x: bounds.minX + min(max(x, 0), Double(width - 1)) * bounds.width / Double(width),
        y: bounds.minY + min(max(y, 0), Double(height - 1)) * bounds.height / Double(height))
    }
    func validatedPoint(_ pair: [Double]) -> CGPoint? {
      guard UsRDriver.validPoint(pair) else { return nil }
      return point(normalized: pair[0], pair[1])
    }
    /// A point on the screen for 0–999 coordinates, as Holo and reasoning models answer.
    func point(normalized x: Double, _ y: Double) -> CGPoint {
      point(x * Double(width) / 1000, y * Double(height) / 1000)
    }
  }

  struct Failure: LocalizedError {
    let message: String
    var errorDescription: String? { message }
  }

  // MARK: Permissions

  static var canSeeScreen: Bool { CGPreflightScreenCaptureAccess() }
  static var canControl: Bool { AXIsProcessTrusted() }
  /// Asks macOS for Screen Recording and Accessibility, showing its own prompts.
  static func requestPermissions() {
    if !canSeeScreen { _ = CGRequestScreenCaptureAccess() }
    if !canControl { _ = AXIsProcessTrustedWithOptions(["AXTrustedCheckOptionPrompt": true] as CFDictionary) }
  }
  static func openPrivacySettings(_ pane: String) {
    if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?" + pane) {
      NSWorkspace.shared.open(url)
    }
  }

  // MARK: Looking

  /// The main display, scaled so its long side is at most `maxSide`, with EditR's windows and
  /// apps no AI may see left out.
  static func screenshot(maxSide: Int = 1280) async throws -> Shot {
    guard canSeeScreen else {
      throw Failure(message: "EditR needs Screen Recording permission: System Settings › Privacy & Security › Screen & System Audio Recording.")
    }
    let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
    let main = CGMainDisplayID()
    guard let display = content.displays.first(where: { $0.displayID == main }) ?? content.displays.first else {
      throw Failure(message: "No display to look at.")
    }
    let hidden = content.applications.filter { UsRGuard.isNeverAllowed($0.bundleIdentifier) }
    let filter = SCContentFilter(display: display, excludingApplications: hidden, exceptingWindows: [])
    let bounds = CGDisplayBounds(display.displayID)
    let scale = min(1, Double(maxSide) / max(bounds.width, bounds.height))
    let configuration = SCStreamConfiguration()
    configuration.width = max(1, Int((bounds.width * scale).rounded()))
    configuration.height = max(1, Int((bounds.height * scale).rounded()))
    configuration.showsCursor = false
    let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: configuration)
    return Shot(jpeg: try jpeg(image), width: image.width, height: image.height, bounds: bounds)
  }

  /// One app's main window, for working in the background: its pixels map to the window's
  /// place on the screen, and other windows over it don't show.
  static func windowShot(pid: pid_t, maxSide: Int = 1280) async throws -> Shot {
    guard canSeeScreen else {
      throw Failure(message: "EditR needs Screen Recording permission: System Settings › Privacy & Security › Screen & System Audio Recording.")
    }
    let content = try await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: false)
    let windows = content.windows.filter {
      $0.owningApplication?.processID == pid && $0.windowLayer == 0 && $0.frame.width > 120 && $0.frame.height > 80
    }
    guard let window = windows.max(by: { ($0.isOnScreen ? 1 : 0, $0.frame.width * $0.frame.height) < ($1.isOnScreen ? 1 : 0, $1.frame.width * $1.frame.height) })
    else { throw Failure(message: "That app has no window to work in. Open one first.") }
    let bounds = window.frame
    let scale = min(1, Double(maxSide) / max(bounds.width, bounds.height))
    let configuration = SCStreamConfiguration()
    configuration.width = max(1, Int((bounds.width * scale).rounded()))
    configuration.height = max(1, Int((bounds.height * scale).rounded()))
    configuration.showsCursor = false
    let image = try await SCScreenshotManager.captureImage(
      contentFilter: SCContentFilter(desktopIndependentWindow: window), configuration: configuration)
    return Shot(jpeg: try jpeg(image), width: image.width, height: image.height, bounds: bounds)
  }

  /// A screenshot as Mage-VL-Cowork was trained to see it: stretched to 1920×1080. Its 0–999
  /// coordinates are fractions of the whole picture, so they map back to the screen unchanged.
  /// At the Mac's own size and shape, its clicks missed every target in the click test; at
  /// 1920×1080 they hit.
  static let plannerSize = (width: 1920, height: 1080)
  static func forPlanner(_ jpeg: Data) -> Data {
    guard let source = CGImageSourceCreateWithData(jpeg as CFData, nil),
      let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
      image.width != plannerSize.width || image.height != plannerSize.height,
      let context = CGContext(
        data: nil, width: plannerSize.width, height: plannerSize.height, bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
    else { return jpeg }
    context.interpolationQuality = .high
    context.draw(image, in: CGRect(x: 0, y: 0, width: plannerSize.width, height: plannerSize.height))
    guard let resized = context.makeImage(), let data = try? self.jpeg(resized) else { return jpeg }
    return data
  }

  private static func jpeg(_ image: CGImage) throws -> Data {
    let data = NSMutableData()
    guard let destination = CGImageDestinationCreateWithData(data, UTType.jpeg.identifier as CFString, 1, nil) else {
      throw Failure(message: "Couldn't make the screenshot.")
    }
    CGImageDestinationAddImage(destination, image, [kCGImageDestinationLossyCompressionQuality: 0.8] as CFDictionary)
    guard CGImageDestinationFinalize(destination) else { throw Failure(message: "Couldn't make the screenshot.") }
    return data as Data
  }

  /// What's at a point on the screen, or, given an app, in that app's windows even when others cover them.
  static func target(at point: CGPoint, in pid: pid_t? = nil) -> UsRGuard.Target? {
    element(at: point, in: pid).flatMap(describe)
  }
  /// The name the control at a point has itself (its title, description, value or placeholder),
  /// not one borrowed from what contains it; nil when it has none.
  static func ownName(at point: CGPoint, in pid: pid_t? = nil) -> String? {
    guard let element = element(at: point, in: pid) else { return nil }
    return [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute, kAXPlaceholderValueAttribute]
      .lazy.compactMap { (key: String) -> String? in attribute(element, key) }.first { !$0.isEmpty }.map { String($0.prefix(120)) }
  }

  /// Kinds of control whose title says what they are, so a different title means a wrong spot.
  /// Text, cells, rows and fields aren't among them: their value is content, not a name.
  static let namedRoles: Set<String> = [
    "AXButton", "AXMenuItem", "AXMenuBarItem", "AXMenuButton", "AXPopUpButton", "AXRadioButton", "AXCheckBox", "AXTab",
    "AXLink", "AXDisclosureTriangle",
  ]
  /// The title or description of the control at a point, when it's a kind whose name says what it
  /// is; nil for anything else, which a click check then can't fault. A checkbox's value (0 or 1)
  /// and a list row's text are never taken for its name.
  static func controlName(at point: CGPoint, in pid: pid_t? = nil) -> String? {
    guard let element = element(at: point, in: pid), let role: String = attribute(element, kAXRoleAttribute), namedRoles.contains(role)
    else { return nil }
    return [kAXTitleAttribute, kAXDescriptionAttribute]
      .lazy.compactMap { (key: String) -> String? in attribute(element, key) }.first { !$0.isEmpty }.map { String($0.prefix(120)) }
  }

  /// A square of a screenshot around a point on the screen, as its own `Shot`, so a model's
  /// 0–1000 answer inside it maps back to the screen. Taken from a full-size screenshot, it shows
  /// small things in more pixels than the whole screen at 1280 does.
  static func crop(_ shot: Shot, around point: CGPoint, side: CGFloat = 400) -> Shot? {
    guard let source = CGImageSourceCreateWithData(shot.jpeg as CFData, nil),
      let image = CGImageSourceCreateImageAtIndex(source, 0, nil), shot.bounds.width > 0, shot.bounds.height > 0
    else { return nil }
    let size = min(side, shot.bounds.width, shot.bounds.height)
    let region = CGRect(
      x: min(max(point.x - size / 2, shot.bounds.minX), shot.bounds.maxX - size),
      y: min(max(point.y - size / 2, shot.bounds.minY), shot.bounds.maxY - size), width: size, height: size)
    let scaleX = Double(shot.width) / shot.bounds.width, scaleY = Double(shot.height) / shot.bounds.height
    let pixels = CGRect(
      x: (region.minX - shot.bounds.minX) * scaleX, y: (region.minY - shot.bounds.minY) * scaleY,
      width: region.width * scaleX, height: region.height * scaleY).integral
    guard let cropped = image.cropping(to: pixels), let data = try? jpeg(cropped) else { return nil }
    return Shot(jpeg: data, width: cropped.width, height: cropped.height, bounds: region)
  }

  /// Whether two screenshots show the same thing, ignoring a moved pointer or a blinking caret:
  /// both shrunk to a few dozen pixels across, and at most a handful of them different.
  nonisolated static func same(_ a: Data, _ b: Data) -> Bool {
    func grays(_ data: Data) -> [UInt8]? {
      guard let source = CGImageSourceCreateWithData(data as CFData, nil),
        let image = CGImageSourceCreateThumbnailAtIndex(
          source, 0, [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: 64] as CFDictionary),
        let context = CGContext(
          data: nil, width: 64, height: 40, bitsPerComponent: 8, bytesPerRow: 64, space: CGColorSpaceCreateDeviceGray(),
          bitmapInfo: CGImageAlphaInfo.none.rawValue)
      else { return nil }
      context.interpolationQuality = .low
      context.draw(image, in: CGRect(x: 0, y: 0, width: 64, height: 40))
      guard let bytes = context.data else { return nil }
      return Array(UnsafeBufferPointer(start: bytes.assumingMemoryBound(to: UInt8.self), count: 64 * 40))
    }
    guard let one = grays(a), let two = grays(b) else { return false }
    return zip(one, two).filter { abs(Int($0) - Int($1)) > 16 }.count <= 6
  }

  /// The kinds of control whose Accessibility press does what a click does. Fields, cells and text
  /// aren't here: a click there places the caret or selects, which a press doesn't.
  static let pressable: Set<String> = [
    "AXButton", "AXLink", "AXMenuItem", "AXMenuBarItem", "AXMenuButton", "AXPopUpButton", "AXCheckBox",
    "AXRadioButton", "AXDisclosureTriangle", "AXTab",
  ]

  /// Presses the control named `key` that is on top at `point`, through Accessibility, as
  /// VoiceOver would: nothing can move it between finding and pressing, and the pointer stays put.
  /// The hit test finds what's actually visible there, so a covered control is never pressed.
  /// Returns false, and does nothing, unless that control is pressable, named `key` and accepts it.
  static func pressControl(at point: CGPoint, named key: String, in pid: pid_t? = nil) -> Bool {
    let want = UsRTree.normalized(key)
    guard !want.isEmpty, var element = element(at: point, in: pid) else { return false }
    // The spot may be the label or icon inside the button: look a few levels up for the control.
    for _ in 0..<4 {
      if let role: String = attribute(element, kAXRoleAttribute), pressable.contains(role) {
        let names = [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute].compactMap { (name: String) -> String? in attribute(element, name) }
        var actions: CFArray?
        guard names.contains(where: { UsRTree.normalized($0) == want }),
          AXUIElementCopyActionNames(element, &actions) == .success,
          (actions as? [String] ?? []).contains(kAXPressAction as String)
        else { return false }
        return AXUIElementPerformAction(element, kAXPressAction as CFString) == .success
      }
      guard let parent: AXUIElement = attribute(element, kAXParentAttribute) else { return false }
      element = parent
    }
    return false
  }

  static func element(at point: CGPoint, in pid: pid_t? = nil) -> AXUIElement? {
    let root = pid.map { AXUIElementCreateApplication($0) } ?? AXUIElementCreateSystemWide()
    var element: AXUIElement?
    guard AXUIElementCopyElementAtPosition(root, Float(point.x), Float(point.y), &element) == .success else { return nil }
    return element
  }
  /// What has the keyboard focus in one app.
  static func focusedTarget(in pid: pid_t) -> UsRGuard.Target? {
    if let element: AXUIElement = attribute(AXUIElementCreateApplication(pid), kAXFocusedUIElementAttribute), let target = describe(element) {
      return target
    }
    guard let app = NSRunningApplication(processIdentifier: pid) else { return nil }
    return UsRGuard.Target(bundleID: app.bundleIdentifier ?? "", appName: app.localizedName ?? "")
  }
  /// The title of the window an app has in front.
  static func windowTitle(in pid: pid_t) -> String {
    guard let window: AXUIElement = attribute(AXUIElementCreateApplication(pid), kAXFocusedWindowAttribute) else { return "" }
    return attribute(window, kAXTitleAttribute) ?? ""
  }
  /// The app a target belongs to.
  static func pid(of bundleID: String) -> pid_t? {
    NSRunningApplication.runningApplications(withBundleIdentifier: bundleID).first?.processIdentifier
  }
  /// What has the keyboard focus, or the app in front when nothing does.
  static func focusedTarget() -> UsRGuard.Target? {
    if let element: AXUIElement = attribute(AXUIElementCreateSystemWide(), kAXFocusedUIElementAttribute), let target = describe(element) {
      return target
    }
    guard let app = NSWorkspace.shared.frontmostApplication else { return nil }
    return UsRGuard.Target(bundleID: app.bundleIdentifier ?? "", appName: app.localizedName ?? "")
  }

  static func inserted(_ text: String, before: UsRGuard.Target?, after: UsRGuard.Target?) -> Bool {
    guard let before, let after, !text.isEmpty, ["AXTextField", "AXTextArea", "AXComboBox"].contains(before.role),
      before.bundleID == after.bundleID, before.window == after.window, before.role == after.role else { return false }
    return !before.title.contains(text) && after.title.contains(text)
  }

  private static func describe(_ element: AXUIElement) -> UsRGuard.Target? {
    var pid: pid_t = 0
    guard AXUIElementGetPid(element, &pid) == .success, let app = NSRunningApplication(processIdentifier: pid) else { return nil }
    var target = UsRGuard.Target(bundleID: app.bundleIdentifier ?? "", appName: app.localizedName ?? "")
    target.role = attribute(element, kAXRoleAttribute) ?? ""
    target.subrole = attribute(element, kAXSubroleAttribute) ?? ""
    // A button's label is often on the element or the one just above it.
    var current: AXUIElement? = element
    for _ in 0..<3 where target.title.isEmpty {
      guard let node = current else { break }
      target.title = [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute]
        .lazy.compactMap { (key: String) -> String? in attribute(node, key) }.first { !$0.isEmpty } ?? ""
      current = attribute(node, kAXParentAttribute)
    }
    if let window: AXUIElement = attribute(element, kAXWindowAttribute) {
      target.window = attribute(window, kAXTitleAttribute) ?? ""
    }
    target.title = String(target.title.prefix(120))
    return target
  }

  private static func attribute<T>(_ element: AXUIElement, _ name: String) -> T? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success, let value else { return nil }
    return value as? T
  }

  /// The apps with windows, the one in front first.
  static func apps() -> [String] {
    let front = NSWorkspace.shared.frontmostApplication
    return NSWorkspace.shared.runningApplications
      .filter { $0.activationPolicy == .regular && !UsRGuard.isNeverAllowed($0.bundleIdentifier ?? "") }
      .sorted { a, _ in a == front }
      .compactMap { app in app.localizedName.map { app == front ? $0 + " (in front)" : $0 } }
  }

  /// An installed app by name, such as "Notes".
  static func appURL(named name: String) -> URL? {
    let wanted = name.lowercased().replacingOccurrences(of: ".app", with: "")
    let home = FileManager.default.homeDirectoryForCurrentUser
    let folders = ["/Applications", "/System/Applications", "/System/Applications/Utilities", "/Applications/Utilities"]
      .map { URL(fileURLWithPath: $0) } + [home.appendingPathComponent("Applications")]
    for folder in folders {
      let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
      if let match = names.first(where: { $0.lowercased() == wanted + ".app" }) { return folder.appendingPathComponent(match) }
    }
    return nil
  }

  // MARK: Acting

  /// Posts an event, to the whole system or, in the background, to one app only.
  private static func post(_ event: CGEvent?, to pid: pid_t? = nil) {
    guard let event else { return }
    event.setIntegerValueField(.eventSourceUserData, value: tag)
    if let pid { event.postToPid(pid) } else { event.post(tap: .cghidEventTap) }
  }

  /// Brings an app forward before clicking in it, so the click lands instead of only activating it.
  static func bringForward(_ bundleID: String) async {
    guard NSWorkspace.shared.frontmostApplication?.bundleIdentifier != bundleID,
      let app = NSRunningApplication.runningApplications(withBundleIdentifier: bundleID).first
    else { return }
    app.activate()
    try? await Task.sleep(for: .milliseconds(250))
  }

  // MARK: Acting in the background, without the owner's pointer or keyboard

  /// Presses the control at a point in one app: its Accessibility action if it has one,
  /// otherwise a click sent to that app alone.
  static func backgroundClick(at point: CGPoint, pid: pid_t, button: String = "left", count: Int = 1) async {
    if button == "left", count == 1, let element = element(at: point, in: pid),
      AXUIElementPerformAction(element, kAXPressAction as CFString) == .success
    {
      return
    }
    let (down, up, which): (CGEventType, CGEventType, CGMouseButton) =
      button == "right" ? (.rightMouseDown, .rightMouseUp, .right) : (.leftMouseDown, .leftMouseUp, .left)
    for n in 1...max(1, min(count, 3)) {
      guard !Task.isCancelled else { return }
      for type in [down, up] {
        let event = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: point, mouseButton: which)
        event?.setIntegerValueField(.mouseEventClickState, value: Int64(n))
        post(event, to: pid)
        try? await Task.sleep(for: .milliseconds(25))
      }
    }
  }
  /// Types into one app's focused field: inserted through Accessibility, or as keys sent to that app.
  static func backgroundType(_ text: String, pid: pid_t) async {
    if let field: AXUIElement = attribute(AXUIElementCreateApplication(pid), kAXFocusedUIElementAttribute),
      AXUIElementSetAttributeValue(field, kAXSelectedTextAttribute as CFString, text as CFString) == .success
    {
      return
    }
    for line in text.components(separatedBy: "\n").enumerated() {
      guard !Task.isCancelled else { return }
      if line.offset > 0 { _ = press(["return"], pid: pid) }
      let units = Array(line.element.utf16)
      for start in stride(from: 0, to: units.count, by: 16) {
        guard !Task.isCancelled else { return }
        let chunk = Array(units[start..<min(start + 16, units.count)])
        for down in [true, false] {
          let event = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: down)
          event?.keyboardSetUnicodeString(stringLength: chunk.count, unicodeString: chunk)
          post(event, to: pid)
        }
        try? await Task.sleep(for: .milliseconds(8))
      }
    }
  }

  /// Puts the pointer exactly on `point`. A posted move alone also carries how far the pointer
  /// travelled, and macOS could apply that on top of the position, so the pointer overshot in the
  /// direction it moved: left past a target to its left, right past one to its right, exact only on
  /// the first move. The pointer is placed directly instead, and the move apps see for hover
  /// carries no travel.
  static func move(to point: CGPoint) {
    CGWarpMouseCursorPosition(point)
    // A warp briefly detaches the mouse from the pointer; join them again at once.
    CGAssociateMouseAndMouseCursorPosition(1)
    post(stationary(mouse(.mouseMoved, at: point, button: .left)))
  }

  /// Mouse events come from the hardware pointer's own state, so any travel they carry is
  /// measured from where the pointer really is, not from the last event EditR posted.
  private static let pointerSource: CGEventSource? = {
    let source = CGEventSource(stateID: .hidSystemState)
    source?.localEventsSuppressionInterval = 0
    return source
  }()
  private static func mouse(_ type: CGEventType, at point: CGPoint, button: CGMouseButton) -> CGEvent? {
    CGEvent(mouseEventSource: pointerSource, mouseType: type, mouseCursorPosition: point, mouseButton: button)
  }

  /// An event that says the pointer didn't travel, so nothing is added to its position.
  private static func stationary(_ event: CGEvent?) -> CGEvent? {
    event?.setIntegerValueField(.mouseEventDeltaX, value: 0)
    event?.setIntegerValueField(.mouseEventDeltaY, value: 0)
    return event
  }

  /// Where the pointer is now, in global points with the origin at the top left.
  static var pointer: CGPoint? { CGEvent(source: nil)?.location }

  /// Whether the pointer sits within a point of `target`.
  static func pointerIsAt(_ target: CGPoint, now: CGPoint?) -> Bool {
    guard let now else { return false }
    return abs(now.x - target.x) <= 1 && abs(now.y - target.y) <= 1
  }

  /// Clicks at `point` and returns where the pointer was when the button went down, for the
  /// diagnostics.
  @discardableResult static func click(at point: CGPoint, button: String = "left", count: Int = 1) async -> CGPoint? {
    let (down, up, which): (CGEventType, CGEventType, CGMouseButton) =
      switch button {
      case "right": (.rightMouseDown, .rightMouseUp, .right)
      case "middle": (.otherMouseDown, .otherMouseUp, .center)
      default: (.leftMouseDown, .leftMouseUp, .left)
      }
    move(to: point)
    try? await Task.sleep(for: .milliseconds(60))
    // The click goes where the pointer is: put it back if anything moved it meanwhile.
    if !pointerIsAt(point, now: pointer) {
      move(to: point)
      try? await Task.sleep(for: .milliseconds(30))
    }
    let pressedAt = pointer
    for n in 1...max(1, min(count, 3)) {
      guard !Task.isCancelled else { return pressedAt }
      for type in [down, up] {
        let event = stationary(mouse(type, at: point, button: which))
        event?.setIntegerValueField(.mouseEventClickState, value: Int64(n))
        post(event)
        // Some apps miss a press and release that arrive together.
        try? await Task.sleep(for: .milliseconds(30))
      }
    }
    return pressedAt
  }

  static func drag(from start: CGPoint, to end: CGPoint) async {
    move(to: start)
    try? await Task.sleep(for: .milliseconds(30))
    post(stationary(mouse(.leftMouseDown, at: start, button: .left)))
    for step in 1...12 {
      let t = Double(step) / 12
      let point = CGPoint(x: start.x + (end.x - start.x) * t, y: start.y + (end.y - start.y) * t)
      post(mouse(.leftMouseDragged, at: point, button: .left))
      try? await Task.sleep(for: .milliseconds(15))
    }
    post(mouse(.leftMouseUp, at: end, button: .left))
  }

  /// Scrolls by lines: positive `down` scrolls down, positive `right` scrolls right.
  static func scroll(at point: CGPoint, down: Int, right: Int, pid: pid_t? = nil) {
    if pid == nil { move(to: point) }
    let event = CGEvent(scrollWheelEvent2Source: nil, units: .line, wheelCount: 2, wheel1: Int32(-down), wheel2: Int32(-right), wheel3: 0)
    event?.location = point
    post(event, to: pid)
  }

  /// Types text as it is, whatever the keyboard layout. A new line presses Return.
  static func type(_ text: String) async {
    for (index, line) in text.components(separatedBy: "\n").enumerated() {
      guard !Task.isCancelled else { return }
      if index > 0 { _ = press(["return"]) }
      let units = Array(line.utf16)
      for start in stride(from: 0, to: units.count, by: 16) {
        guard !Task.isCancelled else { return }
        let chunk = Array(units[start..<min(start + 16, units.count)])
        for down in [true, false] {
          let event = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: down)
          event?.keyboardSetUnicodeString(stringLength: chunk.count, unicodeString: chunk)
          post(event)
        }
        try? await Task.sleep(for: .milliseconds(8))
      }
    }
  }

  /// Presses keys together, such as ["cmd", "s"]. Returns the keys it didn't know.
  @discardableResult static func press(_ keys: [String], pid: pid_t? = nil) -> [String] {
    var flags: CGEventFlags = []
    var codes: [CGKeyCode] = []
    var unknown: [String] = []
    for key in keys.map({ $0.lowercased() }) {
      if let flag = modifiers[key] {
        flags.insert(flag)
      } else if let code = keyCodes[key] {
        codes.append(code)
      } else {
        unknown.append(key)
      }
    }
    guard unknown.isEmpty, let code = codes.last else { return unknown.isEmpty ? keys : unknown }
    for down in [true, false] {
      let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)
      event?.flags = flags
      post(event, to: pid)
    }
    return []
  }

  static let modifiers: [String: CGEventFlags] = [
    "cmd": .maskCommand, "command": .maskCommand, "meta": .maskCommand, "super": .maskCommand, "win": .maskCommand,
    "ctrl": .maskControl, "control": .maskControl, "alt": .maskAlternate, "option": .maskAlternate, "opt": .maskAlternate,
    "shift": .maskShift, "fn": .maskSecondaryFn,
  ]
  /// US keyboard key codes; letters keep their place on other layouts closely enough for shortcuts.
  static let keyCodes: [String: CGKeyCode] = {
    var codes: [String: CGKeyCode] = [
      "return": 36, "enter": 36, "tab": 48, "space": 49, "backspace": 51, "delete": 51, "escape": 53, "esc": 53,
      "forwarddelete": 117, "home": 115, "end": 119, "pageup": 116, "page_up": 116, "pagedown": 121, "page_down": 121,
      "left": 123, "right": 124, "down": 125, "up": 126, "arrowleft": 123, "arrowright": 124, "arrowdown": 125, "arrowup": 126,
      "f1": 122, "f2": 120, "f3": 99, "f4": 118, "f5": 96, "f6": 97, "f7": 98, "f8": 100, "f9": 101, "f10": 109, "f11": 103, "f12": 111,
    ]
    let keys: [(String, CGKeyCode)] = [
      ("a", 0), ("s", 1), ("d", 2), ("f", 3), ("h", 4), ("g", 5), ("z", 6), ("x", 7), ("c", 8), ("v", 9), ("b", 11), ("q", 12),
      ("w", 13), ("e", 14), ("r", 15), ("y", 16), ("t", 17), ("1", 18), ("2", 19), ("3", 20), ("4", 21), ("6", 22), ("5", 23),
      ("=", 24), ("9", 25), ("7", 26), ("-", 27), ("8", 28), ("0", 29), ("]", 30), ("o", 31), ("u", 32), ("[", 33), ("i", 34),
      ("p", 35), ("l", 37), ("j", 38), ("'", 39), ("k", 40), (";", 41), ("\\", 42), (",", 43), ("/", 44), ("n", 45), ("m", 46),
      (".", 47), ("`", 50),
    ]
    for (key, code) in keys { codes[key] = code }
    return codes
  }()
}
