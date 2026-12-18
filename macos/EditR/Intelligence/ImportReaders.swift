import Foundation

/// The connected AI chosen in Settings › AI Changes › File imports with, and the reader the
/// organizer asks in Apple Intelligence's place.
enum ImportReaders {
  static let key = "importWith"

  /// The chosen AI, or nil for Apple Intelligence.
  static var chosen: MixRMember? {
    get {
      UserDefaults.standard.data(forKey: key).flatMap { try? JSONDecoder().decode(MixRMember.self, from: $0) }
        .flatMap { $0.engine == .apple ? nil : $0 }
    }
    set { UserDefaults.standard.set(newValue.flatMap { try? JSONEncoder().encode($0) }, forKey: key) }
  }

  /// The reader for the chosen AI, or nil for Apple Intelligence. It gets no tools, as in chats.
  static var reader: ImportReader? {
    guard let member = chosen else { return nil }
    let name = member.name
    switch member.engine {
    case .apple:
      return nil
    case .lmStudio:
      let model = member.model
      return ImportReader(name: name) { instructions, prompt in
        try await LMStudio.chat(model: model, system: instructions, user: prompt)
      }
    case .claude, .codex, .gemini:
      guard let kind = member.engine.command else { return nil }
      let model = member.model.isEmpty ? nil : member.model
      let effort = member.effort.isEmpty ? nil : member.effort
      return ImportReader(name: name) { instructions, prompt in
        guard let tool = tools.get().first(where: { $0.kind == kind }) else {
          throw EngineFailure(message: "\(name) isn't installed on this Mac. Choose another AI in Settings › AI Changes.")
        }
        return try await AICommand.ask(tool, instructions + "\n\n" + prompt, model: model, effort: effort, seconds: 180)
      }
    }
  }

  /// The AI apps, looked up at most once a minute: one import asks many times.
  private static let tools = ToolCache()
  private final class ToolCache: @unchecked Sendable {
    private let lock = NSLock()
    private var found: (at: Date, tools: [AICommand.Tool])?
    func get() -> [AICommand.Tool] {
      lock.lock()
      defer { lock.unlock() }
      if let found, Date().timeIntervalSince(found.at) < 60 { return found.tools }
      let tools = AICommand.installed()
      found = (Date(), tools)
      return tools
    }
  }
}
