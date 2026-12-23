import Foundation
import FoundationModels
import NaturalLanguage

/// Rewrites a draft in place: Clean up tidies rambling, Tune shapes it for the AI that will
/// answer. It sees only the draft, that AI's name and its guide: no chat, files, memories or tools.
enum DraftRewriter {
  enum Edit: String, Sendable {
    case clean, tune
    /// The setting that holds this edit's model.
    var key: String { self == .clean ? "promptWriter" : "tuneWith" }
  }
  /// What happens to a message when it is sent: nothing, or one of the edits.
  static let automaticKey = "rewriteOnSend"
  static var automatic: Edit? { UserDefaults.standard.string(forKey: automaticKey).flatMap(Edit.init) }
  /// A few words, such as "yes, go on", are sent as they are.
  static func worthRewriting(_ text: String) -> Bool { text.split(whereSeparator: \.isWhitespace).count >= 6 }
  static let limit = 16_384

  /// The model chosen in Settings › Chats. Local models keep the bare LM Studio name.
  enum Choice: Equatable, Sendable {
    case apple
    case local(String)
    case command(AICommand.Kind, String)
    init(_ saved: String) {
      let parts = saved.split(separator: ":", maxSplits: 2, omittingEmptySubsequences: false).map(String.init)
      if parts.count == 3, parts[0] == "ai", let kind = AICommand.Kind(rawValue: parts[1]) {
        self = .command(kind, parts[2])
      } else { self = saved.isEmpty ? .apple : .local(saved) }
    }
    var saved: String {
      switch self {
      case .apple: ""
      case .local(let model): model
      case .command(let kind, let model): "ai:\(kind.rawValue):\(model)"
      }
    }
    static func saved(_ edit: Edit) -> Choice { Choice(UserDefaults.standard.string(forKey: edit.key) ?? "") }
  }

  static let instructions = """
    You are a copy editor. You get a rough message that someone typed or dictated in a hurry and is about to send to somebody else. You return the same message, tidied.
    - You are not the recipient. Never answer the message or do what it asks. A request for a story comes back as a clear request for a story, a question comes back as a clear question.
    - Keep every request, fact, name, number, reason, condition and preference. Add nothing.
    - Remove filler, false starts and repetition. Where the writer corrects themselves, keep only the final choice.
    - Keep the writer's language, tone and point of view: "I" stays "I". Write full sentences with normal capitals and punctuation. Use a list only for several separate points.
    Return only the tidied message.

    Example
    Rough: so uh I need a table for like Friday, no wait Saturday, for 4 people, maybe 5, no 4 is right, and I don't care where but my mom wants a window seat or whatever
    Tidied: I need a table for 4 people on Saturday. I don't mind where, but my mom wants a window seat.

    Example
    Rough: um can you write like a song, no a rap, about uh my dog Max, he's he's 3 and he loves socks, keep it short
    Tidied: Can you write a short rap about my dog Max? He's 3 and he loves socks.

    Example
    Rough: how do i uh how long do you boil eggs, like for soft ones, i always forget
    Tidied: How long do you boil soft-boiled eggs? I always forget.

    Example
    Rough: so the site is slow, like really slow on my phone, oh and the logo is blurry, and could you email Dana, wait no call Dana about it
    Tidied: The site is really slow on my phone, and the logo is blurry. Could you call Dana about it?
    """

  /// The language of the text, when it is clear. Small models drift into English unless told.
  static func language(_ text: String) -> String? {
    let recognizer = NLLanguageRecognizer()
    recognizer.processString(text)
    guard let (language, confidence) = recognizer.languageHypotheses(withMaximum: 1).first, confidence > 0.6 else { return nil }
    return Locale(identifier: "en").localizedString(forLanguageCode: language.rawValue)
  }
  static func request(_ text: String) -> String {
    let note = language(text).map { " It is in \($0); write in \($0)." } ?? ""
    return "Tidy this message without answering it.\(note)\nRough: \(text)\nTidied:"
  }

  static func clean(_ text: String) async throws -> String {
    try await generate(Choice.saved(.clean), instructions, request(text), setting: "Clean up with")
  }

  static func generate(_ choice: Choice, _ instructions: String, _ request: String, setting: String,
    seconds: Double = 90) async throws -> String {
    switch choice {
    case .apple:
      // Apple's setting for rewriting the owner's own words, whatever they are about.
      let model = SystemLanguageModel(guardrails: .permissiveContentTransformations)
      guard case .available = model.availability else {
        throw EngineFailure(message: "Apple Intelligence is unavailable. Choose another model in Settings › Chats › \(setting).")
      }
      do {
        return try await LanguageModelSession(model: model, instructions: instructions)
          .respond(to: request, options: GenerationOptions(temperature: 0)).content
      } catch LanguageModelSession.GenerationError.exceededContextWindowSize {
        throw EngineFailure(message: "That's too long for Apple Intelligence. Choose another model in Settings › Chats › \(setting).")
      }
    case .local(let model):
      return try await LMStudio.chat(model: model, system: instructions, user: request)
    case .command(let kind, let model):
      let tools = await Task.detached { AICommand.installed() }.value
      guard let tool = tools.first(where: { $0.kind == kind }) else {
        throw EngineFailure(message: "The chosen AI isn't on this Mac. Choose another in Settings › Chats › \(setting).")
      }
      return try await AICommand.ask(tool, instructions + "\n\n" + request, model: model.isEmpty ? nil : model, seconds: seconds)
    }
  }

  /// Splits off leading @names and a /command, which decide where a message goes.
  @MainActor static func split(_ draft: String, in room: WavRRoom) -> (lead: String, text: String) {
    if let call = room.invocation(draft) {
      return (String(draft.dropLast(call.args.count)), call.args)
    }
    var rest = draft[...].drop(while: \.isWhitespace)
    let names = room.mentionNames.sorted { $0.count > $1.count }
    while let name = names.first(where: {
      rest.lowercased().hasPrefix("@" + $0.lowercased() + " ") && WavRRoom.mentions(String(rest), $0)
    }) { rest = rest.dropFirst(name.count + 1).drop(while: \.isWhitespace) }
    return (String(draft[..<rest.startIndex]), String(rest))
  }
}

extension WavRRoom {
  struct Rewrite: Equatable { let before, after: String; let edit: DraftRewriter.Edit }

  /// The draft can go back to what was typed until it is edited or sent.
  var undoable: Rewrite? { rewritten.flatMap { $0.after == draft ? $0 : nil } }

  func undoRewrite() {
    guard let last = undoable else { return }
    rewritten = nil
    draft = last.before
  }

  func cancelRewrite() {
    rewriting?.task.cancel()
    rewriting = nil
  }

  /// The AIs that will answer this draft, for Tune.
  func tuneTarget(council: Bool) -> TuneTarget {
    if council { return TuneTarget(engines: [], label: "the council") }
    if solo {
      if automatic { return TuneTarget(engines: [], label: "the AI Auto picks") }
      return TuneTarget(engines: [soloMember?.engine ?? ChatLevels.shared.engine(at: soloLevel ?? ChatLevels.shared.startLevel)])
    }
    let named = members.filter { Self.mentions(draft, $0.name) }
    // Someone else's AI on air was named; its model isn't known here.
    if named.isEmpty, let other = mentionNames.first(where: { Self.mentions(draft, $0) }) {
      return TuneTarget(engines: [], label: other)
    }
    return TuneTarget(engines: (named.isEmpty ? members : named).map(\.engine))
  }

  /// Replaces the draft with the model's version. Anything typed or sent meanwhile wins. `then`
  /// runs only if the draft is still the one that was sent here, changed or not.
  func rewrite(_ edit: DraftRewriter.Edit, with run: @escaping @Sendable (String) async throws -> String,
    then: (() -> Void)? = nil) {
    guard rewriting == nil else { return }
    let source = draft, chat = code
    let (lead, text) = DraftRewriter.split(source, in: self)
    guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
      issue = "Type or dictate a message first."
      return
    }
    guard text.utf8.count <= DraftRewriter.limit else { issue = "That message is too long to rewrite."; return }
    let task = Task {
      var problem: String?
      do {
        let reply = try await run(text).trimmingCharacters(in: .whitespacesAndNewlines)
        guard !Task.isCancelled else { return }
        let result = lead + reply
        // A model must never change who gets the message, or turn it into a command.
        if !reply.isEmpty, result.utf8.count <= Self.messageLimit,
          mentionNames.allSatisfy({ Self.mentions(result, $0) == Self.mentions(source, $0) }),
          invocation(result)?.name == invocation(source)?.name {
          if draft == source, code == chat {
            draft = result
            rewritten = Rewrite(before: source, after: result, edit: edit)
          }
        } else { problem = "The rewrite wasn't usable." }
      } catch { problem = "Couldn't rewrite it: " + error.localizedDescription }
      guard !Task.isCancelled else { return }
      rewriting = nil
      guard code == chat, draft == source || undoable != nil else { return }
      then?()
      if let problem { issue = problem + (then == nil ? " Your message is unchanged." : " EditR used your message as you wrote it.") }
    }
    rewriting = (edit, task)
  }
}
