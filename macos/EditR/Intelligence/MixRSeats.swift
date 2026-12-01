import Foundation
import FoundationModels
import SwiftUI

/// A council member as the owner sets it up: which AI, model and effort, and whether it takes part.
struct MixRMember: Codable, Identifiable, Equatable, Sendable {
  enum Engine: String, Codable, Sendable { case claude, codex, gemini, apple, lmStudio }
  var engine: Engine
  /// Empty means the AI's own default.
  var model = ""
  var effort = ""
  var enabled = true
  /// nil for the first seat of an AI; 2, 3… for the extra copies the owner adds. The council
  /// tells members apart by name, so each copy gets its own id and a "#2"-style name.
  var copy: Int?
  /// Lets Claude Code, Codex or Gemini search the web. nil (off) in rosters saved before.
  var search: Bool?
  var searches: Bool { search == true }
  /// Whether this AI can search the web when asked: the command-line AIs can.
  var canSearch: Bool { engine == .claude || engine == .codex || engine == .gemini }
  var id: String { (engine == .lmStudio ? "lmstudio:" + model : engine.rawValue) + (copy.map { "#\($0)" } ?? "") }
  var name: String { baseName + (copy.map { " #\($0)" } ?? "") }
  /// The AI's name without the copy number.
  var baseName: String {
    switch engine {
    case .claude: model.isEmpty ? "Claude" : "Claude " + model.capitalized
    case .codex: model.isEmpty ? "Codex" : MixRCatalog.codexName(model)
    case .gemini: model.isEmpty ? "Gemini" : MixRCatalog.geminiName(model)
    case .apple: "Apple Intelligence"
    case .lmStudio: String(model.split(separator: "/").last ?? Substring(model)).prefix(28).description
    }
  }
  var avatarName: String {
    switch engine {
    case .claude: "Claude"
    case .codex: "Codex"
    case .gemini: "Gemini"
    case .apple: "Apple Intelligence"
    case .lmStudio: name
    }
  }
}

/// What council members may do in a folder the owner points MixR at. Folders aren't offered
/// yet; when they are, members start read-only, and edits come back as changes to approve.
enum MixRFolderAccess: String, Codable, Sendable {
  case none, readOnly, editWithApproval
  /// Claude Code's tool list for each level. Edits are proposed, never written directly.
  var claudeTools: String {
    switch self {
    case .none: ""
    case .readOnly, .editWithApproval: "Read,Glob,Grep"
    }
  }
  /// Codex's sandbox for each level.
  var codexSandbox: String { "read-only" }
}

/// The models and effort levels each kind of member offers.
enum MixRCatalog {
  static let claudeModels = [("", "Default"), ("fable", "Fable"), ("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")]
  static let claudeEfforts = ["low", "medium", "high", "xhigh", "max"]
  /// Codex's list, read from Codex itself when MixR opens.
  nonisolated(unsafe) static var codexModels: [(slug: String, name: String, efforts: [String])] = []
  static func codexName(_ slug: String) -> String {
    codexModels.first { $0.slug == slug }?.name ?? slug
  }
  /// Gemini's models through Antigravity, read from `agy` when MixR opens.
  nonisolated(unsafe) static var geminiModels: [(slug: String, name: String, efforts: [String])] = []
  static func geminiName(_ slug: String) -> String {
    geminiModels.first { $0.slug == slug }?.name
      // Until Antigravity's list loads: "gemini-4-hydrogen" reads as "Gemini 4 Hydrogen".
      ?? slug.split(separator: "-").map { $0.prefix(1).uppercased() + $0.dropFirst() }.joined(separator: " ")
  }
  static func efforts(for member: MixRMember) -> [String] {
    switch member.engine {
    case .claude: claudeEfforts
    case .codex: codexModels.first { $0.slug == member.model }?.efforts ?? ["low", "medium", "high", "xhigh", "max"]
    case .gemini:
      (geminiModels.first { $0.slug == member.model } ?? geminiModels.first)?.efforts.nilIfEmpty
        ?? ["low", "medium", "high", "xhigh", "max"]
    case .apple, .lmStudio: []
    }
  }
  /// The model Codex uses by default, from its own settings.
  static func codexDefaultModel() -> String {
    let path = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".codex/config.toml")
    guard let text = try? String(contentsOf: path, encoding: .utf8) else { return "" }
    for line in text.split(separator: "\n") where line.hasPrefix("model") && !line.hasPrefix("model_") {
      let value = line.split(separator: "=", maxSplits: 1).last?.trimmingCharacters(in: .whitespaces) ?? ""
      return value.trimmingCharacters(in: CharacterSet(charactersIn: "\""))
    }
    return ""
  }
}

/// Claude Code, Codex or Gemini, run by EditR with the member's model and effort.
struct CommandSeat: MixRSeat {
  let name: String
  let tool: AICommand.Tool
  let model: String
  let effort: String
  var webSearch = false
  func reply(_ prompt: String) async throws -> String {
    try await AICommand.ask(tool, prompt, model: model, effort: effort, webSearch: webSearch, seconds: 600)
  }
}
/// Apple Intelligence on this Mac. Its context window is small, so long prompts are shortened.
struct AppleSeat: MixRSeat {
  var name = "Apple Intelligence"
  func reply(_ prompt: String) async throws -> String {
    guard case .available = SystemLanguageModel.default.availability else {
      throw AICommand.Failure("Apple Intelligence isn't available on this Mac.")
    }
    let text = prompt.count > 9000 ? String(prompt.prefix(4000)) + "\n…\n" + String(prompt.suffix(4500)) : prompt
    let session = LanguageModelSession(instructions: "You are a careful, concise assistant working in a council of AIs.")
    return try await session.respond(to: text).content
  }
}
/// A model served by LM Studio on this Mac.
struct LMStudioSeat: MixRSeat {
  let name: String
  let model: String
  func reply(_ prompt: String) async throws -> String {
    try await LMStudio.chat(model: model, system: "You are a careful, concise assistant working in a council of AIs.", user: prompt)
  }
}

/// MixR's shared setup: the member list, budget and leadership settings, and the AIs on this
/// Mac. Every MixR chat, DreamR and Reorganize use it; each chat is a `MixRConversation`.
@MainActor final class MixRSession: ObservableObject {
  typealias Message = MixRConversation.Message
  @Published var roster: [MixRMember] = [] { didSet { save(roster, "mixrRoster") } }
  @Published var budget = MixRBudget() { didSet { save(budget, "mixrBudget") } }
  @Published var leadership = MixRLeadership() { didSet { save(leadership, "mixrLeadership") } }
  @Published private(set) var tools: [AICommand.Tool] = []
  @Published private(set) var lmModels: [String] = []
  private var loaded = false

  private func save<T: Encodable>(_ value: T, _ key: String) {
    if let data = try? JSONEncoder().encode(value) { UserDefaults.standard.set(data, forKey: key) }
  }
  private func restore<T: Decodable>(_ key: String, as: T.Type) -> T? {
    UserDefaults.standard.data(forKey: key).flatMap { try? JSONDecoder().decode(T.self, from: $0) }
  }

  /// Find the AIs on this Mac and build the member list the first time.
  func load() async {
    if !loaded {
      loaded = true
      budget = restore("mixrBudget", as: MixRBudget.self) ?? MixRBudget()
      leadership = restore("mixrLeadership", as: MixRLeadership.self) ?? MixRLeadership()
      roster = restore("mixrRoster", as: [MixRMember].self) ?? []
    }
    tools = await Task.detached { AICommand.installed() }.value
    if let codex = tools.first(where: { $0.kind == .codex }) {
      MixRCatalog.codexModels = await AICommand.codexModels(codex)
    }
    if let gemini = tools.first(where: { $0.kind == .gemini }) {
      MixRCatalog.geminiModels = await AICommand.geminiModels(gemini)
    }
    lmModels = await LMStudio.models()
    if roster.isEmpty {
      // A starting leader order, strongest first. Reorder it to match the benchmarks you trust.
      var start: [MixRMember] = []
      if tools.contains(where: { $0.kind == .claude }) {
        start.append(MixRMember(engine: .claude, model: "opus", effort: "high"))
      }
      if tools.contains(where: { $0.kind == .codex }) {
        start.append(MixRMember(engine: .codex, model: MixRCatalog.codexDefaultModel(), effort: "high"))
      }
      if tools.contains(where: { $0.kind == .gemini }) { start.append(Self.newGemini()) }
      start += lmModels.prefix(2).map { MixRMember(engine: .lmStudio, model: $0, enabled: false) }
      start.append(MixRMember(engine: .apple))
      roster = start
    } else if tools.contains(where: { $0.kind == .gemini }), !roster.contains(where: { $0.engine == .gemini }) {
      // Gemini was installed, or MixR learned to run it, after the member list was made:
      // add it after the other command-line AIs, where it would have started.
      let after = roster.lastIndex { $0.engine == .claude || $0.engine == .codex }.map { $0 + 1 } ?? 0
      roster.insert(Self.newGemini(), at: after)
    }
  }
  /// Gemini's default seat: the first model Antigravity lists, at high effort.
  static func newGemini() -> MixRMember {
    MixRMember(engine: .gemini, model: MixRCatalog.geminiModels.first?.slug ?? "", effort: "high")
  }

  /// The seats for the members that are on, in leader order.
  func seats() -> [any MixRSeat] {
    roster.filter(\.enabled).compactMap(seat(for:))
  }
  /// The seat that runs one member, if its AI is on this Mac.
  func seat(for m: MixRMember) -> (any MixRSeat)? {
    switch m.engine {
    case .claude, .codex, .gemini:
      let kind: AICommand.Kind = m.engine == .claude ? .claude : m.engine == .codex ? .codex : .gemini
      guard let tool = tools.first(where: { $0.kind == kind }) else { return nil }
      return CommandSeat(name: m.name, tool: tool, model: m.model, effort: m.effort, webSearch: m.searches)
    case .apple: return AppleSeat(name: m.name)
    case .lmStudio: return LMStudioSeat(name: m.name, model: m.model)
    }
  }

  /// Add another seat for the same AI right after it, with the next free copy number.
  func duplicate(_ member: MixRMember) {
    guard let i = roster.firstIndex(where: { $0.id == member.id }) else { return }
    roster.insert(Self.copy(of: member, in: roster), at: i + 1)
  }
  /// A new copy of a member, numbered after every seat of the same AI already in the roster.
  static func copy(of member: MixRMember, in roster: [MixRMember]) -> MixRMember {
    var twin = member
    twin.copy = (roster.filter { $0.engine == member.engine }.map { $0.copy ?? 1 }.max() ?? 1) + 1
    twin.enabled = true
    return twin
  }
  /// Remove an extra copy. First seats stay, so the AI can still be turned back on.
  func remove(_ member: MixRMember) {
    guard member.copy != nil else { return }
    roster.removeAll { $0.id == member.id }
  }

}

/// One MixR chat: its questions and answers, the council at work, and the WavR room its
/// discussion is posted in. Several can run at once; they share `MixRSession`'s setup.
@MainActor final class MixRConversation: ObservableObject {
  struct Message: Identifiable {
    enum Role { case owner, mixr }
    let id = UUID()
    let role: Role
    let text: String
    var outcome: MixROutcome?
  }
  @Published private(set) var messages: [Message] = []
  @Published private(set) var running = false
  /// What the council is doing on the current question.
  @Published private(set) var live: [MixREvent] = []
  @Published private(set) var started: Date?
  let setup: MixRSession
  /// Where the council's discussion is posted.
  let room: WavRRoom
  private var task: Task<Void, Never>?
  init(setup: MixRSession, room: WavRRoom) {
    self.setup = setup
    self.room = room
  }
  /// The first question, as the chat's title.
  var title: String {
    messages.first { $0.role == .owner }.map { String($0.text.prefix(60)) } ?? "New MixR chat"
  }

  /// Ask the council. WavR goes on air so the discussion can be followed there.
  func ask(_ question: String) {
    let text = question.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !text.isEmpty, !running else { return }
    let room = self.room
    if !room.live { room.start() }
    let context = messages.suffix(6).map { ($0.role == .owner ? "User: " : "MixR: ") + $0.text.prefix(1500) }
      .joined(separator: "\n\n")
    messages.append(Message(role: .owner, text: text))
    room.councilPost(sender: WavRRoom.ownerName, message: "MixR question: " + text, owner: true)
    running = true
    live = []
    started = .now
    let council = MixRCouncil(
      seats: setup.seats(), budget: setup.budget, leadership: setup.leadership,
      onEvent: { [weak self] event in
        self?.live.append(event)
        let sender = event.role == .system ? "MixR" : event.speaker + " · MixR"
        room.councilPost(sender: sender, message: event.text)
      })
    task = Task {
      let outcome = await council.run(question: text, context: context)
      if Task.isCancelled { return }
      messages.append(Message(role: .mixr, text: outcome.answer, outcome: outcome))
      room.councilPost(sender: "MixR", message: outcome.answer)
      running = false
      started = nil
    }
  }
  func stop() {
    task?.cancel()
    task = nil
    if running {
      messages.append(Message(role: .mixr, text: "Stopped. The council's work so far is in its discussion."))
    }
    running = false
    started = nil
  }
  func clear() {
    stop()
    messages = []
    live = []
  }
}

extension Array {
  /// nil for an empty array, so `??` can supply a fallback.
  var nilIfEmpty: Self? { isEmpty ? nil : self }
}
