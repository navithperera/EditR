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
      // Small composer requests stay in memory. Drain stdout concurrently with
      // stdin so a large argument cannot deadlock the two pipes.
      let inMemory = args.first == "writer" || args.first == "recall" || args.first == "code" || args.first == "plugins" || args.first == "jobs" || args.first == "projects" || args.first == "route" || args.first == "skills" || args.first == "questions"
        || args.starts(with: ["chats", "usage"]) || args.starts(with: ["chats", "handoff"])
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
        if !inMemory, input != nil { try? FileManager.default.removeItem(at: file) }
        if !inMemory { try? FileManager.default.removeItem(at: log) }
      }
      let pipe = Pipe()
      if inMemory {
        process.standardError = FileHandle.nullDevice
        if input != nil { process.standardInput = pipe }
      } else if let input {
        try Data(input.utf8).write(to: file, options: [.atomic, .completeFileProtection])
        process.standardInput = try FileHandle(forReadingFrom: file)
      }
      var stderr: FileHandle?
      if !inMemory {
        try Data().write(to: log, options: .completeFileProtection)
        stderr = try FileHandle(forWritingTo: log)
        process.standardError = stderr
      }
      defer { try? stderr?.close() }
      do { try process.run() } catch {
        throw EngineFailure(
          message:
            "EditR could not start its engine at \(executable.path). \(error.localizedDescription)")
      }
      if inMemory, let input {
        // An engine that stops before reading everything must not end EditR with SIGPIPE.
        _ = fcntl(pipe.fileHandleForWriting.fileDescriptor, F_SETNOSIGPIPE, 1)
        DispatchQueue.global().async {
          try? pipe.fileHandleForWriting.write(contentsOf: Data(input.utf8))
          try? pipe.fileHandleForWriting.close()
        }
      }
      let bytes = stdout.fileHandleForReading.readDataToEndOfFile()
      process.waitUntilExit()
      if inMemory { try? pipe.fileHandleForReading.close() }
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
