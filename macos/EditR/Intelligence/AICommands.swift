import Foundation

/// The AI command-line tools on this Mac that EditR can run itself: Claude Code, Codex and
/// Gemini through Antigravity's `agy`.
///
/// EditR runs them with least privilege: in an empty temporary folder, with Claude Code's tools
/// switched off, Codex in its read-only sandbox and Antigravity with its terminal sandbox on
/// and no way to approve changes, and with `EDITR_EXPLAINING` set so their
/// permission hooks never route EditR's own runs back to EditR. Their output is only shown,
/// never executed.
enum AICommand {
  enum Kind: String, Sendable, CaseIterable { case claude, codex, gemini }
  struct Tool: Sendable {
    let kind: Kind
    let url: URL
    var name: String {
      switch kind {
      case .claude: "Claude Code"
      case .codex: "Codex"
      case .gemini: "Gemini"
      }
    }
  }
  struct Failure: LocalizedError {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
  }
  static let bundledCodex = "/Applications/ChatGPT.app/Contents/Resources/codex-cli/bin/codex"
  /// Antigravity installs its command-line tool here without adding it to PATH.
  static var antigravityCLI: String {
    FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".gemini/bin/agy").path
  }

  /// The installed tools, found through the owner's login shell so their PATH applies.
  static func installed() -> [Tool] {
    let shell = Process()
    shell.executableURL = URL(fileURLWithPath: "/bin/zsh")
    shell.arguments = ["-lc", "command -v claude; command -v codex; command -v agy"]
    let pipe = Pipe()
    shell.standardOutput = pipe
    shell.standardError = FileHandle.nullDevice
    shell.standardInput = FileHandle.nullDevice
    try? shell.run()
    shell.waitUntilExit()
    let paths = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
      .split(separator: "\n").map(String.init).filter { $0.hasPrefix("/") }
    var found: [Tool] = []
    if let claude = paths.first(where: { $0.hasSuffix("/claude") }) {
      found.append(Tool(kind: .claude, url: URL(fileURLWithPath: claude)))
    }
    if let codex = paths.first(where: { $0.hasSuffix("/codex") })
      ?? (FileManager.default.isExecutableFile(atPath: bundledCodex) ? bundledCodex : nil)
    {
      found.append(Tool(kind: .codex, url: URL(fileURLWithPath: codex)))
    }
    if let agy = paths.first(where: { $0.hasSuffix("/agy") })
      ?? (FileManager.default.isExecutableFile(atPath: antigravityCLI) ? antigravityCLI : nil)
    {
      found.append(Tool(kind: .gemini, url: URL(fileURLWithPath: agy)))
    }
    return found
  }

  /// One answer to a prompt, with an optional model and effort. No tools, nothing saved.
  static func ask(
    _ tool: Tool, _ prompt: String, model: String? = nil, effort: String? = nil, seconds: Double = 300
  ) async throws -> String {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("editr-ai-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let answerFile = folder.appendingPathComponent("answer.txt")
    var arguments: [String]
    switch tool.kind {
    case .claude:
      arguments = ["-p", "--tools", "", "--no-session-persistence"]
      if let model, !model.isEmpty { arguments += ["--model", model] }
      if let effort, !effort.isEmpty { arguments += ["--effort", effort] }
    case .codex:
      arguments = ["exec", "--sandbox", "read-only", "--skip-git-repo-check", "--ephemeral", "--color", "never",
        "-o", answerFile.path]
      if let model, !model.isEmpty { arguments += ["-m", model] }
      if let effort, !effort.isEmpty { arguments += ["-c", "model_reasoning_effort=\"\(effort)\""] }
    case .gemini:
      // The terminal sandbox restricts commands, and in print mode nothing that needs approval
      // can run, since EditR never approves. Plan mode is not used: it writes a plan file
      // instead of answering.
      arguments = ["--sandbox", "--output-format", "text", "--print-timeout", "\(Int(seconds))s"]
      if let model, !model.isEmpty { arguments += ["--model", model] }
      if let effort, !effort.isEmpty { arguments += ["--effort", effort] }
      arguments.append("-p")
    }
    // The lead line also keeps a prompt from starting with "/", which agy reads as a command.
    arguments.append(tool.kind == .gemini ? geminiLead + prompt : prompt)
    let output = try await run(tool.url, arguments, in: folder, seconds: seconds)
    if tool.kind == .codex, let text = try? String(contentsOf: answerFile, encoding: .utf8),
      !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    {
      return text
    }
    return output
  }

  /// Codex's own list of the models it offers, with each one's effort levels.
  static func codexModels(_ tool: Tool) async -> [(slug: String, name: String, efforts: [String])] {
    guard let json = try? await run(tool.url, ["debug", "models"], in: FileManager.default.temporaryDirectory, seconds: 20),
      let data = json.data(using: .utf8),
      let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
      let models = root["models"] as? [[String: Any]]
    else { return [] }
    return models.compactMap { m in
      guard m["visibility"] as? String == "list", let slug = m["slug"] as? String else { return nil }
      let efforts = (m["supported_reasoning_levels"] as? [[String: Any]] ?? []).compactMap { $0["effort"] as? String }
      return (slug, m["display_name"] as? String ?? slug, efforts)
    }
  }

  static let geminiLead =
    "Answer in plain text in this reply. Don't create files or plans, and don't run commands.\n\n"

  /// Antigravity's models, one per Gemini model, with the effort levels it offers for each.
  static func geminiModels(_ tool: Tool) async -> [(slug: String, name: String, efforts: [String])] {
    guard let text = try? await run(tool.url, ["models"], in: FileManager.default.temporaryDirectory, seconds: 30)
    else { return [] }
    return parseGeminiModels(text)
  }
  /// `agy models` prints `slug<TAB>Name (Effort)` per line, with the effort also at the end of
  /// the slug, such as `gemini-4-hydrogen-high`.
  static func parseGeminiModels(_ text: String) -> [(slug: String, name: String, efforts: [String])] {
    let levels = ["low", "medium", "high", "xhigh", "max"]
    var order: [String] = []
    var names: [String: String] = [:]
    var efforts: [String: Set<String>] = [:]
    for line in text.split(separator: "\n") {
      let parts = line.split(separator: "\t", maxSplits: 1).map { $0.trimmingCharacters(in: .whitespaces) }
      guard parts.count == 2, parts[0].contains("-"), !parts[0].contains(" ") else { continue }
      var slug = parts[0], name = parts[1]
      if let level = levels.first(where: { slug.hasSuffix("-" + $0) }) {
        slug.removeLast(level.count + 1)
        efforts[slug, default: []].insert(level)
        if let open = name.lastIndex(of: "(") { name = String(name[..<open]).trimmingCharacters(in: .whitespaces) }
      }
      if names[slug] == nil {
        order.append(slug)
        names[slug] = name
      }
    }
    return order.map { slug in
      (slug, names[slug] ?? slug, levels.filter { efforts[slug, default: []].contains($0) })
    }
  }

  /// Run a tool and return its output. Output is read as it arrives, so a long answer never
  /// fills the pipe and stalls the tool. The tool is stopped after `seconds`.
  static func run(_ exe: URL, _ arguments: [String], in folder: URL, seconds: Double) async throws -> String {
    let process = Process()
    process.executableURL = exe
    process.arguments = arguments
    process.currentDirectoryURL = folder
    var env = ProcessInfo.processInfo.environment
    // The permission hook steps aside for EditR's own runs.
    env["EDITR_EXPLAINING"] = "1"
    process.environment = env
    let out = Pipe(), err = Pipe()
    process.standardOutput = out
    process.standardError = err
    process.standardInput = FileHandle.nullDevice
    let output = Collected(), errors = Collected()
    out.fileHandleForReading.readabilityHandler = { output.append($0.availableData) }
    err.fileHandleForReading.readabilityHandler = { errors.append($0.availableData) }
    return try await withTaskCancellationHandler {
      try await withCheckedThrowingContinuation { continuation in
        process.terminationHandler = { p in
          out.fileHandleForReading.readabilityHandler = nil
          err.fileHandleForReading.readabilityHandler = nil
          output.append(out.fileHandleForReading.readDataToEndOfFile())
          errors.append(err.fileHandleForReading.readDataToEndOfFile())
          if p.terminationStatus == 0 {
            continuation.resume(returning: output.text)
          } else if p.terminationReason == .uncaughtSignal {
            continuation.resume(throwing: Failure("\(exe.lastPathComponent) took too long and was stopped."))
          } else {
            let detail = errors.text.split(separator: "\n").last.map(String.init) ?? ""
            continuation.resume(
              throwing: Failure(
                "\(exe.lastPathComponent) stopped with an error\(detail.isEmpty ? "" : ": \(detail.prefix(200))"). Is it signed in?"))
          }
        }
        do { try process.run() } catch {
          continuation.resume(throwing: error)
          return
        }
        DispatchQueue.global().asyncAfter(deadline: .now() + seconds) {
          if process.isRunning { process.terminate() }
        }
      }
    } onCancel: {
      if process.isRunning { process.terminate() }
    }
  }
  /// Bytes from a pipe, gathered on its reading thread.
  private final class Collected: @unchecked Sendable {
    private var data = Data()
    private let lock = NSLock()
    func append(_ more: Data) {
      lock.lock()
      data.append(more)
      lock.unlock()
    }
    var text: String {
      lock.lock()
      defer { lock.unlock() }
      return String(decoding: data, as: UTF8.self)
    }
  }
}
