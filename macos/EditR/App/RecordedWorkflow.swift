import AppKit
import ApplicationServices
import Combine

struct RecordedWorkflow: Identifiable, Codable, Equatable {
  var id = UUID()
  var name = ""
  var steps: [String] = []
  var command: String { "/workflow:" + id.uuidString.lowercased() }
  static func suggestion(_ reply: String, from list: [Self]) -> Self? {
    let prefix = "/workflow "
    guard reply.hasPrefix(prefix) else { return nil }
    let name = reply.dropFirst(prefix.count).trimmingCharacters(in: .whitespaces)
    guard !name.isEmpty, !name.contains(where: \.isNewline) else { return nil }
    let found = list.filter { $0.name.caseInsensitiveCompare(name) == .orderedSame }
    return found.count == 1 ? found.first : nil
  }
  static let placeholder = "Type {{text}}"
  /// A recording never reads key events, clipboard contents or field values.
  /// Redact manually entered type steps at the storage boundary as well.
  static func safe(_ step: String) -> String? {
    let line = step.trimmingCharacters(in: .whitespacesAndNewlines)
    guard line.count <= 160, !line.isEmpty, !line.contains(where: \.isNewline) else { return nil }
    if line.lowercased().hasPrefix("type") { return placeholder }
    return ["Open ", "Click ", "Wait "].contains(where: { line.hasPrefix($0) }) ? line : nil
  }
  // Keep approval bound to one action, even if a label or input contains instructions.
  static func action(_ step: String, input: String) -> UsRDriver.Step? {
    guard safe(step) == step else { return nil }
    if step == placeholder {
      guard !input.isEmpty, input.utf8.count <= 507,
        !input.unicodeScalars.contains(where: CharacterSet.controlCharacters.contains) else { return nil }
      return .init(kind: .type, text: input)
    }
    if step.hasPrefix("Open ") { return .init(kind: .open, target: String(step.dropFirst(5))) }
    if step.hasPrefix("Click ") { return .init(kind: .click, target: step) }
    return nil
  }
  /// Computer Use reports failures as text too. Only a step that was carried out moves on.
  static func carriedOut(_ report: String?) -> Bool {
    guard let line = report?.split(separator: "\n").last(where: { !$0.hasPrefix("(") }) else { return false }
    return line == "Completed." || line.hasPrefix("Unverified. Steps issued.")
  }
  mutating func record(_ action: String) {
    guard steps.count < 80, let line = Self.safe(action) else { return }
    steps.append(line)
  }
}

@MainActor final class WorkflowRecorder: ObservableObject {
  static let shared = WorkflowRecorder()
  @Published var draft = RecordedWorkflow()
  @Published private(set) var saved: [RecordedWorkflow] = []
  @Published private(set) var recording = false
  @Published private(set) var working = false
  @Published private(set) var index: Int?
  @Published var issue = ""
  private var waitTask: Task<Void,Never>?
  private var observer: Any?
  private var clicks: Any?
  private var readable = true
  private var file: URL { ChatFiles.folder.deletingLastPathComponent().appendingPathComponent("Workflows.json") }
  init(playbackOnly: Bool = false) {
    guard !playbackOnly, FileManager.default.fileExists(atPath: file.path) else { return }
    do { saved = try JSONDecoder().decode([RecordedWorkflow].self, from: Data(contentsOf: file)) }
    catch { issue = error.localizedDescription; readable = false }
  }
  func save(_ flow: RecordedWorkflow, delete: Bool = false) {
    guard readable, !working, !recording else { return }
    var clean = flow
    clean.steps = flow.steps.compactMap(RecordedWorkflow.safe)
    var list = saved.filter { $0.id != flow.id }
    if !delete {
      guard !clean.name.isEmpty, !clean.steps.isEmpty, clean.steps.count <= 80,
        clean.steps.count == flow.steps.count else {
        issue = "Use one Open, Click, Wait or Type step per line."
        return
      }
      list.append(clean)
    }
    do {
      try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      try JSONEncoder().encode(list).write(to: file, options: [.atomic, .completeFileProtection])
      saved = list
      draft = RecordedWorkflow()
      issue = ""
    } catch { issue = error.localizedDescription }
  }
  func start() {
    guard !working, !recording, !UsRSession.shared.isBusy else { return }
    guard AXIsProcessTrusted() else { issue = "Allow Accessibility before recording."; return }
    issue = ""
    index = nil
    recording = true
    observer = NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification,
      object: nil, queue: .main) { _ in
        MainActor.assumeIsolated {
          guard let app = NSWorkspace.shared.frontmostApplication, let name = app.localizedName,
            let bundle = app.bundleIdentifier, !UsRGuard.isNeverAllowed(bundle) else { return }
          WorkflowRecorder.shared.draft.record("Open " + name)
        }
      }
    clicks = NSEvent.addGlobalMonitorForEvents(matching: .leftMouseUp) { _ in
      MainActor.assumeIsolated { WorkflowRecorder.shared.clicked() }
    }
  }
  private func clicked() {
    guard recording, let app = NSWorkspace.shared.frontmostApplication, let bundle = app.bundleIdentifier,
      !UsRGuard.isNeverAllowed(bundle), let height = NSScreen.screens.first?.frame.height else { return }
    let point = NSEvent.mouseLocation
    var candidate: AXUIElement?
    guard AXUIElementCopyElementAtPosition(AXUIElementCreateSystemWide(), Float(point.x), Float(height - point.y),
      &candidate) == .success, let element = candidate else { return }
    var pid: pid_t = 0
    guard AXUIElementGetPid(element, &pid) == .success, pid == app.processIdentifier else { return }
    func attribute(_ key: String) -> String? {
      var value: CFTypeRef?
      guard AXUIElementCopyAttributeValue(element, key as CFString, &value) == .success else { return nil }
      return value as? String
    }
    switch attribute(kAXRoleAttribute) {
    case "AXTextField", "AXTextArea", "AXComboBox": draft.record(RecordedWorkflow.placeholder)
    case "AXButton", "AXMenuItem", "AXCheckBox", "AXRadioButton":
      if let label = attribute(kAXTitleAttribute), !label.isEmpty { draft.record("Click " + label) }
    default: break
    }
  }
  func stop() {
    if let observer { NSWorkspace.shared.notificationCenter.removeObserver(observer) }
    if let clicks { NSEvent.removeMonitor(clicks) }
    observer = nil
    clicks = nil
    recording = false
    index = nil
    if let waitTask { waitTask.cancel(); self.waitTask = nil; working = false }
    else if working { UsRSession.shared.stop() }
  }
  func review(_ flow: RecordedWorkflow) {
    guard !working, !recording else { return }
    draft = flow
    index = 0
    issue = ""
  }
  func skip() {
    guard !working, !recording, let index else { return }
    issue = ""
    self.index = index + 1 < draft.steps.count ? index + 1 : nil
  }
  func approve(_ input: String) {
    guard !working, !recording, let index, draft.steps.indices.contains(index),
      let step = RecordedWorkflow.safe(draft.steps[index]) else { return }
    if step.hasPrefix("Wait ") {
      guard let seconds = Int(step.dropFirst(5)), (1...300).contains(seconds) else {
        issue = "Use Wait followed by 1 to 300 seconds."
        return
      }
      working = true
      issue = "Waiting…"
      waitTask = Task {
        do { try await Task.sleep(for: .seconds(seconds)) } catch { return }
        self.waitTask = nil
        self.working = false
        self.issue = ""
        self.index = index + 1 < self.draft.steps.count ? index + 1 : nil
      }
      return
    }
    let session = UsRSession.shared
    guard !session.isBusy, session.mode == .off else { issue = "End the other Computer Use session first."; return }
    guard let action = RecordedWorkflow.action(step, input: input) else {
      issue = "Use one line of text without control characters."
      return
    }
    working = true
    UsRBanner.shared.watch()
    session.begin(.onDevice)
    _ = session.enqueue({ try await session.do(step, approvedStep: action) }) { [weak self] result in
      session.begin(.off)
      guard let self else { return }
      self.working = false
      self.issue = result ?? "Stopped."
      guard self.index == index, result != nil else { self.index = nil; return }
      // Stay on a step that failed: approve it again, skip it or stop.
      guard RecordedWorkflow.carriedOut(result) else { return }
      self.index = index + 1 < self.draft.steps.count ? index + 1 : nil
    }
  }
}
