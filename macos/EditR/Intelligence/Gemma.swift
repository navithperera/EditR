import CryptoKit
import Foundation

/// Gemma 4 E2B, tuned by Kamil Pyć's Skyfall to choose a control from a list, which is how Computer
/// Use's Fast executor finds things. It runs on the Neural Engine in the `editr-gemma` helper, not
/// in LM Studio, and needs macOS 27. It reads the names in the Accessibility tree, so it can't see
/// a control that has none: Holo, which looks at the picture, is for those.
@MainActor final class Gemma: ObservableObject {
  static let shared = Gemma()

  /// Its name where the other models have an LM Studio key.
  nonisolated static let key = "gemma-4-e2b-skyfall"
  nonisolated static let name = "Gemma 4 E2B"

  // MARK: Its files

  /// One file EditR downloads: where it is, and the bytes it must turn out to be.
  struct Piece: Sendable {
    let file: String
    let url: String
    let bytes: Int64
    let sha256: String
    /// Where it sits inside a zip archive, compressed, so the rest needn't be downloaded.
    var range: Range<Int64>?
  }
  /// Pinned to one version of each. Keep the libraries in step with `Runtime.pins` in
  /// macos/Helpers/editr-gemma.swift.
  nonisolated static let model = Piece(
    file: "gemma-4-E2B-skyfall_coreai_4k.litertlm",
    url: "https://huggingface.co/KamilPyc/gemma-4-E2B-skyfall-coreai/resolve/3b011f7cc4efee7ea2b7d17cc629ec04f8060104/gemma-4-E2B-skyfall_coreai_4k.litertlm",
    bytes: 3_193_123_456, sha256: "205e18aeb786ebbc435af080a42545948f90e974969baae90482993c3fc57278")
  nonisolated static let libraries = [
    Piece(
      file: "liblitert-lm.dylib",
      url: "https://files.pythonhosted.org/packages/52/6d/2341e0fb16e79f9e7cd694ed283cd36585b295746e27b3a6275e50ee41cd/litert_lm_api_nightly-0.21.0.dev20261217-py3-none-macosx_12_0_arm64.whl",
      bytes: 32_439_200, sha256: "2cf700abd2b3ccce104a8728689c2e2e9ca2bdcbc530707f3ae6f132ad56c5a8", range: 51_454..<13_939_136),
    Piece(
      file: "libLiteRtDispatch_AppleCoreAI.dylib",
      url: "https://storage.googleapis.com/litert/binaries/nightly/archive/litert_prebuilts_20261218.zip",
      bytes: 956_832, sha256: "cbc11f6b32e828cf7664760e52b01db5e51fd0e012e2a0dfea034b26bb388f91", range: 317_728_810..<318_080_259),
  ]
  /// What the download takes, and what it needs once macOS has compiled it for the Neural Engine.
  nonisolated static let downloadSize = "3.2 GB"
  nonisolated static let diskBytes: Int64 = 4_600_000_000

  /// LiteRT-LM's usual folder, so Skyfall and EditR share one copy.
  nonisolated static var folder: URL {
    if let test = ProcessInfo.processInfo.environment["EDITR_LITERT_DIR"] { return URL(fileURLWithPath: test, isDirectory: true) }
    return FileManager.default.homeDirectoryForCurrentUser.appending(path: ".litert-lm", directoryHint: .isDirectory)
  }
  nonisolated static var modelFolder: URL { folder.appending(path: "models/gemma-4-E2B-skyfall", directoryHint: .isDirectory) }
  nonisolated static var modelFile: URL { modelFolder.appending(path: model.file) }
  /// The shared libraries, and EditR's own copy for when another app has a different version there.
  nonisolated static var runtimeFolders: [URL] {
    [folder.appending(path: "runtime", directoryHint: .isDirectory), folder.appending(path: "runtime/editr-0.21.0.dev20261217", directoryHint: .isDirectory)]
  }
  nonisolated static func isWhole(_ piece: Piece, in folder: URL) -> Bool {
    let size = try? FileManager.default.attributesOfItem(atPath: folder.appending(path: piece.file).path)[.size] as? NSNumber
    return size?.int64Value == piece.bytes
  }
  nonisolated static func hasLibraries(_ folder: URL) -> Bool { libraries.allSatisfy { isWhole($0, in: folder) } }

  /// Whether this Mac can run it.
  nonisolated static var supported: Bool {
    if #available(macOS 27, *) { true } else { false }
  }
  /// Whether it's downloaded. The sizes are checked here and the libraries' SHA-256 by the helper.
  nonisolated static var installed: Bool { isWhole(model, in: modelFolder) && runtimeFolders.contains(where: hasLibraries) }
  nonisolated static var ready: Bool { supported && installed }

  // MARK: Downloading

  /// How much of the download is done, from 0 to 1; nil when none is running.
  @Published private(set) var progress: Double?
  /// The first load after a download, when macOS compiles the model: up to half a minute.
  @Published private(set) var preparing = false
  @Published private(set) var loaded = false
  @Published var issue = ""

  func download() async {
    guard Self.supported, progress == nil, !preparing else { return }
    if let shortfall = DiskSpace.shortfall(Self.name, bytes: Self.isWhole(Self.model, in: Self.modelFolder) ? 1_400_000_000 : Self.diskBytes, at: Self.folder) {
      issue = shortfall
      return
    }
    issue = ""
    progress = 0
    do {
      if !Self.runtimeFolders.contains(where: Self.hasLibraries) {
        // Another version in the shared folder belongs to another app: leave it alone.
        let shared = Self.runtimeFolders[0]
        let taken = Self.libraries.contains { FileManager.default.fileExists(atPath: shared.appending(path: $0.file).path) }
        for piece in Self.libraries { try await Self.fetch(piece, into: taken ? Self.runtimeFolders[1] : shared) }
      }
      if !Self.isWhole(Self.model, in: Self.modelFolder) {
        try await Self.fetch(Self.model, into: Self.modelFolder) { done in
          Task { @MainActor in if Gemma.shared.progress != nil { Gemma.shared.progress = done } }
        }
      }
      progress = nil
      preparing = true
      defer { preparing = false }
      try await LocalModels.shared.makingRoom { try await self.load() }
    } catch {
      issue = "Gemma isn't ready: \(error.localizedDescription)"
    }
    progress = nil
  }

  nonisolated private static func fetch(_ piece: Piece, into folder: URL, progress: @escaping @Sendable (Double) -> Void = { _ in }) async throws {
    guard let url = URL(string: piece.url) else { throw EngineFailure(message: "The address for \(piece.file) is wrong.") }
    var request = URLRequest(url: url)
    if let range = piece.range { request.setValue("bytes=\(range.lowerBound)-\(range.upperBound - 1)", forHTTPHeaderField: "Range") }
    let temporary = try await GemmaDownload.run(request, expecting: piece.range == nil ? 200 : 206, progress: progress)
    defer { try? FileManager.default.removeItem(at: temporary) }
    try await Task.detached(priority: .userInitiated) {
      try install(temporary, as: piece, into: folder)
    }.value
  }
  /// Puts a downloaded file in place, only if it is exactly the one EditR expects.
  nonisolated static func install(_ temporary: URL, as piece: Piece, into folder: URL) throws {
    if piece.range != nil {
      // A zip entry is raw deflate, which Foundation calls zlib.
      let packed = try Data(contentsOf: temporary)
      guard let whole = try? (packed as NSData).decompressed(using: .zlib) as Data else {
        throw EngineFailure(message: "\(piece.file) arrived damaged. Try again.")
      }
      try whole.write(to: temporary)
    }
    guard try digest(temporary) == piece.sha256 else {
      throw EngineFailure(message: "\(piece.file) isn't the version EditR checked, so it was thrown away.")
    }
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let target = folder.appending(path: piece.file)
    if FileManager.default.fileExists(atPath: target.path) {
      _ = try FileManager.default.replaceItemAt(target, withItemAt: temporary)
    } else {
      try FileManager.default.moveItem(at: temporary, to: target)
    }
  }
  nonisolated static func digest(_ file: URL) throws -> String {
    let handle = try FileHandle(forReadingFrom: file)
    defer { try? handle.close() }
    var hash = SHA256()
    while try autoreleasepool(invoking: {
      guard let data = try handle.read(upToCount: 8 << 20), !data.isEmpty else { return false }
      hash.update(data: data)
      return true
    }) {}
    return hash.finalize().map { String(format: "%02x", $0) }.joined()
  }

  // MARK: When it loads

  /// Auto: when a step first needs it, until it has been unused for five minutes. Manual: only
  /// when the owner loads it, until they unload it.
  enum Loading: String, CaseIterable {
    case auto, manual
    static let key = "gemmaLoading"
    static var saved: Loading { UserDefaults.standard.string(forKey: key).flatMap(Self.init) ?? .auto }
    var title: String { self == .auto ? "Auto" : "Manual" }
  }
  /// The Load button.
  func loadNow() async {
    issue = ""
    do { try await LocalModels.shared.makingRoom { try await self.load() } } catch { issue = error.localizedDescription }
  }
  /// Starts or stops the five minutes after the setting changes.
  func loadingChanged() { if loaded { rest() } }

  // MARK: The converted copy

  /// The size of macOS's converted copy; nil when it's missing.
  @Published private(set) var copySize: Int64?
  /// Whether `copySize` has been read yet.
  @Published private(set) var copyChecked = false
  /// The Convert button is working.
  @Published private(set) var converting = false
  private var deletingCopy = false

  func checkCopy() async {
    let helper = Self.helper.lastPathComponent
    copySize = await Task.detached(priority: .userInitiated) { GemmaCopy.size(for: helper) }.value
    copyChecked = true
  }
  /// Unloads Gemma, which has the copy open, and deletes it.
  func deleteCopy() async {
    guard !deletingCopy, !converting, !starting else { return }
    guard waiting.isEmpty else { issue = "Gemma is busy. Try again when it has finished."; return }
    deletingCopy = true
    issue = ""
    await unloadAndWait()
    let helper = Self.helper.lastPathComponent
    do { try await Task.detached(priority: .userInitiated) { try GemmaCopy.delete(for: helper) }.value } catch {
      issue = "Couldn't delete the converted copy: \(error.localizedDescription)"
    }
    deletingCopy = false
    await checkCopy()
  }
  /// Loading is what makes macOS convert the model. Gemma doesn't stay loaded afterwards.
  func convert() async {
    guard !converting, !deletingCopy else { return }
    converting = true
    defer { converting = false }
    let wasLoaded = loaded
    await loadNow()
    if !wasLoaded, waiting.isEmpty { await unloadAndWait() }
    await checkCopy()
    if copySize == nil, issue.isEmpty { issue = "macOS didn't keep a converted copy. Gemma still works, but loads slowly." }
  }

  // MARK: The helper

  private struct Request: Encodable, Sendable {
    var id = 0
    let op: String
    var lines: [String]?
    let text: String
    var image: String?
  }
  struct Reply: Decodable, Sendable {
    let id: Int
    var pick: Int?
    var p: Double?
    var text: String?
    var error: String?
  }
  private var process: Process?
  private var input: FileHandle?
  private var waiting: [Int: CheckedContinuation<Reply, any Error>] = [:]
  private var lastID = 0
  @Published private(set) var starting = false
  private var idle: Task<Void, Never>?
  private let writing = DispatchQueue(label: "com.editr.gemma.write")
  /// Unused this long, the helper quits and its memory (about 1.1 GB) goes back to the Mac.
  static let idleSeconds: Double = 300
  /// What it needs to load, beyond the 2 GB EditR leaves free.
  nonisolated static let memoryBytes: UInt64 = 1_500 << 20

  static var helper: URL {
    #if EDITR_REGRESSION
      if let test = ProcessInfo.processInfo.environment["EDITR_GEMMA_HELPER"] { return URL(fileURLWithPath: test) }
    #endif
    return Bundle.main.bundleURL.appending(path: "Contents/Helpers/editr-gemma")
  }

  /// Starts the helper unless it's running. Call inside `LocalModels.makingRoom`. A step that is
  /// stopped stops waiting, but the load finishes, so the next step doesn't start it over.
  func load() async throws {
    while deletingCopy { try await Task.sleep(for: .milliseconds(20)) }
    if !loaded, !starting {
      starting = true
      Task {
        defer { starting = false }
        do {
          try await start()
          loadFailure = ""
        } catch { loadFailure = error.localizedDescription }
      }
    }
    while starting { try await Task.sleep(for: .milliseconds(20)) }
    guard loaded else { throw EngineFailure(message: loadFailure.isEmpty ? "Gemma stopped." : loadFailure) }
  }
  private var loadFailure = ""

  private func start() async throws {
    guard Self.supported else { throw EngineFailure(message: "Gemma needs macOS 27. Use Medium on this Mac.") }
    guard Self.isWhole(Self.model, in: Self.modelFolder), let runtime = Self.runtimeFolders.first(where: Self.hasLibraries) else {
      throw EngineFailure(message: "Gemma isn't downloaded. Get it in Settings › Models.")
    }
    guard LocalModels.headroom() >= Self.memoryBytes + 2 << 30 else {
      throw EngineFailure(message: "Too little free memory to load Gemma. Close unused apps first.")
    }
    // The files macOS unpacks while loading stay in memory, off the SSD.
    guard let folder = GemmaScratch.folder else { throw EngineFailure(message: "macOS gave Gemma no temporary folder.") }
    let scratch = try await Task.detached(priority: .userInitiated) { try GemmaScratch.attach(at: folder) }.value
    do { try await launch(runtime) } catch {
      await Task.detached { GemmaScratch.detach(scratch, from: folder) }.value
      throw error
    }
    await Task.detached(priority: .userInitiated) { GemmaScratch.detach(scratch, from: folder) }.value
    guard process != nil else { throw EngineFailure(message: "Gemma stopped.") }
    guard LocalModels.headroom() >= 1 << 30 else {
      unload()
      throw EngineFailure(message: "Memory ran low, so EditR unloaded Gemma. Close unused apps first.")
    }
    loaded = true
    rest()
    Task { await checkCopy() }
  }

  private func launch(_ runtime: URL) async throws {
    let process = Process()
    let (stdin, stdout) = (Pipe(), Pipe())
    process.executableURL = Self.helper
    process.arguments = [runtime.path, Self.modelFile.path, Self.modelFolder.appending(path: "litert-cache").path]
    // Only what it needs: none of EditR's own environment.
    let environment = ProcessInfo.processInfo.environment
    process.environment = environment.filter { ["HOME", "TMPDIR", "USER"].contains($0.key) }
    process.standardInput = stdin
    process.standardOutput = stdout
    process.standardError = FileHandle.nullDevice
    // A helper that quits must not take EditR with it when EditR writes to it.
    _ = fcntl(stdin.fileHandleForWriting.fileDescriptor, F_SETNOSIGPIPE, 1)
    self.process = process
    input = stdin.fileHandleForWriting
    let lines = Self.lines(from: stdout.fileHandleForReading)
    do { try process.run() } catch {
      stop(process, "Gemma's helper didn't start.")
      throw error
    }
    Task { [weak self] in
      for await line in lines {
        guard let reply = try? JSONDecoder().decode(Reply.self, from: line) else { continue }
        self?.take(reply)
      }
      self?.stop(process, "Gemma stopped.")
    }
    // The first load after a download or a macOS update compiles the model.
    let ready = try await reply(to: nil, within: 180)
    if let error = ready.error {
      stop(process, error)
      throw EngineFailure(message: error)
    }
  }

  /// Quits the helper, which gives its memory back at once.
  func unload() {
    guard let process else { return }
    stop(process, "Gemma was unloaded.")
  }
  /// Quits it and waits until its memory is free, before another model loads.
  func unloadAndWait() async {
    // A load that was asked for but has no process yet would otherwise start beside that model.
    while starting, process == nil { try? await Task.sleep(for: .milliseconds(5)) }
    guard let process else { return }
    unload()
    for _ in 0..<40 where process.isRunning { try? await Task.sleep(for: .milliseconds(50)) }
  }

  private func stop(_ ended: Process, _ why: String) {
    // An old helper's ending says nothing about a newer one.
    guard ended === process else { return }
    idle?.cancel()
    loaded = false
    process = nil
    try? input?.close()
    input = nil
    if ended.isRunning { ended.terminate() }
    let left = waiting.values
    waiting = [:]
    for continuation in left { continuation.resume(throwing: EngineFailure(message: why)) }
  }
  private func take(_ reply: Reply) { waiting.removeValue(forKey: reply.id)?.resume(returning: reply) }

  private func rest() {
    idle?.cancel()
    guard Loading.saved == .auto else { return }
    idle = Task { [weak self] in
      try? await Task.sleep(for: .seconds(Self.idleSeconds))
      if !Task.isCancelled { self?.unload() }
    }
  }

  /// Sends a request and waits for its answer; nil waits for the helper to say it's ready.
  private func reply(to request: Request?, within seconds: Double) async throws -> Reply {
    try Task.checkCancellation()
    guard let process, let input else { throw EngineFailure(message: "Gemma isn't running.") }
    let id: Int
    var line = Data()
    if var request {
      lastID += 1
      id = lastID
      request.id = id
      line = try JSONEncoder().encode(request) + Data("\n".utf8)
    } else {
      id = 0
    }
    let limit = Task { [weak self] in
      try await Task.sleep(for: .seconds(seconds))
      self?.stop(process, "Gemma took too long.")
    }
    defer { limit.cancel() }
    return try await withTaskCancellationHandler {
      try await withCheckedThrowingContinuation { continuation in
        waiting[id] = continuation
        if !line.isEmpty { writing.async { [line] in try? input.write(contentsOf: line) } }
      }
    } onCancel: {
      Task { @MainActor in
        Gemma.shared.waiting.removeValue(forKey: id)?.resume(throwing: CancellationError())
      }
    }
  }
  private func answer(_ request: Request, within seconds: Double) async throws -> Reply {
    if Loading.saved == .manual, !loaded, !starting {
      throw EngineFailure(message: "Gemma isn't loaded. Load it in Settings › Models, or set Load Gemma to Auto.")
    }
    try await load()
    idle?.cancel()
    defer { if loaded { rest() } }
    let reply = try await reply(to: request, within: seconds)
    if let error = reply.error { throw EngineFailure(message: error) }
    return reply
  }

  nonisolated private static func lines(from handle: FileHandle) -> AsyncStream<Data> {
    AsyncStream { continuation in
      // Only the handler, which runs one call at a time, touches it.
      nonisolated(unsafe) var rest = Data()
      handle.readabilityHandler = { handle in
        let data = handle.availableData
        guard !data.isEmpty else {
          handle.readabilityHandler = nil
          continuation.finish()
          return
        }
        rest += data
        while let end = rest.firstIndex(of: 10) {
          continuation.yield(Data(rest[..<end]))
          rest = Data(rest[rest.index(after: end)...])
        }
      }
    }
  }

  // MARK: Choosing a control

  /// The most controls it reads at once: one letter each, less n, which starts "none".
  nonisolated static let listLimit = 51
  /// Lists it reads for one step before giving up, on a screen with more controls than that.
  nonisolated static let listsPerStep = 3
  /// How sure it must be, as Skyfall requires. Below this it's treated as not found.
  nonisolated static let sure = 0.9

  /// The control a step means, or nil when Gemma isn't sure of one. It is asked twice, with the
  /// list turned round the second time, and must choose the same control both times.
  func pick(_ target: String, scrolling: Bool = false, from controls: [UsRTree.Candidate]) async throws -> UsRTree.Candidate? {
    let lists = await Task.detached(priority: .userInitiated) { Self.lists(controls, for: target) }.value
    let task = Self.task(target, scrolling: scrolling)
    return try await LocalModels.shared.makingRoom {
      for list in lists.prefix(Self.listsPerStep) {
        let lines = list.map(Self.line)
        let first = try await self.answer(Request(op: "pick", lines: lines, text: task), within: 15)
        guard let index = Self.accepted(first, count: list.count) else { continue }
        let second = try await self.answer(Request(op: "pick", lines: lines.reversed(), text: task), within: 15)
        guard let again = Self.accepted(second, count: list.count), again == list.count - 1 - index else { return nil }
        return list[index]
      }
      return nil
    }
  }
  nonisolated static func accepted(_ reply: Reply, count: Int) -> Int? {
    guard let pick = reply.pick, let p = reply.p, p >= sure, (0..<count).contains(pick) else { return nil }
    return pick
  }

  /// Answers a question about a picture of the screen.
  func ask(_ question: String, picture: Data) async throws -> String {
    try await LocalModels.shared.makingRoom {
      try await self.answer(Request(op: "ask", text: Self.clean(question, limit: 2_000), image: picture.base64EncodedString()), within: 60).text ?? ""
    }
  }

  func tidy(_ question: String) async throws -> String {
    try await LocalModels.shared.makingRoom { try await self.answer(Request(op: "ask", text: question), within: 20).text ?? "" }
  }

  /// The owner's loosely worded request as steps, or nil when Gemma can't, or adds something.
  func rewrite(_ task: String) async throws -> [UsRDriver.Step]? {
    let reply = try await LocalModels.shared.makingRoom {
      try await self.answer(Request(op: "ask", text: UsRDriver.rewritePrompt(Self.clean(task, limit: 400))), within: 20).text ?? ""
    }
    return UsRDriver.rewritten(reply, of: task)
  }

  /// The step as Gemma is asked it: what to find, with no "click". On 110 made-up targets (23
  /// December 2026) it found 86 that way and 70 with "click the…", with none wrong either way.
  /// "Icon" goes too: it says how a control looks, and "the repeat icon" once matched "Icon View".
  nonisolated static func task(_ target: String, scrolling: Bool) -> String {
    // Steps arrive whole: “Click the Send button”, or “scroll in the sidebar”.
    let said = clean(target, limit: 300)
    var words = scrolling ? said.replacing(/^scroll\s+(?:in|on|over)\s+/.ignoresCase(), with: "") : UsRTree.withoutCommand(said)
    if words.lowercased().hasPrefix("the ") { words = String(words.dropFirst(4)) }
    if words.lowercased().hasSuffix(" icon") { words = String(words.dropLast(5)) }
    return scrolling ? "scroll in the " + words : words
  }
  /// A control as the model reads it: its kind and its name.
  nonisolated static func line(_ control: UsRTree.Candidate) -> String { "\(control.role) \"\(clean(control.names.first ?? "", limit: 80))\"" }
  /// Text from the screen on one line, unable to end its own quotes or pass for the model's turn
  /// markers: a page mustn't be able to write part of the question.
  nonisolated static func clean(_ text: String, limit: Int) -> String {
    let flat = text.split(whereSeparator: \.isWhitespace).joined(separator: " ")
      .replacingOccurrences(of: "<|", with: "< ").replacingOccurrences(of: "|>", with: " >").replacingOccurrences(of: "\"", with: "'")
    return String(flat.prefix(limit))
  }

  nonisolated private static let roles = UsRTree.clickable.union(["AXTextArea", "AXStaticText"])
  /// The controls worth asking about, in lists the model can read, the likeliest first when there
  /// are too many for one. A label inside a control with the same name is that control.
  nonisolated static func lists(_ controls: [UsRTree.Candidate], for target: String) -> [[UsRTree.Candidate]] {
    var kept: [(control: UsRTree.Candidate, name: String)] = []
    let named = controls.filter { roles.contains($0.role) }.map { (control: $0, name: UsRTree.normalized($0.names.first ?? "")) }
    for item in named.filter({ $0.control.role != "AXStaticText" }) + named.filter({ $0.control.role == "AXStaticText" }) where !item.name.isEmpty {
      let center = CGPoint(x: item.control.frame.midX, y: item.control.frame.midY)
      if !kept.contains(where: { $0.name == item.name && $0.control.frame.contains(center) }) { kept.append(item) }
    }
    var ordered = kept.map(\.control)
    if ordered.count > listLimit {
      let wanted = words(target)
      func score(_ control: UsRTree.Candidate) -> Int {
        // A step often names a field by what it's for; plain text is rarely what's meant.
        var total = 0
        if ["AXTextField", "AXTextArea", "AXComboBox"].contains(control.role) { total = 2 } else if control.role == "AXStaticText" { total = -1 }
        for word in words(control.names.joined(separator: " ")) {
          if wanted.contains(word) { total += 10 } else if word.count >= 4, wanted.contains(where: { $0.count >= 4 && ($0.hasPrefix(word) || word.hasPrefix($0)) }) { total += 3 }
        }
        return total
      }
      // Ties keep the screen's order.
      let scored: [(place: Int, score: Int)] = ordered.indices.map { ($0, score(ordered[$0])) }
      let best = scored.sorted { $0.score == $1.score ? $0.place < $1.place : $0.score > $1.score }
      ordered = best.map { ordered[$0.place] }
    }
    return stride(from: 0, to: ordered.count, by: listLimit).map { Array(ordered[$0..<min($0 + listLimit, ordered.count)]) }
  }
  nonisolated private static func words(_ text: String) -> Set<String> {
    Set(text.lowercased().split { !$0.isLetter && !$0.isNumber }.map(String.init)).subtracting(["the", "a", "an", "in", "on", "of", "to", "at", "and", "button", "field", "icon", "tab"])
  }
  /// Whether another control of the same kind and name is on the screen: the model only sees
  /// names, so it can't have told them apart.
  nonisolated static func hasTwin(_ control: UsRTree.Candidate, in controls: [UsRTree.Candidate]) -> Bool {
    let name = UsRTree.normalized(control.names.first ?? "")
    return controls.contains { other in
      other.role == control.role && UsRTree.normalized(other.names.first ?? "") == name
        && !control.frame.contains(CGPoint(x: other.frame.midX, y: other.frame.midY))
        && !other.frame.contains(CGPoint(x: control.frame.midX, y: control.frame.midY))
    }
  }
}

/// One download to a temporary file, with progress, picking up where it stopped if the connection drops.
private final class GemmaDownload: NSObject, URLSessionDownloadDelegate, @unchecked Sendable {
  private let expected: Int
  private let progress: @Sendable (Double) -> Void
  private var continuation: CheckedContinuation<URL, any Error>?
  private var result: Result<URL, any Error>?
  private init(expected: Int, progress: @escaping @Sendable (Double) -> Void) {
    self.expected = expected
    self.progress = progress
  }

  static func run(_ request: URLRequest, expecting status: Int, progress: @escaping @Sendable (Double) -> Void) async throws -> URL {
    var resume: Data?
    for attempt in 0... {
      do {
        return try await once(request, resume: resume, status: status, progress: progress)
      } catch {
        resume = (error as? URLError)?.downloadTaskResumeData
        guard attempt < 5, resume != nil, !Task.isCancelled else { throw error }
        try await Task.sleep(for: .seconds(2))
      }
    }
    throw CancellationError()
  }
  private static func once(_ request: URLRequest, resume: Data?, status: Int, progress: @escaping @Sendable (Double) -> Void) async throws -> URL {
    let delegate = GemmaDownload(expected: status, progress: progress)
    let session = URLSession(configuration: .ephemeral, delegate: delegate, delegateQueue: nil)
    defer { session.finishTasksAndInvalidate() }
    let task = resume.map(session.downloadTask(withResumeData:)) ?? session.downloadTask(with: request)
    return try await withTaskCancellationHandler {
      try await withCheckedThrowingContinuation {
        delegate.continuation = $0
        task.resume()
      }
    } onCancel: { task.cancel() }
  }

  func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didWriteData: Int64, totalBytesWritten: Int64, totalBytesExpectedToWrite: Int64) {
    if totalBytesExpectedToWrite > 0 { progress(Double(totalBytesWritten) / Double(totalBytesExpectedToWrite)) }
  }
  func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
    let status = (downloadTask.response as? HTTPURLResponse)?.statusCode ?? 0
    // A resumed download answers 206 for the rest of the file.
    guard status == expected || status == 206 else {
      result = .failure(EngineFailure(message: "The server answered \(status)."))
      return
    }
    // The system deletes `location` when this returns.
    let kept = FileManager.default.temporaryDirectory.appending(path: "editr-gemma-" + UUID().uuidString)
    result = Result { try FileManager.default.moveItem(at: location, to: kept); return kept }
  }
  func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: (any Error)?) {
    if let error { continuation?.resume(throwing: error) } else {
      continuation?.resume(with: result ?? .failure(EngineFailure(message: "The download didn't finish.")))
    }
    continuation = nil
  }
}
