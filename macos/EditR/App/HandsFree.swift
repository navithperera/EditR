import AppKit
import Foundation
import FoundationModels

/// Hands-free Go Live: one press from Home starts Computer Use with Live voice. A chat opens with
/// the AI chosen in Settings (Claude Haiku driving Direct by default), on the full screen unless
/// Settings says background, and EditR steps aside so the whole screen is the owner's to watch.
/// The bubble at the top of the screen then shows what's heard, what the AI is doing, its replies, approvals and any
/// choices it asks for; all of them can be answered by voice or with a click.
@MainActor final class HandsFree: ObservableObject {
  static let shared = HandsFree()
  /// The project Go Live's sessions are saved in. Chats in it are listed in Settings ›
  /// Computer Use › Go Live history instead of the chat list.
  nonisolated static let historyProject = "Go Live"
  /// A saved Go Live session: in Go Live's project, or a "Hands-free" chat saved before it had one.
  nonisolated static func isHistory(_ chat: SavedChat) -> Bool {
    chat.project == historyProject || (chat.project.isEmpty && chat.title == "Hands-free")
  }

  @Published private(set) var on = false
  @Published var issue = ""
  /// The chat the session runs in.
  private(set) weak var room: WavRRoom?

  // MARK: Settings

  static let modeKey = "handsFreeMode"
  static let backgroundKey = "handsFreeBackground"
  /// The AI Go Live talks to, from Settings.
  enum Choice: Hashable, Sendable {
    /// Claude, Codex or Gemini: drives Computer Use in the chosen mode.
    case command(UsRSession.Hands)
    /// Gemma, Holo or a reasoning model alone, doing each task on this Mac (On-Device).
    case local(UsRDriver.Local)
    /// Another model on this Mac: plans in Hybrid while the model on this Mac clicks.
    case lmStudio(String)
    /// Apple Intelligence: plans in Hybrid while the model on this Mac clicks.
    case apple

    var name: String {
      switch self {
      case .command(let hands): hands.name
      case .local(let local): local.title + " alone, on this Mac"
      case .lmStudio(let model): model + " (on this Mac)"
      case .apple: "Apple Intelligence (on this Mac)"
      }
    }
    /// No driver: a model on this Mac works alone.
    var isLocal: Bool {
      if case .local = self { true } else { false }
    }
    /// The mode it works in: its own for a model on this Mac alone, Hybrid for a planner on this
    /// Mac, and the chosen mode for Claude, Codex or Gemini.
    @MainActor var mode: UsRMode {
      switch self {
      case .command: HandsFree.mode
      case .local: .onDevice
      case .lmStudio, .apple: .hybrid
      }
    }
  }

  static var choice: Choice {
    get {
      let defaults = UserDefaults.standard
      let raw = defaults.string(forKey: "handsFreeKind") ?? ""
      let model = defaults.string(forKey: "handsFreeModel") ?? ""
      switch raw {
      case "gemma", "holo", "medium", "mage": return .local(UsRDriver.Local.saved(raw) ?? .holo)
      case "lmstudio": return model.isEmpty ? .command(.haiku) : .lmStudio(model)
      case "apple": return .apple
      default:
        guard let kind = AICommand.Kind(rawValue: raw) else { return .command(.haiku) }
        return .command(.init(kind: kind, model: model, name: defaults.string(forKey: "handsFreeName") ?? raw))
      }
    }
    set {
      let defaults = UserDefaults.standard
      switch newValue {
      case .command(let hands):
        defaults.set(hands.kind.rawValue, forKey: "handsFreeKind")
        defaults.set(hands.model, forKey: "handsFreeModel")
        defaults.set(hands.name, forKey: "handsFreeName")
      case .local(let local): defaults.set(local.rawValue, forKey: "handsFreeKind")
      case .lmStudio(let model):
        defaults.set("lmstudio", forKey: "handsFreeKind")
        defaults.set(model, forKey: "handsFreeModel")
      case .apple: defaults.set("apple", forKey: "handsFreeKind")
      }
    }
  }
  /// Every model Go Live can use: each Claude model, Codex's and Gemini's from the apps on this
  /// Mac, Gemma (Fast) and Holo (Medium) alone, the other LM Studio models, and Apple Intelligence.
  static func choices(installed: Set<AICommand.Kind>, local: [String], apple: Bool, current: Choice) -> [Choice] {
    var choices: [Choice] = []
    if installed.contains(.claude) || installed.isEmpty {
      choices += MixRCatalog.claudeModels.filter { !$0.0.isEmpty }.map { .command(.init(kind: .claude, model: $0.0, name: "Claude " + $0.1)) }
    }
    if installed.contains(.codex) {
      choices += MixRCatalog.codexModels.map { .command(.init(kind: .codex, model: $0.slug, name: $0.name)) }
    }
    if installed.contains(.gemini) {
      choices += MixRCatalog.geminiModels.map { .command(.init(kind: .gemini, model: $0.slug, name: $0.name)) }
    }
    for kind in UsRDriver.Local.allCases where kind.pick(from: local) != nil { choices.append(.local(kind)) }
    let lookers = Set(UsRDriver.Local.allCases.compactMap { $0.pick(from: local) })
    choices += local.filter { !lookers.contains($0) && UsRDriver.Local.of($0) == nil && !$0.lowercased().contains("embed") }.map(Choice.lmStudio)
    if apple { choices.append(.apple) }
    if !choices.contains(current) { choices.insert(current, at: 0) }
    return choices
  }
  static var appleAvailable: Bool { SystemLanguageModel.default.isAvailable }
  /// The modes hands-free can use with Claude, Codex or Gemini: all need a driving AI.
  static let modes: [UsRMode] = [.direct, .hybrid, .tandem, .crew]
  static var mode: UsRMode {
    UserDefaults.standard.string(forKey: modeKey).flatMap(UsRMode.init(rawValue:)).flatMap { modes.contains($0) ? $0 : nil } ?? .direct
  }
  /// Off by default: hands-free works on the full screen, which the owner watches.
  static var background: Bool { UserDefaults.standard.bool(forKey: backgroundKey) }

  // MARK: Running

  func toggle() {
    if on { stop() } else { Task { await start() } }
  }

  func start() async {
    issue = ""
    let brain = Brain.shared
    let item = brain.chat.open()
    let room = item.room
    if !room.live { room.start(onAir: false) }
    // Go Live picks its own driver, so the chat is a Group whatever new chats start as.
    item.mode = .group
    let choice = Self.choice
    switch choice {
    case .command(let driver):
      // The chosen AI drives.
      func isDriver(_ member: WavRRoom.Member) -> Bool {
        if case .command(let kind, let model, _, _) = member.engine { return kind == driver.kind && model == driver.model }
        return false
      }
      if !room.members.contains(where: isDriver) {
        room.addSeat(.command(kind: driver.kind, model: driver.model, effort: driver.effort, search: false))
      }
      guard let member = room.members.last(where: isDriver) else {
        issue = "\(driver.name) isn't available. Choose another AI for Go Live in Settings › Computer Use."
        return
      }
      room.driverID = member.id
    case .local(let local):
      // Go Live's choice holds for its session, without changing Settings.
      UsRDriver.localOverride = local
    case .lmStudio(let model):
      if !room.members.contains(where: { $0.engine == .lmStudio(model: model) }) { room.addSeat(.lmStudio(model: model)) }
      room.driverID = room.members.last(where: { $0.engine == .lmStudio(model: model) })?.id
    case .apple:
      if !room.members.contains(where: { $0.engine == .apple }) { room.addSeat(.apple) }
      room.driverID = room.members.last(where: { $0.engine == .apple })?.id
    }
    let mode = choice.mode
    if mode == .hybrid || mode == .onDevice, await UsRDriver.model() == nil {
      issue = UsRDriver.missing + " Then Go Live again."
      UsRDriver.localOverride = nil
      return
    }
    if room.chatTitle.isEmpty { room.chatTitle = "Hands-free" }
    // Go Live's sessions keep their own history, in Settings › History, not in the chat list.
    if room.chatProject.isEmpty { room.chatProject = Self.historyProject }
    UsRSession.shared.backgroundOverride = Self.background
    room.computerUse = mode
    self.room = room
    on = true
    await LiveVoice.shared.start(room)
    guard LiveVoice.shared.on else {
      issue = LiveVoice.shared.issue
      stop()
      return
    }
    LiveBubble.shared.watch()
    // EditR steps aside: the screen is the owner's to watch, with the bubble on top.
    UsRDiagnostics.event(.hide)
    NSApp.hide(nil)
  }

  func stop() {
    guard on else { return }
    if NSApp.isHidden { UsRSession.shared.restoreWindows() }
    on = false
    UsRSession.shared.stop("")
    UsRSession.shared.backgroundOverride = nil
    UsRDriver.localOverride = nil
    room?.computerUse = .off
    room = nil
    if LiveVoice.shared.on { LiveVoice.shared.stop() }
    LiveBubble.shared.watch()
  }

  /// Live ended from the bubble or the chat: hands-free ends with it.
  func liveEnded() {
    if on { stop() }
  }

  // MARK: Choices in replies

  /// The options an AI asks the owner to pick from, such as a numbered or bulleted list in a
  /// reply that asks a question: shown as buttons in the bubble.
  static func choices(in reply: String) -> [String] {
    guard reply.contains("?") else { return [] }
    var options: [String] = []
    for line in reply.split(separator: "\n") {
      let text = line.trimmingCharacters(in: .whitespaces)
      guard let match = text.firstMatch(of: /^(?:\d{1,2}[.)]|[-*•]|\(?[A-Ea-e]\))\s+(.+)$/) else { continue }
      var option = String(match.1).replacingOccurrences(of: "**", with: "").trimmingCharacters(in: .whitespaces)
      // "Option: what it means" keeps the option.
      if let colon = option.firstIndex(of: ":"), option.distance(from: option.startIndex, to: colon) <= 40 {
        option = String(option[..<colon])
      }
      if !option.isEmpty, option.count <= 80 { options.append(option) }
    }
    return options.count >= 2 && options.count <= 6 ? options : []
  }
}
