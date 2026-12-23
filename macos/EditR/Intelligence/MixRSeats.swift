import Foundation
import FoundationModels
import SwiftUI

/// A council member as the owner sets it up: which AI, model and effort, and whether it takes part.
struct MixRMember: Codable, Identifiable, Equatable, Sendable {
  enum Engine: String, Codable, Sendable {
    case claude, codex, gemini, apple, lmStudio
    /// The AI app it runs, which has a plan's limits; nil for models on this Mac.
    var command: AICommand.Kind? {
      switch self {
      case .claude: .claude
      case .codex: .codex
      case .gemini: .gemini
      case .apple, .lmStudio: nil
      }
    }
  }
  var engine: Engine
  /// Empty means the AI's own default.
  var model = ""
  var effort = ""
  var enabled = true
  /// nil for the first seat of an AI; 2, 3… for the extra copies the owner adds. The council
  /// tells members apart by name, so each copy gets its own id and a "#2"-style name.
  var copy: Int?
  /// Lets Claude Code, Codex or Gemini search the web. nil until the owner sets it, which
  /// follows the default in Settings › Chats.
  var search: Bool?
  var searches: Bool { search ?? (canSearch && Self.searchesByDefault) }
  /// Whether AIs EditR runs search the web unless set otherwise: on unless turned off in Settings.
  static var searchesByDefault: Bool { UserDefaults.standard.object(forKey: "aiWebSearchDefault") as? Bool ?? true }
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

/// The models and effort levels each kind of member offers.
enum MixRCatalog {
  /// Claude Code's main models, named as its own picker names them. Each is chosen by its
  /// family, such as "opus", so a choice follows Claude Code to the next version.
  static var claudeModels: [(String, String)] {
    if let main = ClaudeCatalog.shared?.main, !main.isEmpty { return [("", "Default")] + main.map { ($0.slug, $0.name) } }
    return [("", "Default")] + ClaudeVersions.families.map { ($0, ClaudeVersions.title($0)) }
  }
  static let claudeEfforts = ["low", "medium", "high", "xhigh", "max"]
  /// Claude's models before the newest of each, for a More Models menu.
  static var claudeOlderModels: [(String, String)] {
    if let overflow = ClaudeCatalog.shared?.overflow { return overflow.map { ($0.slug, $0.name) } }
    return ClaudeVersions.older.map { ($0, ClaudeVersions.idTitle($0)) }
  }
  /// What Claude Code notes beside a model, such as "Requires usage credits".
  static func claudeNote(_ slug: String) -> String? {
    ClaudeCatalog.shared?.all.first { $0.slug == slug }?.note
  }
  /// Codex's list, read from Codex itself when MixR opens: the newest of each line here, the
  /// rest in `codexOlderModels` for a More Models menu.
  nonisolated(unsafe) static var codexModels: [(slug: String, name: String, efforts: [String])] = []
  nonisolated(unsafe) static var codexOlderModels: [(slug: String, name: String, efforts: [String])] = []
  static func codexName(_ slug: String) -> String {
    (codexModels + codexOlderModels).first { $0.slug == slug }?.name ?? codexTitle(slug)
  }
  /// A Codex model's name written one way, "GPT-6.3-Astra", whether from Codex's list, which
  /// has "GPT-6.1 Terra" among hyphenated names, or from its id before that list has loaded.
  nonisolated static func codexTitle(_ slug: String, listed: String? = nil) -> String {
    if let listed, listed.replacingOccurrences(of: " ", with: "-").lowercased() != slug.lowercased() { return listed }
    let words = slug.split(separator: "-")
    guard words.first?.lowercased() == "gpt" else { return listed ?? slug }
    return (["GPT"] + words.dropFirst().map { $0.prefix(1).uppercased() + $0.dropFirst() }).joined(separator: "-")
  }
  /// Splits models into the newest of each line and the older ones, keeping their order. A line
  /// is the slug without its version: gpt-6.2-sol and gpt-6.1-sol are both gpt-*-sol.
  nonisolated static func newestFirst<M>(_ models: [M], slug: (M) -> String) -> (newest: [M], older: [M]) {
    func parts(_ slug: String) -> (line: String, version: String) {
      let tokens = slug.split(separator: "-").map(String.init)
      let isVersion = { (t: String) in t.first?.isNumber == true && t.allSatisfy { $0.isNumber || $0 == "." } }
      return (tokens.map { isVersion($0) ? "*" : $0 }.joined(separator: "-"), tokens.first(where: isVersion) ?? "")
    }
    var best: [String: String] = [:]
    for model in models {
      let p = parts(slug(model))
      if best[p.line] == nil || ClaudeVersions.newer(p.version, than: best[p.line]) { best[p.line] = p.version }
    }
    var newest: [M] = [], older: [M] = [], kept = Set<String>()
    for model in models {
      let p = parts(slug(model))
      if p.version == best[p.line], kept.insert(p.line).inserted { newest.append(model) } else { older.append(model) }
    }
    return (newest, older)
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
    case .claude: ClaudeCatalog.shared?.all.first { $0.slug == member.model }?.efforts.nilIfEmpty ?? claudeEfforts
    case .codex: (codexModels + codexOlderModels).first { $0.slug == member.model }?.efforts ?? ["low", "medium", "high", "xhigh", "max"]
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
/// Mac. DreamR and Reorganize use its members; new chats start with the ones that are on; each
/// chat's Council mode is a `MixRConversation`.
@MainActor final class MixRSession: ObservableObject {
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
    if !ModelRouting.shared.offline, let codex = tools.first(where: { $0.kind == .codex }) {
      let split = MixRCatalog.newestFirst(await AICommand.codexModels(codex), slug: \.slug)
      MixRCatalog.codexModels = split.newest
      MixRCatalog.codexOlderModels = split.older
    }
    if !ModelRouting.shared.offline, let gemini = tools.first(where: { $0.kind == .gemini }) {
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
    // Solo's effort slider follows the AIs found, until the owner sets its stops.
    ChatLevels.shared.ensureDefaults(tools: tools)
  }
  /// Gemini's default seat: the first model Antigravity lists, at high effort.
  static func newGemini() -> MixRMember {
    MixRMember(engine: .gemini, model: MixRCatalog.geminiModels.first?.slug ?? "", effort: "high")
  }

  /// The seats for the members that are on, in leader order.
  func seats() -> [any MixRSeat] {
    let available = roster.filter(\.enabled).compactMap(seat(for:))
    if available.isEmpty, ModelRouting.shared.offline, SystemLanguageModel.default.isAvailable {
      return [AppleSeat()]
    }
    return available
  }
  /// The seat for an AI EditR runs in a chat, so a chat's AIs can sit as its council.
  func seat(for m: WavRRoom.Member) -> (any MixRSeat)? {
    switch m.engine {
    case .command(let kind, let model, let effort, let search):
      guard !ModelRouting.shared.offline, let tool = tools.first(where: { $0.kind == kind }) else { return nil }
      return CommandSeat(name: m.name, tool: tool, model: model, effort: effort, webSearch: search)
    case .apple: return AppleSeat(name: m.name)
    case .lmStudio(let model): return LMStudioSeat(name: m.name, model: model)
    }
  }
  /// The seat that runs one member, if its AI is on this Mac.
  func seat(for m: MixRMember) -> (any MixRSeat)? {
    switch m.engine {
    case .claude, .codex, .gemini:
      let kind: AICommand.Kind = m.engine == .claude ? .claude : m.engine == .codex ? .codex : .gemini
      guard !ModelRouting.shared.offline, let tool = tools.first(where: { $0.kind == kind }) else { return nil }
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

  /// The most seats one AI can have in the council.
  static let maxSeats = 6
  /// Whether two members are seats of the same AI: the same app, or the same LM Studio model.
  static func sameAI(_ a: MixRMember, _ b: MixRMember) -> Bool {
    a.engine == b.engine && (a.engine != .lmStudio || a.model == b.model)
  }
  /// How many seats this member's AI has, copies included.
  func seatCount(_ member: MixRMember) -> Int { roster.filter { Self.sameAI($0, member) }.count }
  /// Give an AI this many seats: copies of this member join after the AI's last seat, or the
  /// newest copies leave. Its first seat always stays.
  func setSeats(_ member: MixRMember, _ count: Int) {
    roster = Self.seated(roster, member, count)
  }
  static func seated(_ roster: [MixRMember], _ member: MixRMember, _ count: Int) -> [MixRMember] {
    var roster = roster
    let count = min(max(count, 1), maxSeats)
    while roster.filter({ sameAI($0, member) }).count < count,
      let last = roster.lastIndex(where: { sameAI($0, member) })
    {
      roster.insert(copy(of: roster.first { $0.id == member.id } ?? member, in: roster), at: last + 1)
    }
    while roster.filter({ sameAI($0, member) }).count > count,
      let newest = roster.indices.filter({ sameAI(roster[$0], member) && roster[$0].copy != nil })
        .max(by: { roster[$0].copy! < roster[$1].copy! })
    {
      roster.remove(at: newest)
    }
    return roster
  }

}

/// A chat's Council mode: the chat's AIs EditR runs work out each question together and answer
/// as one, posted in the chat as MixR. The first of them leads; budget and leadership come from
/// `MixRSession`. Several chats' councils can work at once.
@MainActor final class MixRConversation: ObservableObject {
  /// Council mode is on: the owner's messages go to the council instead of each AI in turn.
  @Published var on = false
  @Published var debating = false
  @Published var debateRounds = 2
  @Published var judge = ""
  @Published private(set) var running = false
  /// What the council is doing on the current question.
  @Published private(set) var live: [MixREvent] = []
  @Published private(set) var started: Date?
  /// How the council reached each answer, by the answer's post in the chat. Kept while the chat
  /// is open; saved chats keep the answers only.
  @Published private(set) var outcomes: [Int: MixROutcome] = [:]
  let setup: MixRSession
  /// The chat the council answers in.
  let room: WavRRoom
  private var task: Task<Void, Never>?
  init(setup: MixRSession, room: WavRRoom) {
    self.setup = setup
    self.room = room
  }

  /// Ask the council. The question and the answer are posted in the chat; the AIs in it don't
  /// also answer one by one.
  /// The council reads attached files as text: documents' and text files' contents go with the
  /// question, and pictures are named, since not every member can look at them.
  func ask(_ question: String, files: [ChatAttachment] = [], original: String? = nil) {
    let text = question.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !text.isEmpty || !files.isEmpty, !running else { return }
    let room = self.room
    if !room.live { room.newChat(members: [], saveHistory: true, solo: false) }
    // The chat so far, as the council's context: Group replies, invited AIs and earlier answers.
    let context = room.posts.suffix(12).map { "\($0.sender): \($0.message.prefix(1500))" + WavRRoom.fileNote($0) }
      .joined(separator: "\n\n")
    let earlier = room.posts.last { $0.kind == .owner }?.message ?? ""
    room.councilPost(sender: WavRRoom.ownerName, message: text, owner: true, attachments: files, original: original)
    // Council members run without tools, so shared folders reach them as lists of names.
    let question = text + ChatFiles.forTextModel(files) + ChatFolders.forTextModel(room.folders)
    running = true
    live = []
    started = .now
    let setup = self.setup
    task = Task {
      if setup.tools.isEmpty { await setup.load() }
      var seats = room.members.compactMap(setup.seat(for:))
      if seats.isEmpty, ModelRouting.shared.offline, SystemLanguageModel.default.isAvailable { seats = [AppleSeat()] }
      guard !Task.isCancelled else { return }
      guard !seats.isEmpty else {
        room.issue = "Council mode needs AIs EditR runs in this chat. Add some with Add AI."
        finish()
        return
      }
      // The council's members run without tools, so they all get the memories EditR finds.
      let memories = room.checksMemories ? await ChatMemories.find(text, earlier: earlier) : ChatMemories()
      guard !Task.isCancelled else { return }
      let context = context + (memories.items.isEmpty || !room.checksMemories ? "" : "\n" + memories.prompt())
      let council = MixRCouncil(
        seats: seats, budget: setup.budget, leadership: setup.leadership,
        onEvent: { event in self.live.append(event) })
      let outcome: MixROutcome
      if debating {
        outcome = await council.debate(question: question, context: context, rounds: debateRounds,
          judge: judge.isEmpty ? seats[0].name : judge)
      } else {
        outcome = await council.run(question: question, context: context)
      }
      if Task.isCancelled { return }
      if let id = room.councilPost(sender: "MixR", message: outcome.answer) {
        outcomes[id] = outcome
        room.noteMemories(memories, on: id)
      }
      finish()
    }
  }
  private func finish() {
    running = false
    started = nil
  }
  func stop() {
    task?.cancel()
    task = nil
    finish()
  }
}

extension Array {
  /// nil for an empty array, so `??` can supply a fallback.
  var nilIfEmpty: Self? { isEmpty ? nil : self }
}

/// The version behind each of Claude Code's model names. EditR asks for "opus" or "haiku", which
/// Claude Code takes to its newest model of that name; its replies say which model that was, such
/// as claude-opus-5-5, and the version is kept from there. The fallbacks name the models current
/// when this was written, until Claude Code has answered once.
enum ClaudeVersions {
  nonisolated static let families = ["fable", "opus", "sonnet", "haiku"]
  nonisolated static let fallback = ["fable": "5.2", "opus": "5.5", "sonnet": "5.5", "haiku": "5.5"]
  nonisolated private static let key = "claudeModelVersions"
  nonisolated private static let olderKey = "claudeOlderModels"
  /// Older models Claude Code answered with when this was written; the ones it replaces later
  /// are added as it reports newer ones.
  nonisolated static let knownOlder = ["claude-opus-5", "claude-sonnet-5", "claude-fable-5-1", "claude-fable-5", "claude-opus-4-5", "claude-haiku-4-5"]

  /// Model ids older than the newest of each family, newest first within each family.
  nonisolated static var older: [String] {
    let saved = UserDefaults.standard.stringArray(forKey: olderKey) ?? []
    var seen = Set<String>()
    let ids = (saved + knownOlder).filter { id in
      guard let p = parse(id), seen.insert(id).inserted else { return false }
      return newer(current(p.family), than: p.version)
    }
    return families.flatMap { family in
      ids.filter { parse($0)?.family == family }.sorted { newer(parse($0)!.version, than: parse($1)!.version) }
    }
  }
  /// The newest version of a family Claude Code has reported, or the fallback.
  nonisolated static func current(_ family: String) -> String {
    (UserDefaults.standard.dictionary(forKey: key) as? [String: String])?[family] ?? fallback[family] ?? ""
  }
  /// "Opus 4.5" for claude-opus-4-5.
  nonisolated static func idTitle(_ id: String) -> String {
    guard let p = parse(id) else { return id }
    return p.family.prefix(1).uppercased() + p.family.dropFirst() + " " + p.version
  }
  /// The id for a family and version: claude-opus-4-5 for ("opus", "4.5").
  nonisolated static func id(_ family: String, _ version: String) -> String {
    "claude-\(family)-" + version.replacingOccurrences(of: ".", with: "-")
  }

  /// "Opus 5.5" for "opus"; anything else as given.
  nonisolated static func title(_ family: String) -> String {
    guard families.contains(family) else { return family }
    if let name = ClaudeCatalog.shared?.main.first(where: { $0.slug == family })?.name { return name }
    let name = family.prefix(1).uppercased() + family.dropFirst()
    let saved = UserDefaults.standard.dictionary(forKey: key) as? [String: String] ?? [:]
    guard let version = saved[family] ?? fallback[family] else { return name }
    return name + " " + version
  }

  /// The family and version in a model id: ("opus", "5.5") for claude-opus-5-5 or
  /// claude-opus-5-5-20261001, ("opus", "5") for claude-opus-5. Older ids such as
  /// claude-3-5-sonnet name the version first and aren't read.
  nonisolated static func parse(_ id: String) -> (family: String, version: String)? {
    let base = id.lowercased().split(separator: "[").first ?? ""
    let parts = base.split(separator: "-").map(String.init)
    guard parts.count >= 3, parts[0] == "claude", families.contains(parts[1]),
      parts[2].count <= 2, Int(parts[2]) != nil
    else { return nil }
    var version = parts[2]
    if parts.count > 3, parts[3].count <= 2, Int(parts[3]) != nil { version += "." + parts[3] }
    return (parts[1], version)
  }

  /// Every model id in Claude Code's stream-json output: the one it started with, and any in its usage.
  nonisolated static func modelIDs(_ jsonl: String) -> [String] {
    var ids: [String] = []
    for line in jsonl.split(separator: "\n") where line.contains("\"model") {
      guard let data = line.data(using: .utf8),
        let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
      else { continue }
      if event["type"] as? String == "system", let model = event["model"] as? String { ids.append(model) }
      if let usage = event["modelUsage"] as? [String: Any] { ids += usage.keys.sorted() }
    }
    return ids
  }

  /// Keeps the newest version seen for each family.
  nonisolated static func learn(from jsonl: String) {
    let defaults = UserDefaults.standard
    var saved = defaults.dictionary(forKey: key) as? [String: String] ?? [:]
    var changed = false
    var older = defaults.stringArray(forKey: olderKey) ?? []
    for case let (family, version)? in modelIDs(jsonl).map(parse) where newer(version, than: saved[family]) {
      // The version it replaces moves to More Models.
      let replaced = saved[family] ?? fallback[family]
      if let replaced, !older.contains(id(family, replaced)) { older.append(id(family, replaced)) }
      saved[family] = version
      changed = true
    }
    if changed {
      defaults.set(saved, forKey: key)
      defaults.set(older, forKey: olderKey)
    }
  }

  nonisolated static func newer(_ version: String, than old: String?) -> Bool {
    guard let old else { return true }
    let a = version.split(separator: ".").compactMap { Int($0) }, b = old.split(separator: ".").compactMap { Int($0) }
    for i in 0..<max(a.count, b.count) where (i < a.count ? a[i] : 0) != (i < b.count ? b[i] : 0) {
      return (i < a.count ? a[i] : 0) > (i < b.count ? b[i] : 0)
    }
    return false
  }
}

/// Claude Code's own model list, as its model picker shows it: the main models, the older ones
/// it lists under them, each with its name, any note and its effort levels. Claude Code keeps it
/// in ~/.claude/cache/model-catalog and refreshes it itself; EditR only reads it, and falls back
/// to `ClaudeVersions` when it's missing or its shape changes.
struct ClaudeCatalog: Sendable {
  struct Model: Sendable, Equatable {
    /// What EditR passes to --model: the family for a main model, the full id for an older one.
    var slug: String
    var name: String
    var note: String?
    var efforts: [String]
  }
  var main: [Model]
  var overflow: [Model]
  var all: [Model] { main + overflow }

  nonisolated(unsafe) private static var cache: (read: Date, catalog: ClaudeCatalog?)?
  /// The list, read again at most every 30 seconds.
  nonisolated static var shared: ClaudeCatalog? {
    if let cache, Date.now.timeIntervalSince(cache.read) < 30 { return cache.catalog }
    let catalog = load()
    cache = (.now, catalog)
    return catalog
  }

  nonisolated static func load(
    folder: URL = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".claude/cache/model-catalog")
  ) -> ClaudeCatalog? {
    let files = (try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.contentModificationDateKey])) ?? []
    // Claude Code's own list ends in -cc.json; the desktop app's in -ccd.json.
    let newest = files.filter { $0.lastPathComponent.hasSuffix("-cc.json") }.max {
      let a = (try? $0.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
      let b = (try? $1.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
      return a < b
    }
    guard let newest, let data = try? Data(contentsOf: newest) else { return nil }
    return parse(data)
  }

  nonisolated static func parse(_ data: Data) -> ClaudeCatalog? {
    guard let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
      let models = ((root["catalog"] as? [String: Any])?["config"] as? [String: Any])?["models"] as? [[String: Any]]
    else { return nil }
    var main: [Model] = [], overflow: [Model] = []
    for m in models {
      guard let id = m["id"] as? String, let name = m["name"] as? String else { continue }
      let runtime = m["runtime"] as? [String: Any]
      let efforts = runtime?["effort_levels"] as? [String] ?? []
      let note = (m["badge"] as? [String: Any])?["message"] as? String
      if m["section"] as? String == "main" {
        // Chosen by family, so it follows Claude Code's newest of that family.
        let family = runtime?["family"] as? String ?? ClaudeVersions.parse(id)?.family
        let slug = family.map { ClaudeVersions.families.contains($0) ? $0 : id } ?? id
        // Claude Code can list one model twice. Menus show only the name, so the first stands for
        // both; a different model of a family already listed keeps its own id.
        guard !main.contains(where: { $0.name == name }) else { continue }
        let taken = main.contains { $0.slug == slug }
        main.append(Model(slug: taken ? id : slug, name: name, note: note, efforts: efforts))
      } else if !overflow.contains(where: { $0.name == name }) {
        overflow.append(Model(slug: id, name: name, note: note, efforts: efforts))
      }
    }
    return main.isEmpty ? nil : ClaudeCatalog(main: main, overflow: overflow)
  }
}
