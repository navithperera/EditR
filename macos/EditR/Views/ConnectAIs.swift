import AppKit
import SwiftUI

/// The AI apps EditR can connect to its memories by itself, and what each one's settings say.
///
/// The engine changes each app's settings file (`editr-engine connect add|remove --app`),
/// keeps a copy of the file as it was before EditR first changed it, and reads them back for
/// the status shown here. Claude Code is changed through its own `claude mcp` command.
@MainActor final class AIConnections: ObservableObject {
  static let shared = AIConnections()
  /// Set once the owner has finished or skipped the setup sheet.
  static let seenKey = "connectAIsSeen"

  enum App: String, CaseIterable, Identifiable, Sendable {
    case claude, claudeDesktop = "claude-desktop", codex, antigravity
    var id: String { rawValue }
    var name: String {
      switch self {
      case .claude: "Claude Code"
      case .claudeDesktop: "Claude Desktop"
      case .codex: "Codex and ChatGPT"
      case .antigravity: "Antigravity"
      }
    }
    var symbol: String {
      switch self {
      case .claude: "terminal"
      case .claudeDesktop: "macwindow"
      case .codex: "chevron.left.forwardslash.chevron.right"
      case .antigravity: "sparkles"
      }
    }
    /// What to do after connecting for the app to see EditR.
    var restart: String {
      switch self {
      case .claude: "Start a new Claude Code session to use it."
      case .claudeDesktop: "Quit and reopen Claude Desktop to use it."
      case .codex: "Start a new Codex session, or reopen ChatGPT, to use it."
      case .antigravity: "Start a new Antigravity conversation to use it."
      }
    }
    /// The command-line tool EditR looks for, when the app has one.
    var command: AICommand.Kind? {
      switch self {
      case .claude: .claude
      case .codex: .codex
      case .antigravity: .gemini
      case .claudeDesktop: nil
      }
    }
    /// Its key in Settings › Connected AIs › Permission requests, when it has hooks.
    var hookKey: String? {
      switch self {
      case .claude: "claude"
      case .codex: "codex"
      case .antigravity: "antigravity"
      case .claudeDesktop: nil
      }
    }
  }

  /// What the engine read from one app's settings.
  struct State: Decodable, Sendable, Equatable {
    let file: String
    let connected: Bool
    let current: Bool
    let command: String?
    let error: String?
  }

  @Published private(set) var found: Set<App> = []
  @Published private(set) var states: [String: State] = [:]
  @Published private(set) var hooks: [String: Bool] = [:]
  @Published private(set) var working: Set<App> = []
  /// The last result for each app: what happened, or what went wrong.
  @Published private(set) var notes: [App: (text: String, failed: Bool)] = [:]
  @Published private(set) var loaded = false
  private var claudeCLI: URL?

  func state(_ app: App) -> State? { states[app.rawValue] }
  func note(_ app: App, _ text: String, failed: Bool) { notes[app] = (text, failed) }
  /// Connected to an older copy of EditR, as after EditR moves.
  func stale(_ app: App) -> Bool { state(app).map { $0.connected && !$0.current } ?? false }
  func connected(_ app: App) -> Bool { state(app)?.current ?? false }

  /// Look for the apps on this Mac and read their settings.
  func refresh(_ engine: EditrEngineClient) async {
    let tools = await Task.detached { AICommand.installed() }.value
    claudeCLI = tools.first { $0.kind == .claude }?.url
    let home = FileManager.default.homeDirectoryForCurrentUser
    let has = { (path: String) in FileManager.default.fileExists(atPath: home.appendingPathComponent(path).path) }
    let bundle = { (id: String) in NSWorkspace.shared.urlForApplication(withBundleIdentifier: id) != nil }
    var found: Set<App> = []
    if claudeCLI != nil { found.insert(.claude) }
    if bundle("com.anthropic.claudefordesktop") { found.insert(.claudeDesktop) }
    if tools.contains(where: { $0.kind == .codex }) || bundle("com.openai.codex") || has(".codex") { found.insert(.codex) }
    if tools.contains(where: { $0.kind == .gemini }) || bundle("com.google.antigravity") || has(".gemini/config") {
      found.insert(.antigravity)
    }
    do {
      states = try await engine.run(["connect", "status"], as: [String: State].self)
      hooks = (try? await engine.run(["hooks", "status"], as: [String: Bool].self)) ?? [:]
    } catch {
      for app in App.allCases { notes[app] = (error.localizedDescription, true) }
    }
    // An app EditR is already connected to counts as found, so it can be disconnected.
    self.found = found.union(App.allCases.filter { states[$0.rawValue]?.connected == true })
    loaded = true
  }

  /// Whether to offer the setup sheet: once, when an app could be connected, and again
  /// whenever an app still runs an older copy of EditR.
  func shouldOffer(_ engine: EditrEngineClient) async -> Bool {
    await refresh(engine)
    if found.contains(where: stale) { return true }
    guard !UserDefaults.standard.bool(forKey: Self.seenKey) else { return false }
    return found.contains { !connected($0) }
  }

  func connect(_ app: App, _ engine: EditrEngineClient) async {
    await change(app, engine, ["connect", "add", "--app", app.rawValue]) {
      "Connected. \(app.restart)"
    }
  }
  func disconnect(_ app: App, _ engine: EditrEngineClient) async {
    await change(app, engine, ["connect", "remove", "--app", app.rawValue]) {
      "Disconnected. \(app.name) no longer reads your memories."
    }
  }
  private func change(_ app: App, _ engine: EditrEngineClient, _ args: [String], done: () -> String) async {
    working.insert(app)
    defer { working.remove(app) }
    var args = args
    if app == .claude, let claudeCLI { args += ["--cli", claudeCLI.path] }
    do {
      states = try await engine.run(args, as: [String: State].self)
      notes[app] = (done(), false)
    } catch {
      notes[app] = (error.localizedDescription, true)
    }
  }

  /// Send the app's permission requests to EditR, or stop.
  func setHook(_ app: App, _ on: Bool, _ engine: EditrEngineClient) async {
    guard let key = app.hookKey else { return }
    do {
      hooks = try await engine.run(["hooks", on ? "install" : "remove", "--app", key], as: [String: Bool].self)
    } catch {
      notes[app] = (error.localizedDescription, true)
    }
  }
}

/// One app: its status in words and a symbol, Connect or Disconnect, and the result.
struct AIConnectionRow: View {
  @EnvironmentObject var brain: Brain
  @ObservedObject var connections: AIConnections
  let app: AIConnections.App
  /// Offer to send the app's permission requests to EditR once it is connected.
  var offersHook = false

  var body: some View {
    let state = connections.state(app)
    let present = connections.found.contains(app)
    let working = connections.working.contains(app)
    VStack(alignment: .leading, spacing: 6) {
      HStack(spacing: 10) {
        Image(systemName: app.symbol).frame(width: 20).foregroundStyle(.secondary).accessibilityHidden(true)
        VStack(alignment: .leading, spacing: 2) {
          Text(app.name).editrFont(.body, weight: .medium)
          Label(status(state, present: present), systemImage: symbol(state, present: present))
            .editrFont(.caption)
            .foregroundStyle(connections.stale(app) || state?.error != nil ? Color.orange : Color.secondary)
        }
        Spacer()
        if working {
          ProgressView().controlSize(.small).accessibilityLabel("Changing \(app.name)'s settings")
        } else if connections.connected(app) {
          Button("Disconnect") { Task { await connections.disconnect(app, brain.engine) } }
            .editrButton(.plain)
            .help("Remove EditR from \(app.name)'s settings, leaving everything else as it was")
        } else if present {
          Button(connections.stale(app) ? "Reconnect" : "Connect") {
            Task { await connections.connect(app, brain.engine) }
          }
          .editrButton(.primary)
          .disabled(state?.error != nil)
          .help("Add EditR to \(app.name)'s settings. A copy of the file as it was is kept beside it.")
        }
      }
      if !present, connections.loaded, let kind = app.command {
        // Say where EditR looked, so an app installed somewhere unusual can be pointed to.
        HStack(alignment: .firstTextBaseline) {
          Text("Looked in \(AICommand.looked(kind)).")
            .editrFont(.caption).foregroundStyle(.secondary)
            .fixedSize(horizontal: false, vertical: true)
            .textSelection(.enabled)
          Spacer()
          Button("Locate\u{2026}") { locate(kind) }
            .editrButton(.plain)
            .help("Choose where \(kind.command) is on this Mac")
        }
      }
      if let note = connections.notes[app] {
        Text(note.text).editrFont(.caption)
          .foregroundStyle(note.failed ? Color.red : Color.secondary)
          .fixedSize(horizontal: false, vertical: true)
          .textSelection(.enabled)
      }
      if offersHook, connections.connected(app), let key = app.hookKey {
        Toggle(
          "Ask for permissions in EditR",
          isOn: Binding(
            get: { connections.hooks[key] ?? false },
            set: { on in Task { await connections.setHook(app, on, brain.engine) } })
        )
        .editrFont(.caption)
        .help("When \(app.name) would ask you to approve a command or change, it asks in EditR instead")
      }
    }
    .padding(.vertical, 2)
    .accessibilityElement(children: .contain)
  }

  /// Choose the app's command by hand, then look again.
  private func locate(_ kind: AICommand.Kind) {
    let panel = NSOpenPanel()
    panel.message = "Choose \(kind.command), \(app.name)'s command-line tool."
    panel.canChooseDirectories = false
    panel.showsHiddenFiles = true
    panel.treatsFilePackagesAsDirectories = true
    guard panel.runModal() == .OK, let url = panel.url else { return }
    guard FileManager.default.isExecutableFile(atPath: url.path) else {
      connections.note(app, "\(url.lastPathComponent) isn't a program EditR can run.", failed: true)
      return
    }
    AICommand.locate(kind, at: url.path)
    Task { await connections.refresh(brain.engine) }
  }

  private func status(_ state: AIConnections.State?, present: Bool) -> String {
    if let error = state?.error { return error }
    guard let state else { return present ? "Checking\u{2026}" : "Not found on this Mac" }
    if state.current { return "Connected" }
    if state.connected { return "Connected to an older copy of EditR" }
    return present ? "Not connected" : "Not found on this Mac"
  }
  private func symbol(_ state: AIConnections.State?, present: Bool) -> String {
    if state?.error != nil || connections.stale(app) { return "exclamationmark.triangle" }
    if state?.current == true { return "checkmark.circle.fill" }
    return present ? "circle.dashed" : "minus.circle"
  }
}

/// Shown after choosing a memory folder: connect the AI apps on this Mac, or skip and connect
/// later in Settings › Connected AIs. Shown again when EditR has moved and an app still runs the
/// old copy.
struct ConnectAIsSetup: View {
  @EnvironmentObject var brain: Brain
  @ObservedObject private var connections = AIConnections.shared
  @Environment(\.dismiss) private var dismiss

  var body: some View {
    let apps = AIConnections.App.allCases.filter { connections.found.contains($0) }
    let missing = AIConnections.App.allCases.filter { !connections.found.contains($0) }
    let moved = apps.contains(where: connections.stale)
    return VStack(alignment: .leading, spacing: 16) {
      Text(moved ? "Reconnect your AI apps" : "Connect your AI apps").editrFont(.title2, weight: .semibold)
      Text(
        moved
          ? "EditR has moved, so some apps still look for it in the old place. Reconnect them to keep using your memories."
          : "Connected apps can read your memories and suggest changes, following the rules in Settings › Connected AIs. EditR adds itself to each app's settings and keeps a copy of the file as it was."
      )
      .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
      if !connections.loaded {
        ProgressView("Looking for AI apps\u{2026}").controlSize(.small)
      } else if apps.isEmpty {
        Label("No AI apps EditR can connect were found. Install Claude Code, Claude Desktop, Codex or Antigravity, then connect it in Settings › Connected AIs.", systemImage: "magnifyingglass")
          .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
      } else {
        VStack(alignment: .leading, spacing: 12) {
          ForEach(apps) { app in AIConnectionRow(connections: connections, app: app, offersHook: true) }
        }
        .editrCard()
        if !missing.isEmpty {
          Text("Not found on this Mac: " + missing.map(\.name).joined(separator: ", ") + ".")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
      }
      Text("You can connect, disconnect or copy a setup code any time in Settings › Connected AIs.")
        .editrFont(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
      HStack {
        Spacer()
        Button("Set Up Later") { finish() }.keyboardShortcut(.cancelAction)
        Button("Done") { finish() }.keyboardShortcut(.defaultAction).editrButton(.primary)
      }
    }
    .padding(24).frame(width: 520).editrCanvas()
    .task { if !connections.loaded { await connections.refresh(brain.engine) } }
  }

  private func finish() {
    UserDefaults.standard.set(true, forKey: AIConnections.seenKey)
    dismiss()
  }
}

/// Settings › Connected AIs: every app EditR can connect by itself, with the same buttons as
/// the setup sheet.
struct AIConnectionsSection: View {
  @EnvironmentObject var brain: Brain
  @ObservedObject private var connections = AIConnections.shared
  var body: some View {
    Section {
      ForEach(AIConnections.App.allCases) { app in AIConnectionRow(connections: connections, app: app) }
      Button("Check Again", systemImage: "arrow.clockwise") { Task { await connections.refresh(brain.engine) } }
    } header: {
      Text("Connect an AI app")
    } footer: {
      Text("Connect adds EditR to the app's own settings and keeps a copy of the file as it was, ending in .before-editr. Disconnect removes only EditR. If EditR moves, come back here and press Reconnect. For other apps, copy a setup code below.")
    }
    .task { await connections.refresh(brain.engine) }
  }
}
