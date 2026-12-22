import Foundation
import SwiftUI

/// How a chat answers. Solo: one AI, chosen with the effort slider, as in Claude Code. Group:
/// every AI EditR runs answers in turn. Council: they work it out together and answer as one (MixR).
enum ChatMode: String, CaseIterable, Identifiable, Sendable {
  case solo, group, council, code
  static var ordinary: [ChatMode] { [.solo, .group, .council] }
  static func visible(code: Bool) -> [ChatMode] { code ? ordinary + [.code] : ordinary }
  var id: Self { self }
  var title: String {
    switch self {
    case .code: "Code"
    case .solo: "Solo"
    case .group: "Group"
    case .council: "Council"
    }
  }
  var symbol: String {
    switch self {
    case .code: "chevron.left.forwardslash.chevron.right"
    case .solo: "bubble.left"
    case .group: "bubble.left.and.bubble.right"
    case .council: "circle.hexagongrid"
    }
  }
  var summary: String {
    switch self {
    case .code: "Work on a separate branch in a folder you choose."
    case .solo: "One AI answers. The effort slider picks which model."
    case .group: "Each AI answers in turn. Use @Name to ask one."
    case .council: "The AIs work it out together and answer as one (MixR)."
    }
  }
  /// The mode new chats start in, from Settings › Chats. Solo unless changed.
  static var forNewChats: ChatMode {
    let choice = UserDefaults.standard.string(forKey: "chatDefaultMode").flatMap(ChatMode.init(rawValue:)) ?? .solo
    return choice == .code ? .solo : choice
  }
}

/// Solo's effort slider: each stop is a model with its own effort, lowest first, as set in
/// Settings › Chats. Moving the slider changes which model answers the next message.
@MainActor final class ChatLevels: ObservableObject {
  static let shared = ChatLevels()
  static let maxLevels = 5
  private static let levelsKey = "chatLevels"
  private static let startKey = "chatLevelStart"

  /// The stops, lowest effort first. Empty until set or until the AIs on this Mac are known.
  @Published var levels: [MixRMember] {
    didSet {
      if levels.count > Self.maxLevels { levels = Array(levels.prefix(Self.maxLevels)) }
      save()
    }
  }
  /// The stop new Solo chats start on.
  @Published var start: Int {
    didSet { UserDefaults.standard.set(start, forKey: Self.startKey) }
  }
  /// Whether the owner has set the stops, rather than using the defaults for the AIs installed.
  @Published private(set) var custom: Bool

  private init() {
    let saved = UserDefaults.standard.data(forKey: Self.levelsKey)
      .flatMap { try? JSONDecoder().decode([MixRMember].self, from: $0) }
    levels = saved ?? []
    custom = saved != nil
    start = UserDefaults.standard.object(forKey: Self.startKey) as? Int ?? 1
  }

  /// Fill in defaults from the AIs on this Mac when the owner hasn't set any: Claude Haiku,
  /// Sonnet and Opus when Claude Code is installed, else Codex or Gemini at three efforts, else
  /// Apple Intelligence.
  func ensureDefaults(tools: [AICommand.Tool]) {
    guard !custom else { return }
    let defaults = Self.defaults(tools: tools)
    if defaults != levels { levels = defaults }
  }
  static func defaults(tools: [AICommand.Tool]) -> [MixRMember] {
    let kinds = tools.map(\.kind)
    if kinds.contains(.claude) {
      return [
        MixRMember(engine: .claude, model: "haiku"),
        MixRMember(engine: .claude, model: "sonnet", effort: "medium"),
        MixRMember(engine: .claude, model: "opus", effort: "high"),
      ]
    }
    if kinds.contains(.codex) {
      let model = MixRCatalog.codexDefaultModel()
      return ["low", "medium", "high"].map { MixRMember(engine: .codex, model: model, effort: $0) }
    }
    if kinds.contains(.gemini) { return [MixRSession.newGemini()] }
    return fallback
  }
  static let fallback = [MixRMember(engine: .apple)]

  /// Replace the stops, as the owner set them in Settings.
  func set(_ levels: [MixRMember]) {
    custom = true
    self.levels = levels.isEmpty ? Self.fallback : levels
    start = min(start, self.levels.count - 1)
  }
  func reset(tools: [AICommand.Tool]) {
    custom = false
    UserDefaults.standard.removeObject(forKey: Self.levelsKey)
    levels = Self.defaults(tools: tools)
    start = min(1, levels.count - 1)
  }
  private func save() {
    guard custom, let data = try? JSONEncoder().encode(levels) else { return }
    UserDefaults.standard.set(data, forKey: Self.levelsKey)
  }

  /// The stops to use: the owner's, or the defaults, or Apple Intelligence when nothing is known.
  var stops: [MixRMember] { levels.isEmpty ? Self.fallback : levels }
  func clamped(_ level: Int) -> Int { min(max(level, 0), stops.count - 1) }
  var startLevel: Int { clamped(start) }
  /// The chat member for a stop, searching the web as Settings says new AIs do.
  func engine(at level: Int) -> WavRRoom.Member.Engine {
    var member = stops[clamped(level)]
    member.search = nil
    return WavRRoom.Member(member).engine
  }
  /// The stop that runs this member, if any.
  func level(of engine: WavRRoom.Member.Engine) -> Int? {
    let target = MixRMember(engine)
    return stops.firstIndex { $0.engine == target.engine && $0.model == target.model && $0.effort == target.effort }
  }
  /// The stop to use instead of `level` when its AI is at its plan's limit: the nearest stop
  /// above it whose AI has room, else the nearest below. Nil when every stop is blocked.
  func stand(in level: Int, blocked: (MixRMember.Engine) -> Bool) -> Int? {
    let level = clamped(level)
    let order = Array(stops.indices.dropFirst(level + 1)) + stops.indices.prefix(level).reversed()
    return order.first { !blocked(stops[$0].engine) && stops[$0].engine != stops[level].engine }
  }
  /// A stop's name, such as "Claude Opus", and its effort, such as "high", for the slider.
  func name(at level: Int) -> String { stops[clamped(level)].name }
  func effort(at level: Int) -> String { stops[clamped(level)].effort }
  /// What the slider's ends say for a number of stops.
  static func word(for level: Int, of count: Int) -> String {
    guard count > 1 else { return "Only" }
    // Effort words, as the slider's scale reads: none promises a fast mode the model may not have.
    let words = count == 2 ? ["Low", "Max"] : count == 3 ? ["Low", "Med", "Max"]
      : count == 4 ? ["Low", "Med", "High", "Max"] : ["Min", "Low", "Med", "High", "Max"]
    return words[min(max(level, 0), words.count - 1)]
  }
}
