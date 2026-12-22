import Foundation
import Combine

/// AppKit reports UTF-16 positions. Never cut through a grapheme or reuse a
/// selection from another revision of a draft.
struct ComposerCursor: Equatable {
  let text: String
  let range: NSRange
  init(_ text: String = "", range: NSRange? = nil) {
    self.text = text
    self.range = range ?? NSRange(location: text.utf16.count, length: 0)
  }
  func parts(_ draft: String) -> (before: String, after: String)? {
    guard text == draft else { return (draft,"") }
    guard range.length == 0, range.location >= 0, range.location <= draft.utf16.count else { return nil }
    let split = String.Index(utf16Offset: range.location, in: draft)
    guard split == draft.endIndex || draft.indices.contains(split) else { return nil }
    return (String(draft[..<split]), String(draft[split...]))
  }
  func removingMention(_ names: [String]) -> (before: String, after: String)? {
    guard let (left, right) = parts(text) else { return nil }
    let space = left.hasSuffix(" ") ? " " : ""
    guard !space.isEmpty || right.isEmpty || right.first?.isWhitespace == true else { return nil }
    for name in names.sorted(by: { $0.count > $1.count }) {
      let token = "@" + name + space
      guard left.hasSuffix(token), !(right.hasPrefix("#") && right.dropFirst().first?.isNumber == true) else { continue }
      let prefix = left.dropLast(token.count)
      if prefix.isEmpty || prefix.last?.isWhitespace == true { return (String(prefix),right) }
    }
    return nil
  }
}

struct ChatCommand: Decodable, Sendable, Identifiable, Equatable {
  let name, ai, kind, description: String
  let tools: [String]
  var id: String { ai + "/" + name }
  struct Turn: Decodable, Sendable, Equatable {
    let prompt: String
    let skipped: [String]
    let plugin: Bool
  }
  private struct Request: Encodable {
    let name, ai, args: String
    let folders: [String]
  }
  func prepare(args: String, folders: [URL]) async throws -> Turn {
    let request = Request(name: name, ai: ai, args: args, folders: folders.map(ChatFolders.resolved))
    let data = try JSONEncoder().encode(request)
    return try await EditrEngineClient().run(["skills", "prepare", "--content-stdin"],
      input: String(decoding: data, as: UTF8.self), as: Turn.self)
  }
  static func loaded(_ output: String) -> Set<String>? {
    for line in output.split(separator: "\n") {
      guard let event = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any],
        event["type"] as? String == "system", event["subtype"] as? String == "init" else { continue }
      let commands = event["slash_commands"] as? [String]
      let skills = event["skills"] as? [String]
      if commands != nil || skills != nil { return Set((commands ?? []) + (skills ?? [])) }
    }
    return nil
  }
}

@MainActor final class CommandCatalog: ObservableObject {
  static let shared = CommandCatalog()
  @Published private var entries: [ChatCommand] = []
  @Published private var loaded: (Set<String>, Date)?
  @Published private(set) var failure = ""
  private var fetched = Date.distantPast
  private var request: Task<[ChatCommand], Error>?
  var commands: [ChatCommand] {
    guard let (names, date) = loaded, Date().timeIntervalSince(date) < 60 else { return entries }
    // Never turn an unknown runtime slash command into an executable skill.
    return entries.filter { $0.ai != "claude" || names.contains($0.name) }
  }
  func record(_ names: Set<String>) { loaded = (names, Date()) }
  func refresh(force: Bool = false) async {
    await ChatSnippets.shared.updatePlugins()
    guard force || Date().timeIntervalSince(fetched) >= 60 else { return }
    if request == nil {
      request = Task { try await EditrEngineClient().run(["skills", "list"], as: [ChatCommand].self) }
    }
    guard let request else { return }
    do {
      entries = try await request.value
      fetched = Date()
      failure = ""
    } catch {
      entries = []
      failure = "Couldn’t load commands."
    }
    self.request = nil
  }
}

struct ChatPlugin: Sendable, Decodable, Identifiable {
  struct Prompt: Sendable, Decodable { let name, text: String }
  struct Workflow: Sendable, Decodable { let name: String; let steps: [String] }
  struct Manifest: Sendable, Decodable {
    let id, name: String
    let snippets, skills, jobs: [Prompt]
    let workflows: [Workflow]
    let references: [Prompt]?
  }
  let manifest: Manifest
  let digest: String
  let enabled: Bool
  var id: String { manifest.id }

  struct Reference: Identifiable, Sendable, Equatable {
    let name, digest, text: String
    var id: String { digest + "/" + name }
  }
  var references: [Reference] {
    guard enabled else { return [] }
    return (manifest.references ?? []).map { Reference(name: id + ":" + $0.name, digest: digest, text: $0.text) }
  }
  var prompts: [ChatSnippet] {
    guard enabled else { return [] }
    func entry(_ prompt: Prompt, _ kind: String) -> ChatSnippet {
      let name = manifest.id + ":" + prompt.name
      let text = kind == "Skill" ? "Instructions from " + name + "\n" + prompt.text : prompt.text
      return ChatSnippet(name: name, text: text, source: manifest.name + " · " + kind,
        pluginKey: "plugin/" + digest + "/" + name)
    }
    return manifest.snippets.map { entry($0, "Snippet") } + manifest.skills.map { entry($0, "Skill") }
  }
}

struct ChatSnippet: Codable, Identifiable, Equatable {
  var id = UUID()
  var name = ""
  var text = ""
  var source: String?
  var pluginKey: String?
  var commandID: String { pluginKey ?? "snippet/" + id.uuidString }
  var variables: [String] {
    var keys: [String] = []
    for match in text.matches(of: /\{\{([^{}\n]+)\}\}/) {
      let key = String(match.1)
      if !keys.contains(key) { keys.append(key) }
    }
    return keys
  }
  func filled(_ values: [String: String]) -> String {
    text.replacing(/\{\{([^{}\n]+)\}\}/) { values[String($0.1)] ?? String($0.0) }
  }
}

@MainActor final class ChatSnippets: ObservableObject {
  static let shared = ChatSnippets()
  @Published private(set) var items: [ChatSnippet] = []
  @Published private(set) var errorText = ""
  @Published private(set) var plugins: [ChatPlugin] = []
  @Published private(set) var pluginError = ""
  @Published private(set) var changing = false
  private var loadedPlugins = false
  private var imported: [ChatSnippet] = []
  var references: [ChatPlugin.Reference] { plugins.flatMap(\.references) }
  var all: [ChatSnippet] { items + imported }

  func updatePlugins(_ command: String = "list", package: ChatPlugin? = nil, path: URL? = nil) async {
    guard !changing, command != "list" || !loadedPlugins else { return }
    changing = true
    defer { changing = false }
    var args = ["plugins", command]
    if let package { args += ["--id", package.id, "--digest", package.digest] }
    if let path { args += ["--path", path.path] }
    do {
      let result = try await EditrEngineClient().run(args, as: [ChatPlugin].self)
      imported = result.flatMap(\.prompts)
      plugins = result
      pluginError = ""
      loadedPlugins = true
    } catch {
      imported = []
      plugins = []
      loadedPlugins = false
      pluginError = error.localizedDescription
    }
  }
  private let file: URL
  private var readable = true
  init(file: URL = ChatFiles.folder.deletingLastPathComponent().appendingPathComponent("Snippets.json")) {
    self.file = file
    if FileManager.default.fileExists(atPath: file.path) {
      do { items = try JSONDecoder().decode([ChatSnippet].self, from: Data(contentsOf: file)) }
      catch { readable = false; errorText = "Couldn’t read your snippets. The file hasn’t been changed." }
    }
  }
  func save(_ item: ChatSnippet, delete: Bool = false) -> Bool {
    guard readable, item.pluginKey == nil else { return false }
    var next = items.filter { $0.id != item.id }
    if !delete {
      guard !item.name.isEmpty, item.name.count <= 64,
        item.name.allSatisfy({ $0.isLetter || $0.isNumber || "-_".contains($0) }),
        !next.contains(where: { $0.name.lowercased() == item.name.lowercased() }),
        !item.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
        item.text.utf8.count <= WavRRoom.messageLimit
      else { errorText = "Use a unique short name without spaces and up to 4096 bytes of text."; return false }
      next.append(item)
    }
    do {
      try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      try JSONEncoder().encode(next).write(to: file, options: [.atomic, .completeFileProtection])
      items = next
      errorText = ""
      return true
    } catch { errorText = error.localizedDescription; return false }
  }
}

extension WavRRoom {
  var mentionNames: [String] {
    members.map(\.name) + (onAir ? participants.filter { person in
      !members.contains { $0.id == person.id }
    }.map(\.name) : [])
  }

  /// Strip only exact leading member tokens. A slash in a sentence stays prose.
  func invocation(_ draft: String) -> (name: String, args: String, prefix: String)? {
    var rest = draft[...].drop(while: \.isWhitespace)
    let names = mentionNames.sorted { $0.count > $1.count }
    while rest.first == "@" {
      guard let name = names.first(where: {
        rest.lowercased().hasPrefix("@" + $0.lowercased() + " ") && Self.mentions(String(rest), $0)
      }) else { return nil }
      rest = rest.dropFirst(name.count + 1).drop(while: \.isWhitespace)
    }
    guard rest.first == "/" else { return nil }
    let token = rest.dropFirst().prefix(while: { !$0.isWhitespace })
    guard !token.isEmpty, !token.contains("/") else { return nil }
    return (String(token), String(rest[token.endIndex...].drop(while: \.isWhitespace)), String(draft[..<rest.startIndex]))
  }

  func targets(_ prefix: String) -> [Member] {
    prefix.contains("@") ? members.filter { Self.mentions(prefix, $0.name) } : members
  }
}
