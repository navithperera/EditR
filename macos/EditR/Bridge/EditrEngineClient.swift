import Foundation

struct EngineFailure: LocalizedError, Sendable {
  let message: String
  var errorDescription: String? { message }
}

struct EditrEngineClient: Sendable {
  var vaultID: String? = nil
  let executable: URL
  init(
    executable: URL = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/editr-engine")
  ) {
    self.executable = executable
  }

  private struct Envelope<T: Decodable>: Decodable {
    let ok: Bool
    let data: T?
    let error: String?
  }

  func run<T: Decodable & Sendable>(_ args: [String], input: String? = nil, as: T.Type) async throws
    -> T
  {
    try Task.checkCancellation()
    return try await Task.detached(priority: .userInitiated) {
      // File-backed stdin prevents pipe backpressure for large memory dumps.
      let process = Process()
      process.executableURL = executable
      process.arguments = args + (vaultID.map { ["--vault-id", $0] } ?? []) + ["--json"]
      let stdout = Pipe()
      process.standardOutput = stdout
      let temporary = FileManager.default.temporaryDirectory
      let file = temporary.appendingPathComponent(UUID().uuidString)
      // A file keeps diagnostics from blocking the engine while stdout is drained.
      let log = temporary.appendingPathComponent(UUID().uuidString + ".log")
      defer {
        if input != nil { try? FileManager.default.removeItem(at: file) }
        try? FileManager.default.removeItem(at: log)
      }
      if let input {
        try Data(input.utf8).write(to: file, options: [.atomic, .completeFileProtection])
        process.standardInput = try FileHandle(forReadingFrom: file)
      }
      try Data().write(to: log, options: .completeFileProtection)
      let stderr = try FileHandle(forWritingTo: log)
      defer { try? stderr.close() }
      process.standardError = stderr
      do { try process.run() } catch {
        throw EngineFailure(
          message:
            "EditR could not start its engine at \(executable.path). \(error.localizedDescription)")
      }
      let bytes = stdout.fileHandleForReading.readDataToEndOfFile()
      process.waitUntilExit()
      guard let result = try? JSONDecoder().decode(Envelope<T>.self, from: bytes) else {
        throw Self.failure(
          status: process.terminationStatus, reason: process.terminationReason,
          stdout: bytes, stderr: (try? Data(contentsOf: log)) ?? Data())
      }
      guard result.ok, let value = result.data else {
        throw EngineFailure(message: result.error ?? "Engine failed")
      }
      return value
    }.value
  }

  /// Explain an engine exit that produced no readable JSON envelope.
  private static func failure(
    status: Int32, reason: Process.TerminationReason, stdout: Data, stderr: Data
  ) -> EngineFailure {
    let detail = [stderr, stdout].lazy
      .map { String(decoding: $0, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines) }
      .first { !$0.isEmpty }
      .map { text in text.count > 600 ? "…" + String(text.suffix(600)) : text }
    let exit =
      reason == .uncaughtSignal
      ? "stopped unexpectedly (signal \(status))"
      : status == 0 ? "returned an unreadable response" : "exited with status \(status)"
    return EngineFailure(
      message: "The EditR engine \(exit)." + (detail.map { "\n\n" + $0 } ?? ""))
  }

  func execute(_ args: [String], input: String? = nil) async throws {
    _ = try await run(args, input: input, as: Empty.self)
  }

  struct Empty: Decodable, Sendable {}
  /// One matching statement: its note, section and line.
  struct Hit: Decodable, Sendable, Identifiable {
    let path, title, snippet, updated: String
    var heading: String? = nil
    var line: Int? = nil
    var id: String { "\(path):\(line ?? 0)" }
  }
  struct NoteText: Decodable, Sendable { let raw: String }
  struct Vault: Codable, Identifiable, Sendable, Equatable {
    let id, name, path: String
    let is_cloud_synced: Bool
  }
  struct Config: Decodable, Sendable, Equatable {
    let vaults: [Vault]
    let active_vault_id: String?
    let write_mode: String
    let lock_memory_files, shadow_git_enabled, enable_menu_bar_utility: Bool
    /// The most sensitive memories each connected AI may see, by its MCP client name.
    var clients: [String: String]? = nil
    var default_access: String? = nil
    var semantic_search: Bool? = nil
    /// How much each connected AI is given when it reads a note: brief, standard or full.
    var detail: [String: String]? = nil
    var default_detail: String? = nil
    var permission_wait: Int? = nil
    var explainer: String? = nil
    var active: Vault? { vaults.first { $0.id == active_vault_id } }
  }
}
