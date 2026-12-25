import AppKit
import Foundation

/// The models in LM Studio on this Mac: which are downloaded and loaded, loading and unloading
/// them, moving one to the Trash, downloading one, and loading the owner's choice when EditR
/// opens. LM Studio's own API answers for the list, loading and unloading; downloads go through
/// its `lms` command, which reports progress.
@MainActor final class LocalModels: ObservableObject {
  static let shared = LocalModels()

  struct Model: Identifiable, Equatable, Sendable {
    /// LM Studio's key for it, as chat requests name it.
    let key: String
    let name: String
    let publisher: String
    let format: String
    let bytes: Int64
    let vision: Bool
    /// Loaded copies, by LM Studio's instance id.
    var loaded: [String]
    /// Its file or folder under LM Studio's models folder.
    var path: String?
    var id: String { key }
    var isLoaded: Bool { !loaded.isEmpty }
    var size: String { ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file) }
    /// Whether the model reads text alone, such as embedding models: never offered for chats.
    var isEmbedding: Bool { key.localizedCaseInsensitiveContains("embed") }
  }

  /// A model EditR recommends, with where to download it.
  struct Recommended: Sendable {
    let name: String
    let source: String
    let size: String
    var bytes: Int64 { DiskSpace.bytes(size) }
  }

  /// Where LM Studio stands, for saying what to do when its models aren't listed.
  enum Status: Equatable {
    /// LM Studio's lms command isn't on this Mac.
    case notInstalled
    /// Installed, but neither the app nor its server is running.
    case closed
    /// The app is open but its local server is off: its models silently vanish otherwise.
    case serverOff
    case running
  }

  @Published private(set) var models: [Model] = []
  /// Whether LM Studio's server answered the last time EditR asked.
  @Published private(set) var running = false
  /// Whether EditR has asked LM Studio yet, so "not running" isn't shown before it answers.
  @Published private(set) var checked = false
  @Published private(set) var busy: Set<String> = []
  /// Downloads in progress: source → fraction done, from 0 to 1.
  @Published private(set) var downloads: [String: Double] = [:]
  @Published var issue = ""
  /// Whether EditR is starting LM Studio's server.
  @Published private(set) var starting = false
  @Published private(set) var status = Status.closed

  static let api = URL(string: "http://127.0.0.1:1234/api/v1/")!
  static let startupKey = "modelsAtStartup"
  /// LM Studio's command, which it installs with the app.
  nonisolated static var command: URL { FileManager.default.homeDirectoryForCurrentUser.appending(path: ".lmstudio/bin/lms") }
  nonisolated static var folder: URL { FileManager.default.homeDirectoryForCurrentUser.appending(path: ".lmstudio/models") }

  /// The models loaded when EditR opens, by key.
  static var atStartup: [String] {
    get { UserDefaults.standard.stringArray(forKey: startupKey) ?? [] }
    set { UserDefaults.standard.set(newValue, forKey: startupKey) }
  }

  // MARK: Memory limits

  static let conserveKey = "localConserveMemory"
  static var conserving: Bool { UserDefaults.standard.object(forKey: conserveKey) as? Bool ?? true }
  private var reserved = false
  private let session = URLSession(configuration: .ephemeral)

  /// Serialize the inventory check, optional load and actual inference. Otherwise
  /// two simultaneous chat requests could both see an empty server and auto-load.
  private func reserve() async throws {
    while reserved { try await Task.sleep(for: .milliseconds(100)) }
    try Task.checkCancellation()
    reserved = true
  }

  /// Runs something that uses Gemma, which EditR loads itself, outside LM Studio. In one-model
  /// mode it waits its turn like any request, and never joins a model LM Studio has loaded.
  func makingRoom<T: Sendable>(_ body: @MainActor () async throws -> T) async throws -> T {
    guard Self.conserving else { return try await body() }
    try await reserve()
    defer { reserved = false }
    // With LM Studio closed or its server off, there is nothing to ask and nothing in the way.
    if let list = try? await inventory(), let other = list.models.first(where: { !$0.loaded_instances.isEmpty }) {
      Gemma.shared.unload()
      throw EngineFailure(message: "One-model mode is on, and LM Studio has \(other.key) loaded. Unload it in Settings › Models to use Gemma.")
    }
    return try await body()
  }

  struct Inventory: Decodable {
    struct Entry: Decodable {
      struct Instance: Decodable { let id: String }
      let key: String
      let size_bytes: UInt64?
      let loaded_instances: [Instance]
    }
    let models: [Entry]

    func needsLoad(_ key: String, available: UInt64) throws -> Bool {
      let loaded = models.flatMap { item in item.loaded_instances.map { (item.key, $0.id) } }
      if let only = loaded.first {
        guard loaded.count == 1, only.0 == key || only.1 == key else {
          throw EngineFailure(message: "One-model mode is on. Unload the other model in Settings › Models first.")
        }
        guard available >= 1 << 30 else {
          throw EngineFailure(message: "Memory is low. Free some RAM before continuing.")
        }
        return false
      }
      guard let size = models.first(where: { $0.key == key })?.size_bytes, size > 0 else {
        throw EngineFailure(message: "Couldn't confirm the installed size of \(key). Check LM Studio.")
      }
      // File size alone excludes vision activations, the KV cache and the model runtime.
      let reserve: UInt64 = 2 << 30
      guard available > reserve, available - reserve >= max(3 << 30, size) else {
        throw EngineFailure(message: "Too little free and inactive memory to load \(key) with room for inference. Close unused apps first.")
      }
      return true
    }
  }

  private func inventory() async throws -> Inventory {
    var request = URLRequest(url: Self.api.appending(path: "models"), cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 3)
    request.httpMethod = "GET"
    let (data, response) = try await session.data(for: request)
    guard (response as? HTTPURLResponse)?.statusCode == 200,
      let list = try? JSONDecoder().decode(Inventory.self, from: data) else {
      throw EngineFailure(message: "Couldn't check which models LM Studio has loaded. Check its local server.")
    }
    return list
  }

  private func prepare(_ key: String) async throws {
    // EditR loaded Gemma itself, so it can put it away; it never unloads one of LM Studio's.
    await Gemma.shared.unloadAndWait()
    let list = try await inventory()
    let before = Self.memory()
    guard try list.needsLoad(key, available: before.available) else { return }
    try Task.checkCancellation()
    let response = try await post("models/load", ["model": key], timeout: 300)
    let updated = try await inventory()
    let after = Self.memory()
    // Only undo our own cold load, and only when the server confirms the exact instance.
    if after.swapouts > before.swapouts || after.available < 1 << 30 {
      struct Loaded: Decodable { let instance_id: String }
      if let loaded = try? JSONDecoder().decode(Loaded.self, from: response),
        updated.models.contains(where: { $0.key == key && $0.loaded_instances.contains { $0.id == loaded.instance_id } }) {
        try await post("models/unload", ["instance_id": loaded.instance_id], timeout: 60)
      }
      throw EngineFailure(message: "Stopped before inference because memory ran low or macOS wrote to swap. Check Settings › Models before retrying.")
    }
    guard try !updated.needsLoad(key, available: after.available) else {
      throw EngineFailure(message: "LM Studio did not keep \(key) loaded.")
    }
  }

  /// Avoid counting purgeable and speculative pages twice.
  static func headroom() -> UInt64 { memory().available }

  private static func memory() -> (available: UInt64, swapouts: UInt64) {
    var stats = vm_statistics64()
    var count = mach_msg_type_number_t(MemoryLayout<vm_statistics64>.size / MemoryLayout<integer_t>.size)
    let status = withUnsafeMutablePointer(to: &stats) {
      $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { host_statistics64(mach_host_self(), HOST_VM_INFO64, $0, &count) }
    }
    guard status == KERN_SUCCESS else { return (0, 0) }
    return ((UInt64(stats.free_count) + UInt64(stats.inactive_count)) * UInt64(getpagesize()), stats.swapouts)
  }

  func completion(_ request: URLRequest, model key: String) async throws -> (Data, URLResponse) {
    guard Self.conserving else { return try await session.data(for: request) }
    try await reserve()
    defer { reserved = false }
    try await prepare(key)
    try Task.checkCancellation()
    return try await session.data(for: request)
  }

  // MARK: The list

  func refresh() async {
    struct List: Decodable {
      struct Item: Decodable {
        struct Instance: Decodable { let id: String }
        struct Capabilities: Decodable { let vision: Bool? }
        let key: String
        let display_name: String?
        let publisher: String?
        let format: String?
        let size_bytes: Int64?
        let type: String?
        let capabilities: Capabilities?
        let loaded_instances: [Instance]?
      }
      let models: [Item]
    }
    var request = URLRequest(url: Self.api.appending(path: "models"))
    request.timeoutInterval = 3
    defer { checked = true }
    guard let (data, _) = try? await URLSession.shared.data(for: request), let list = try? JSONDecoder().decode(List.self, from: data) else {
      running = false
      models = []
      status = Self.status(running: false, installed: FileManager.default.isExecutableFile(atPath: Self.command.path), appOpen: Self.appOpen)
      return
    }
    running = true
    status = .running
    let paths = await Self.paths()
    models = list.models.filter { $0.type != "embedding" }.map {
      Model(
        key: $0.key, name: $0.display_name ?? $0.key, publisher: $0.publisher ?? "", format: ($0.format ?? "").uppercased(),
        bytes: $0.size_bytes ?? 0, vision: $0.capabilities?.vision ?? false, loaded: ($0.loaded_instances ?? []).map(\.id), path: paths[$0.key])
    }.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
  }

  /// LM Studio's state from what EditR can see: whether its server answered, its command is
  /// installed and the app is open.
  nonisolated static func status(running: Bool, installed: Bool, appOpen: Bool) -> Status {
    if running { return .running }
    if appOpen { return .serverOff }
    return installed ? .closed : .notInstalled
  }
  static var appOpen: Bool {
    NSWorkspace.shared.runningApplications.contains {
      $0.bundleIdentifier == "ai.elementlabs.lmstudio" || $0.localizedName == "LM Studio"
    }
  }
  /// What to tell the owner when LM Studio's models can't be listed.
  static func explanation(_ status: Status) -> String {
    switch status {
    case .notInstalled: "LM Studio isn't installed. Install it from lmstudio.ai to use models on this Mac."
    case .closed: "LM Studio isn't running. Start its server to use its models."
    case .serverOff: "LM Studio is open but its server is off, so its models can't be used."
    case .running: ""
    }
  }

  /// Turns on LM Studio's local server with `lms server start`, which starts LM Studio's
  /// service if it isn't running.
  func startServer() async {
    guard !starting else { return }
    guard FileManager.default.isExecutableFile(atPath: Self.command.path) else {
      issue = "Open LM Studio once, so its lms command is installed, then try again."
      return
    }
    starting = true
    defer { starting = false }
    _ = try? await Self.run(["server", "start"])
    // The server takes a moment to answer after the command returns.
    for _ in 0..<10 {
      await refresh()
      if running { issue = ""; return }
      try? await Task.sleep(for: .milliseconds(500))
    }
    issue = "LM Studio's server didn't start. Open LM Studio and turn it on in its Developer tab."
  }

  /// Each model's file or folder, from `lms ls --json`.
  nonisolated static func paths() async -> [String: String] {
    struct Entry: Decodable {
      let modelKey: String
      let path: String
    }
    guard let data = try? await run(["ls", "--json"]), let entries = try? JSONDecoder().decode([Entry].self, from: data) else { return [:] }
    return Dictionary(entries.map { ($0.modelKey, $0.path) }, uniquingKeysWith: { a, _ in a })
  }

  func model(_ key: String) -> Model? { models.first { $0.key == key } }

  // MARK: Loading

  func load(_ key: String) async {
    guard !busy.contains(key) else { return }
    busy.insert(key)
    defer { busy.remove(key) }
    do {
      if Self.conserving {
        try await reserve()
        defer { reserved = false }
        try await prepare(key)
      } else {
        try await post("models/load", ["model": key], timeout: 300)
      }
      issue = ""
    } catch {
      issue = "Couldn't load \(model(key)?.name ?? key): \(error.localizedDescription)"
    }
    await refresh()
  }

  func unload(_ key: String) async {
    guard let model = model(key), !busy.contains(key) else { return }
    busy.insert(key)
    defer { busy.remove(key) }
    do {
      for instance in model.loaded { try await post("models/unload", ["instance_id": instance], timeout: 60) }
      issue = ""
    } catch {
      issue = "Couldn't unload \(model.name): \(error.localizedDescription)"
    }
    await refresh()
  }

  /// Loads a model unless it already is: before Computer Use or a chat needs it, so the first
  /// step doesn't wait.
  func ensureLoaded(_ key: String) async {
    guard !Self.conserving else { return }
    if key == Gemma.key {
      guard Gemma.Loading.saved == .auto else { return }
      try? await Gemma.shared.load()
      return
    }
    if models.isEmpty { await refresh() }
    guard let model = model(key), !model.isLoaded else { return }
    await load(key)
  }

  /// Loads the models chosen for when EditR opens.
  func loadAtStartup() async {
    let keys = Self.atStartup
    guard !keys.isEmpty, !Self.conserving else { return }
    await refresh()
    for key in keys where model(key)?.isLoaded == false { await load(key) }
  }

  // MARK: Deleting

  /// What deleting moves to the Trash: the model's own folder under LM Studio's models folder.
  nonisolated static func trashable(_ path: String?) -> URL? {
    guard let path, !path.isEmpty, !path.contains("..") else { return nil }
    let parts = path.split(separator: "/")
    guard parts.count >= 2 else { return nil }
    // "publisher/Folder" or "publisher/Folder/file.gguf": the Folder goes, never the publisher.
    let url = folder.appending(path: parts[0...1].joined(separator: "/"))
    return FileManager.default.fileExists(atPath: url.path) ? url : nil
  }

  /// Unloads a model and moves its folder to the Trash, where it can be put back.
  func delete(_ key: String) async {
    guard let model = model(key) else { return }
    guard let url = Self.trashable(model.path) else {
      issue = "EditR couldn't find \(model.name)'s folder. Delete it in LM Studio's My Models."
      return
    }
    if model.isLoaded { await unload(key) }
    do {
      try FileManager.default.trashItem(at: url, resultingItemURL: nil)
      Self.atStartup.removeAll { $0 == key }
      issue = ""
    } catch {
      issue = "Couldn't move \(model.name) to the Trash: \(error.localizedDescription)"
    }
    await refresh()
  }

  // MARK: Downloading

  /// Downloads a model with LM Studio, from its Hugging Face address.
  func download(_ source: String, name: String = "This model", bytes: Int64 = 0) async {
    guard downloads[source] == nil else { return }
    guard FileManager.default.isExecutableFile(atPath: Self.command.path) else {
      issue = "Open LM Studio once, so its lms command is installed, then try again."
      return
    }
    if let shortfall = DiskSpace.shortfall(name, bytes: bytes, at: Self.folder) {
      issue = shortfall
      return
    }
    downloads[source] = 0
    defer { downloads[source] = nil }
    let process = Process()
    process.executableURL = Self.command
    process.arguments = ["get", source, "--yes"]
    let pipe = Pipe()
    process.standardOutput = pipe
    process.standardError = pipe
    do {
      try process.run()
    } catch {
      issue = "Couldn't start the download: \(error.localizedDescription)"
      return
    }
    let output = pipe.fileHandleForReading
    var tail = ""
    for await chunk in Self.chunks(output) {
      tail = String((tail + chunk).suffix(400))
      if let percent = Self.percent(in: chunk) { downloads[source] = percent / 100 }
    }
    process.waitUntilExit()
    if process.terminationStatus == 0 {
      issue = ""
    } else {
      let last = tail.split(whereSeparator: \.isNewline).last.map(String.init) ?? ""
      issue = "The download didn't finish. " + Self.clean(last)
    }
    await refresh()
  }

  /// The last percentage in `lms get`'s progress, such as "99.57% | 642.10 MB / 644.85 MB".
  nonisolated static func percent(in text: String) -> Double? {
    text.matches(of: /(\d{1,3}(?:\.\d+)?)%/).last.flatMap { Double($0.1) }.map { min(max($0, 0), 100) }
  }
  nonisolated static func clean(_ line: String) -> String {
    line.replacing(/\u{1B}\[[0-9;?]*[A-Za-z]/, with: "").trimmingCharacters(in: .whitespacesAndNewlines)
  }

  nonisolated private static func chunks(_ handle: FileHandle) -> AsyncStream<String> {
    AsyncStream { continuation in
      handle.readabilityHandler = { handle in
        let data = handle.availableData
        if data.isEmpty {
          handle.readabilityHandler = nil
          continuation.finish()
        } else {
          continuation.yield(String(decoding: data, as: UTF8.self))
        }
      }
    }
  }

  // MARK: Talking to LM Studio

  @discardableResult private func post(_ path: String, _ body: [String: String], timeout: TimeInterval) async throws -> Data {
    var request = URLRequest(url: Self.api.appending(path: path))
    request.httpMethod = "POST"
    request.timeoutInterval = timeout
    request.setValue("application/json", forHTTPHeaderField: "Content-Type")
    request.httpBody = try JSONEncoder().encode(body)
    let (data, response) = try await URLSession.shared.data(for: request)
    guard (response as? HTTPURLResponse)?.statusCode == 200 else {
      struct Failure: Decodable {
        struct Detail: Decodable { let message: String }
        let error: Detail
      }
      throw EngineFailure(message: (try? JSONDecoder().decode(Failure.self, from: data))?.error.message ?? "LM Studio didn't answer.")
    }
    return data
  }

  nonisolated private static func run(_ arguments: [String]) async throws -> Data {
    try await Task.detached {
      let process = Process()
      process.executableURL = command
      process.arguments = arguments
      let pipe = Pipe()
      process.standardOutput = pipe
      process.standardError = FileHandle.nullDevice
      try process.run()
      let data = pipe.fileHandleForReading.readDataToEndOfFile()
      process.waitUntilExit()
      return data
    }.value
  }
}
