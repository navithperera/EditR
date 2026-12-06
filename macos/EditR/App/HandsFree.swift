import AppKit
import Foundation

/// Hands-free Go Live: one press from Home starts Computer Use with Live voice. A chat opens with
/// the AI chosen in Settings (Claude Haiku driving Direct by default), on the full screen unless
/// Settings says background, and EditR steps aside so the whole screen is the owner's to watch.
/// The Live bubble then shows what's heard, what the AI is doing, its replies, approvals and any
/// choices it asks for; all of them can be answered by voice or with a click.
@MainActor final class HandsFree: ObservableObject {
  static let shared = HandsFree()

  @Published private(set) var on = false
  @Published var issue = ""
  /// The chat the session runs in.
  private(set) weak var room: WavRRoom?

  // MARK: Settings

  static let modeKey = "handsFreeMode"
  static let backgroundKey = "handsFreeBackground"
  /// The AI that drives, as Tandem's hands are chosen: Claude Haiku unless Settings says otherwise.
  static var driver: UsRSession.Hands {
    get {
      let defaults = UserDefaults.standard
      guard let raw = defaults.string(forKey: "handsFreeKind"), let kind = AICommand.Kind(rawValue: raw) else { return .haiku }
      return .init(kind: kind, model: defaults.string(forKey: "handsFreeModel") ?? "", name: defaults.string(forKey: "handsFreeName") ?? raw)
    }
    set {
      let defaults = UserDefaults.standard
      defaults.set(newValue.kind.rawValue, forKey: "handsFreeKind")
      defaults.set(newValue.model, forKey: "handsFreeModel")
      defaults.set(newValue.name, forKey: "handsFreeName")
    }
  }
  /// The modes hands-free can use: all need a driving AI.
  static let modes: [UsRMode] = [.direct, .tandem, .crew]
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
    item.council.on = false
    let driver = Self.driver
    // The chosen AI drives.
    func isDriver(_ member: WavRRoom.Member) -> Bool {
      if case .command(let kind, let model, _, _) = member.engine { return kind == driver.kind && model == driver.model }
      return false
    }
    if !room.members.contains(where: isDriver) {
      room.addSeat(.command(kind: driver.kind, model: driver.model, effort: "", search: false))
    }
    guard let member = room.members.last(where: isDriver) else {
      issue = "\(driver.name) isn't available. Choose another AI for hands-free in Settings › Computer Use."
      return
    }
    room.driverID = member.id
    if room.chatTitle.isEmpty { room.chatTitle = "Hands-free" }
    UsRSession.shared.backgroundOverride = Self.background
    room.computerUse = Self.mode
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
    NSApp.hide(nil)
  }

  func stop() {
    guard on else { return }
    on = false
    UsRSession.shared.stop("")
    UsRSession.shared.backgroundOverride = nil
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
