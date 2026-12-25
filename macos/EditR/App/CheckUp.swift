import AppKit
import Foundation

/// Check Up: every check that would have explained a problem in one line, run together. The
/// engine checks the memory folder, index, history and disks (`editr-engine doctor`); the app
/// checks the MCP helper, the AI apps and their connections, and LM Studio.
@MainActor final class CheckUp: ObservableObject {
  static let shared = CheckUp()

  enum Status: String, Decodable, Sendable, Comparable {
    case ok, warn, fail
    static func < (a: Status, b: Status) -> Bool { a.rank < b.rank }
    private var rank: Int { self == .ok ? 0 : self == .warn ? 1 : 2 }
  }
  /// What a check offers to fix it.
  enum Fix: Equatable {
    case startLMStudio
    case connectedAIs
    case models
  }
  struct Check: Identifiable, Decodable, Sendable {
    let id: String
    let status: Status
    let title: String
    let detail: String
    var fix: Fix? { nil }
  }
  struct Row: Identifiable {
    let id: String
    let status: Status
    let title: String
    let detail: String
    var fix: Fix?
  }

  @Published private(set) var rows: [Row] = []
  @Published private(set) var running = false
  @Published private(set) var finished: Date?

  var worst: Status { rows.map(\.status).max() ?? .ok }

  func run(_ engine: EditrEngineClient) async {
    guard !running else { return }
    running = true
    defer {
      running = false
      finished = Date()
    }
    var rows: [Row] = []
    do {
      struct Result: Decodable, Sendable { let checks: [Check] }
      let result = try await engine.run(["doctor"], as: Result.self)
      rows += result.checks.map { Row(id: $0.id, status: $0.status, title: $0.title, detail: $0.detail) }
    } catch {
      rows.append(Row(id: "engine", status: .fail, title: "Memory folder", detail: error.localizedDescription))
    }
    rows.append(await Self.mcp(engine.executable))
    rows += await aiApps(engine)
    rows += await lmStudio()
    self.rows = rows
  }

  /// Whether the helper AI apps run (`editr-engine mcp`) starts and answers MCP's handshake.
  nonisolated static func mcp(_ engine: URL) async -> Row {
    let answered: Bool = await Task.detached {
      let process = Process()
      process.executableURL = engine
      process.arguments = ["mcp"]
      let input = Pipe(), output = Pipe()
      process.standardInput = input
      process.standardOutput = output
      process.standardError = FileHandle.nullDevice
      guard (try? process.run()) != nil else { return false }
      let hello = #"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"editr-check-up","version":"1"}}}"#
      input.fileHandleForWriting.write(Data((hello + "\n").utf8))
      // Stop waiting after 5 seconds: a helper that hangs is as broken as one that fails.
      DispatchQueue.global().asyncAfter(deadline: .now() + 5) { if process.isRunning { process.terminate() } }
      var reply = Data()
      while !reply.contains(UInt8(ascii: "\n")) {
        let chunk = output.fileHandleForReading.availableData
        if chunk.isEmpty { break }
        reply.append(chunk)
      }
      try? input.fileHandleForWriting.close()
      if process.isRunning { process.terminate() }
      let text = String(decoding: reply, as: UTF8.self)
      return text.contains(#""id":1"#) && text.contains(#""result""#)
    }.value
    return answered
      ? Row(id: "mcp", status: .ok, title: "Helper for AI apps", detail: "Starts and answers.")
      : Row(
        id: "mcp", status: .fail, title: "Helper for AI apps",
        detail: "EditR's helper at \(engine.path) didn't answer. Reinstall EditR, then reconnect your AI apps.")
  }

  /// Each AI app: found, and connected to this copy of EditR.
  private func aiApps(_ engine: EditrEngineClient) async -> [Row] {
    let connections = AIConnections.shared
    await connections.refresh(engine)
    let tools = await Task.detached { AICommand.installed() }.value
    return AIConnections.App.allCases.compactMap { app in
      let id = "ai-" + app.rawValue
      if let error = connections.state(app)?.error {
        return Row(id: id, status: .warn, title: app.name, detail: error, fix: .connectedAIs)
      }
      if connections.stale(app) {
        return Row(
          id: id, status: .warn, title: app.name,
          detail: "Connected to an older copy of EditR, as after EditR moves. Reconnect it.", fix: .connectedAIs)
      }
      guard connections.found.contains(app) else {
        // An app that isn't installed is fine; say where EditR looked in case it is.
        guard let kind = app.command else { return nil }
        return Row(id: id, status: .ok, title: app.name, detail: "Not found. Looked in \(AICommand.looked(kind)).", fix: .connectedAIs)
      }
      var detail = connections.connected(app) ? "Connected." : "Found, not connected."
      if let kind = app.command, let tool = tools.first(where: { $0.kind == kind }) {
        detail += " Runs \(Self.tidy(tool.url.path))."
      }
      return Row(id: id, status: .ok, title: app.name, detail: detail, fix: connections.connected(app) ? nil : .connectedAIs)
    }
  }

  /// LM Studio, when it's on this Mac: whether its server is on.
  private func lmStudio() async -> [Row] {
    let models = LocalModels.shared
    await models.refresh()
    switch models.status {
    case .notInstalled: return []
    case .running:
      return [Row(id: "lmstudio", status: .ok, title: "LM Studio", detail: "Its server is on, with \(models.models.count) models.")]
    case .closed:
      return [Row(id: "lmstudio", status: .ok, title: "LM Studio", detail: LocalModels.explanation(.closed), fix: .startLMStudio)]
    case .serverOff:
      return [Row(id: "lmstudio", status: .warn, title: "LM Studio", detail: LocalModels.explanation(.serverOff), fix: .startLMStudio)]
    }
  }

  /// A path with the home folder shown as ~.
  nonisolated static func tidy(_ path: String) -> String {
    let home = FileManager.default.homeDirectoryForCurrentUser.path
    return path.hasPrefix(home) ? "~" + path.dropFirst(home.count) : path
  }

  // MARK: Copy Diagnostics

  /// A report to paste into a bug report or another Claude session: versions and each check's
  /// result, with the memory folder's location left out. Memories are never part of it.
  func diagnostics(vault: String?) -> String {
    let info = Bundle.main.infoDictionary ?? [:]
    let version = info["CFBundleShortVersionString"] as? String ?? "?"
    let build = info["CFBundleVersion"] as? String ?? "?"
    let os = ProcessInfo.processInfo.operatingSystemVersionString
    var lines = [
      "EditR \(version) (\(build)) on macOS \(os), \(ProcessInfo.processInfo.processorCount) cores,"
        + " \(ProcessInfo.processInfo.physicalMemory / (1 << 30)) GB memory",
      "Checked \(finished.map { ISO8601DateFormatter().string(from: $0) } ?? "never")",
      "",
    ]
    for row in rows {
      // This row names notes, which can name people or projects.
      let detail = row.id == "unreadable" ? "Names left out." : row.detail
      lines.append("[\(row.status.rawValue.uppercased())] \(row.title): \(detail)")
    }
    return Self.redact(lines.joined(separator: "\n"), vault: vault)
  }

  /// The report without the memory folder's location (it can name people or projects) and with
  /// the home folder as ~.
  nonisolated static func redact(_ text: String, vault: String?) -> String {
    var text = text
    if let vault, !vault.isEmpty { text = text.replacingOccurrences(of: vault, with: "<memory folder>") }
    let home = FileManager.default.homeDirectoryForCurrentUser.path
    return text.replacingOccurrences(of: home, with: "~")
  }
}
