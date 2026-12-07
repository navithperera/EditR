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
      return
    }
    running = true
    let paths = await Self.paths()
    models = list.models.filter { $0.type != "embedding" }.map {
      Model(
        key: $0.key, name: $0.display_name ?? $0.key, publisher: $0.publisher ?? "", format: ($0.format ?? "").uppercased(),
        bytes: $0.size_bytes ?? 0, vision: $0.capabilities?.vision ?? false, loaded: ($0.loaded_instances ?? []).map(\.id), path: paths[$0.key])
    }.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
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
      try await post("models/load", ["model": key], timeout: 300)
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
    if models.isEmpty { await refresh() }
    guard let model = model(key), !model.isLoaded else { return }
    await load(key)
  }

  /// Loads the models chosen for when EditR opens.
  func loadAtStartup() async {
    let keys = Self.atStartup
    guard !keys.isEmpty else { return }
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
  func download(_ source: String) async {
    guard downloads[source] == nil else { return }
    guard FileManager.default.isExecutableFile(atPath: Self.command.path) else {
      issue = "Open LM Studio once, so its lms command is installed, then try again."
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

  private func post(_ path: String, _ body: [String: String], timeout: TimeInterval) async throws {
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
