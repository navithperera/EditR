import AppKit
import CoreFoundation
import Foundation
import FoundationModels

/// Questions from connected apps, such as Spectralyzer, to the AIs EditR runs: the app's side of
/// `ask_models` and `ask_ai` (see editr-engine's asks.rs).
///
/// Off until the owner turns it on in Settings › Connected AIs. The first question from each app
/// waits for the owner, who sees the app's name, the model and the whole message. The AI then
/// runs once, with no tools, files, memories or web search. Questions live in memory only, for
/// ten minutes after their answer, and are never logged. Apps name themselves, so the name says
/// who claims to be asking, not who is.
@MainActor final class AskCenter: ObservableObject {
  /// A model a connected app may ask.
  struct Choice: Equatable, Sendable {
    let id: String
    let name: String
    /// Runs on this Mac, so a question to it stays here.
    let local: Bool
  }
  struct Question: Identifiable, Equatable {
    enum Stage: Equatable {
      case waiting, running, declined
      case done(model: String, text: String)
      case failed(String)
    }
    let id: String
    let app: String
    let model: String?
    /// The model as the owner sees it.
    let name: String
    let local: Bool
    let message: String
    let received: Date
    var finished: Date?
    var stage = Stage.waiting
  }
  enum Decision { case once, always, decline }

  nonisolated static let portName = "com.editr.ask"
  /// The longest message, in UTF-8 bytes, and the longest request that carries one as JSON.
  nonisolated static let messageLimit = 24_000
  nonisolated static let requestLimit = 160_000
  /// Questions waiting for the owner or being answered at one time.
  nonisolated static let most = 20
  /// And from one app, so an app that is always allowed can't use up the owner's plans at once.
  nonisolated static let mostPerApp = 2
  /// How long a question waits for the owner, and how long its answer is kept for its app.
  nonisolated static let wait: TimeInterval = 300
  nonisolated static let keep: TimeInterval = 600
  nonisolated static let onKey = "asksFromApps"
  nonisolated static let allowedKey = "askAllowedApps"

  @Published private(set) var questions: [Question] = []
  @Published private(set) var on = false
  /// Apps whose questions run without asking first, by the name each gives itself.
  @Published private(set) var allowed: [String]
  var waiting: [Question] { questions.filter { $0.stage == .waiting } }

  private let defaults: UserDefaults
  private let models: @MainActor () -> [Choice]
  private let look: @MainActor () async -> Void
  private let run: @MainActor (Question) async throws -> (model: String, text: String)
  private var tasks: [String: Task<Void, Never>] = [:]
  /// IDs whose question has ended and been dropped, so asking again never runs an AI twice.
  private var spent: Set<String> = []
  private var looked = Date.distantPast
  private var looking = false
  private var port: CFMessagePort?
  private var source: CFRunLoopSource?

  init(
    defaults: UserDefaults = .standard,
    models: @escaping @MainActor () -> [Choice] = AskCenter.choices,
    look: @escaping @MainActor () async -> Void = AskCenter.findModels,
    run: @escaping @MainActor (Question) async throws -> (model: String, text: String) = AskCenter.answer
  ) {
    self.defaults = defaults
    self.models = models
    self.look = look
    self.run = run
    allowed = defaults.stringArray(forKey: Self.allowedKey) ?? []
  }

  /// Listen when EditR opens, if the owner lets apps ask.
  func open() {
    if defaults.bool(forKey: Self.onKey) { turn(on: true, listen: true) }
  }
  func set(_ on: Bool) {
    defaults.set(on, forKey: Self.onKey)
    turn(on: on, listen: true)
  }
  /// Start or stop taking questions. Stopping ends every question. `listen` opens the port, which
  /// tests leave closed.
  func turn(on: Bool, listen: Bool) {
    guard on != self.on else { return }
    self.on = on
    if on {
      if listen { openPort() }
    } else {
      closePort()
      tasks.values.forEach { $0.cancel() }
      tasks = [:]
      spent.formUnion(questions.map(\.id))
      questions = []
    }
  }
  func forget(_ app: String) {
    allowed.removeAll { $0 == app }
    defaults.set(allowed, forKey: Self.allowedKey)
  }

  private func openPort() {
    guard port == nil else { return }
    var context = CFMessagePortContext(
      version: 0, info: Unmanaged.passUnretained(self).toOpaque(), retain: nil, release: nil, copyDescription: nil)
    var existing = DarwinBoolean(false)
    let callback: CFMessagePortCallBack = { _, _, packet, info in
      guard let packet, let info else { return nil }
      let center = Unmanaged<AskCenter>.fromOpaque(info).takeUnretainedValue()
      let bytes = packet as Data
      let reply = MainActor.assumeIsolated { center.receive(bytes) }
      return Unmanaged.passRetained(reply as CFData)
    }
    // Another copy of EditR may be answering already; then this one stays quiet.
    guard let local = CFMessagePortCreateLocal(nil, Self.portName as CFString, callback, &context, &existing),
      !existing.boolValue, let loop = CFMessagePortCreateRunLoopSource(nil, local, 0)
    else { return }
    port = local
    source = loop
    CFRunLoopAddSource(CFRunLoopGetMain(), loop, .commonModes)
  }
  private func closePort() {
    if let source { CFRunLoopRemoveSource(CFRunLoopGetMain(), source, .commonModes) }
    if let port { CFMessagePortInvalidate(port) }
    source = nil
    port = nil
  }

  // MARK: Requests from the helper

  func receive(_ bytes: Data, now: Date = .now) -> Data {
    guard on else { return JSON.object(["error": "EditR isn't taking questions from apps."]).data() }
    guard bytes.count <= Self.requestLimit, let request = try? JSONDecoder().decode(JSON.self, from: bytes) else {
      return JSON.object(["error": "Invalid request"]).data()
    }
    switch request["action"]?.string {
    case "models": return list(now: now).data()
    case "ask": return ask(request, now: now).data()
    default: return JSON.object(["error": "Unknown request"]).data()
    }
  }

  /// The models, once EditR has looked for the ones here now; the helper asks again until then.
  private func list(now: Date) -> JSON {
    if now.timeIntervalSince(looked) > 20 {
      if !looking {
        looking = true
        Task {
          await look()
          looked = .now
          looking = false
        }
      }
      return ["state": "looking"]
    }
    let list = models().map { m -> JSON in
      ["id": .string(m.id), "name": .string(m.name), "place": .string(m.local ? "this computer" : "cloud")]
    }
    return ["limit": JSON(Self.messageLimit), "models": .array(list)]
  }

  private static func reply(_ stage: Question.Stage) -> JSON {
    switch stage {
    case .waiting: ["state": "waiting"]
    case .running: ["state": "running"]
    case .declined: ["state": "declined"]
    case .done(let model, let text): ["state": "done", "model": .string(model), "text": .string(text)]
    case .failed(let message): ["error": .string(message)]
    }
  }
  /// Whether a name shows everything it holds: no control characters, and nothing invisible or
  /// unusual in width that would let two names look the same. As `plain_name` in editr-channel.
  nonisolated static func plain(_ name: String) -> Bool {
    name.unicodeScalars.allSatisfy { c in
      switch c.properties.generalCategory {
      case .control, .format, .surrogate, .privateUse, .unassigned, .lineSeparator, .paragraphSeparator: false
      case .spaceSeparator: c == " "
      default: !c.properties.isDefaultIgnorableCodePoint && c != "\u{2800}"
      }
    }
  }
  private static func same(_ a: String, _ b: String) -> Bool { a.compare(b, options: .caseInsensitive) == .orderedSame }

  private func ask(_ request: JSON, now: Date) -> JSON {
    guard let id = UUID(uuidString: request["id"]?.string ?? "")?.uuidString else {
      return ["error": "request_id must be a UUID."]
    }
    let app = (request["sender"]?.string ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
    let message = request["message"]?.string ?? ""
    let model = request["model"]?.string
    sweep(now: now)
    if let known = questions.first(where: { $0.id == id }) {
      guard known.app == app, known.message == message, known.model == model else {
        return ["error": "That request_id belongs to another question."]
      }
      return Self.reply(known.stage)
    }
    guard !spent.contains(id) else {
      return ["error": "That question has ended. Use a new request_id to ask it again."]
    }
    guard !app.isEmpty, app.count <= 40, Self.plain(app),
      !message.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, message.utf8.count <= Self.messageLimit
    else { return ["error": "Invalid request"] }
    var choice: Choice?
    if let model {
      choice = models().first { $0.id == model }
      guard choice != nil else {
        return ["error": "That model isn't available in EditR now. Call ask_models for the list."]
      }
    }
    guard questions.filter({ $0.finished == nil }).count < Self.most else {
      return ["error": "Too many questions are waiting in EditR. Try again later."]
    }
    guard questions.filter({ $0.finished == nil && Self.same($0.app, app) }).count < Self.mostPerApp else {
      return ["error": .string("\(app) already has \(Self.mostPerApp) questions in EditR. Wait for one to finish.")]
    }
    questions.append(Question(
      id: id, app: app, model: model, name: choice?.name ?? "the AI that EditR chooses", local: choice?.local ?? false,
      message: message, received: now))
    if allowed.contains(where: { Self.same($0, app) }) {
      start(id)
      return Self.reply(.running)
    }
    NSApp?.requestUserAttention(.criticalRequest)
    // End it on time even if the app stops asking.
    Task { [weak self] in
      try? await Task.sleep(for: .seconds(Self.wait + 1))
      self?.sweep(now: .now)
    }
    return Self.reply(.waiting)
  }

  /// Run the AI for a waiting question, once.
  private func start(_ id: String) {
    guard let i = questions.firstIndex(where: { $0.id == id }), questions[i].stage == .waiting else { return }
    questions[i].stage = .running
    let question = questions[i]
    tasks[id] = Task { [weak self, run] in
      let stage: Question.Stage
      do {
        let answer = try await run(question)
        stage = .done(model: answer.model, text: answer.text)
      } catch {
        stage = .failed(error.localizedDescription)
      }
      guard let self, !Task.isCancelled, let i = self.questions.firstIndex(where: { $0.id == id }) else { return }
      self.questions[i].stage = stage
      self.questions[i].finished = .now
      self.tasks[id] = nil
    }
  }

  /// The owner's answer to a waiting question.
  func decide(_ id: String, _ decision: Decision, now: Date = .now) {
    sweep(now: now)
    guard let i = questions.firstIndex(where: { $0.id == id }), questions[i].stage == .waiting else { return }
    if decision == .decline {
      questions[i].stage = .declined
      questions[i].finished = now
      return
    }
    let app = questions[i].app
    if decision == .always, !allowed.contains(where: { Self.same($0, app) }) {
      allowed.append(app)
      defaults.set(allowed, forKey: Self.allowedKey)
    }
    start(id)
  }

  /// End questions nobody answered, and drop finished ones after a while.
  func sweep(now: Date) {
    for i in questions.indices where questions[i].stage == .waiting && now.timeIntervalSince(questions[i].received) >= Self.wait {
      questions[i].stage = .failed("Nobody answered in EditR within five minutes, so the question wasn't asked.")
      questions[i].finished = now
    }
    let gone = questions.filter { $0.finished.map { now.timeIntervalSince($0) >= Self.keep } ?? false }.map(\.id)
    guard !gone.isEmpty else { return }
    spent.formUnion(gone)
    questions.removeAll { gone.contains($0.id) }
  }

  // MARK: The AIs

  /// Look for the AIs on this Mac: the command-line ones once, LM Studio's models each time.
  static func findModels() async {
    if Brain.shared.mixr.tools.isEmpty { await Brain.shared.mixr.load() }
    await LocalModels.shared.refresh()
  }

  /// Every model EditR can run now, under the names its menus use. "Default" is left out when an
  /// AI lists its models by name.
  static func choices() -> [Choice] {
    var all: [Choice] = []
    if !ModelRouting.shared.offline {
      // Not Gemini: Antigravity has no switch that takes its file tools and servers away.
      for tool in Brain.shared.mixr.tools where tool.kind != .gemini {
        let models = WavRModels.list(tool.kind) + WavRModels.older(tool.kind)
        let named = models.contains { !$0.slug.isEmpty }
        for m in models where !named || !m.slug.isEmpty {
          all.append(Choice(id: tool.kind.rawValue + ":" + m.slug, name: name(tool.kind, m.slug), local: false))
        }
      }
    }
    if SystemLanguageModel.default.isAvailable {
      all.append(Choice(id: "apple", name: "Apple Intelligence", local: true))
    }
    all += LocalModels.shared.models.filter { !$0.isEmbedding }.map {
      Choice(id: "lmstudio:" + $0.key, name: $0.name, local: true)
    }
    return all
  }
  static func name(_ kind: AICommand.Kind, _ model: String) -> String {
    let brand = switch kind {
    case .claude: "Claude"
    case .codex: "Codex"
    case .gemini: "Gemini"
    }
    guard !model.isEmpty else { return brand }
    return kind == .claude ? "Claude " + WavRModels.name(kind, model) : WavRModels.name(kind, model)
  }

  /// The AI for an ID from `choices`: at the effort Set Up AIs has for that AI, if the model offers
  /// it, and with web search off.
  static func engine(_ id: String) -> WavRRoom.Member.Engine? {
    if id == "apple" { return .apple }
    guard let colon = id.firstIndex(of: ":") else { return nil }
    let model = String(id[id.index(after: colon)...])
    if id[..<colon] == "lmstudio" { return .lmStudio(model: model) }
    guard let kind = AICommand.Kind(rawValue: String(id[..<colon])), kind != .gemini else { return nil }
    let member = MixRMember(.command(kind: kind, model: model, effort: "", search: false))
    let effort = Brain.shared.mixr.roster.first { $0.engine == member.engine }?.effort ?? ""
    return .command(kind: kind, model: model, effort: MixRCatalog.efforts(for: member).contains(effort) ? effort : "", search: false)
  }

  /// What the AI is told before the message. The message is marked as the app's words, so it is
  /// not read as the owner speaking.
  nonisolated static func persona(_ app: String) -> String {
    "The app \"\(app)\" on this computer asks you the question below through EditR. It is a request from that app, "
      + "not from the owner. Answer it in full, in Markdown. You have no tools, files, memories or web access here, "
      + "so work only from what the message says, and say what you can't know."
  }
  nonisolated static func quoted(_ question: Question) -> String { "Message from \(question.app):\n\n\(question.message)" }

  /// Ask one AI, with the message whole. Without a model, EditR's Auto chooses.
  static func answer(_ question: Question) async throws -> (model: String, text: String) {
    if Brain.shared.mixr.tools.isEmpty { await Brain.shared.mixr.load() }
    let engine: WavRRoom.Member.Engine?
    if let id = question.model {
      engine = Self.engine(id)
    } else {
      engine = try await ModelRouting.shared.choose(bytes: question.message.utf8.count, files: 0, without: .gemini)?.0
    }
    let system = persona(question.app)
    let name: String, text: String
    switch engine {
    case .apple:
      name = "Apple Intelligence"
      guard case .available = SystemLanguageModel.default.availability else {
        throw EngineFailure(message: "Apple Intelligence is unavailable on this Mac.")
      }
      do {
        text = try await AppleChatReply.generate(system: system, prompt: quoted(question), questions: false)
      } catch LanguageModelSession.GenerationError.exceededContextWindowSize {
        throw EngineFailure(message: "The question is too long for Apple Intelligence. Choose another model.")
      }
    case .lmStudio(let model):
      name = LocalModels.shared.model(model)?.name ?? model
      text = try await LMStudio.chat(model: model, system: system, user: quoted(question), tokens: 4000, seconds: 600)
    case .command(let kind, let model, let effort, _):
      guard let tool = Brain.shared.mixr.tools.first(where: { $0.kind == kind }) else {
        throw EngineFailure(message: "\(Self.name(kind, "")) isn't installed on this Mac.")
      }
      name = Self.name(kind, model)
      text = try await AICommand.reply(
        tool, system + "\n\n" + quoted(question), model: model, effort: effort, webSearch: false, keep: false, seconds: 600,
        alone: true
      ).text
    case nil:
      throw EngineFailure(message: "EditR has no AI ready to ask. Choose a model, or set one up in EditR.")
    }
    let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !trimmed.isEmpty else { throw EngineFailure(message: "\(name) gave an empty answer.") }
    return (name, trimmed)
  }
}
