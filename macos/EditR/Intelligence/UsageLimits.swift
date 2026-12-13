import Foundation

/// How much of their plans' limits the AIs EditR runs have used: the 5-hour and weekly
/// windows that Claude and ChatGPT subscriptions have. Nothing is asked of the providers
/// separately. Claude Code reports its windows while it answers, and Codex writes them to its
/// own session logs on this Mac, which also covers using Codex outside EditR. Gemini reports
/// neither. The latest figures are kept in UserDefaults, with when they were seen.
@MainActor final class UsageLimits: ObservableObject {
  static let shared = UsageLimits()

  struct Window: Codable, Equatable, Sendable {
    /// From 0 to 1.
    var used: Double
    var resets: Date?
  }
  struct Reading: Codable, Equatable, Sendable {
    var fiveHour: Window?
    var weekly: Window?
    var seen: Date
  }

  enum Plan: String, CaseIterable, Identifiable, Sendable {
    case unknown, claudePro, claudeMax5, claudeMax20, claudeTeam, chatgptPlus, chatgptPro, chatgptBusiness,
      geminiFree, geminiPro, geminiUltra, apiKey
    var id: String { rawValue }
    var title: String {
      switch self {
      case .unknown: "Not set"
      case .claudePro: "Pro"
      case .claudeMax5: "Max 5×"
      case .claudeMax20: "Max 20×"
      case .claudeTeam: "Team or Enterprise"
      case .chatgptPlus: "Plus"
      case .chatgptPro: "Pro"
      case .chatgptBusiness: "Business, Enterprise or Edu"
      case .geminiFree: "Free"
      case .geminiPro: "Google AI Pro"
      case .geminiUltra: "Google AI Ultra"
      case .apiKey: "API key (pay as you go)"
      }
    }
    static func choices(_ kind: AICommand.Kind) -> [Plan] {
      switch kind {
      case .claude: [.unknown, .claudePro, .claudeMax5, .claudeMax20, .claudeTeam, .apiKey]
      case .codex: [.unknown, .chatgptPlus, .chatgptPro, .chatgptBusiness, .apiKey]
      case .gemini: [.unknown, .geminiFree, .geminiPro, .geminiUltra, .apiKey]
      }
    }
  }

  @Published private(set) var readings: [AICommand.Kind: Reading] = [:]
  private let defaults: UserDefaults

  init(defaults: UserDefaults = .standard) {
    self.defaults = defaults
    for kind in AICommand.Kind.allCases {
      if let data = defaults.data(forKey: Self.key(kind)), let reading = try? JSONDecoder().decode(Reading.self, from: data) {
        readings[kind] = reading
      }
    }
  }

  private static func key(_ kind: AICommand.Kind) -> String { "usageLimits." + kind.rawValue }

  func plan(_ kind: AICommand.Kind) -> Plan {
    Plan(rawValue: defaults.string(forKey: "usagePlan." + kind.rawValue) ?? "") ?? .unknown
  }
  func setPlan(_ plan: Plan, for kind: AICommand.Kind) {
    objectWillChange.send()
    defaults.set(plan.rawValue, forKey: "usagePlan." + kind.rawValue)
  }

  func record(_ reading: Reading, for kind: AICommand.Kind) {
    guard reading.fiveHour != nil || reading.weekly != nil else { return }
    readings[kind] = reading
    if let data = try? JSONEncoder().encode(reading) { defaults.set(data, forKey: Self.key(kind)) }
  }

  /// Codex's latest figures from its newest session log.
  func refreshCodex() async {
    let reading = await Task.detached { Self.newestCodexReading() }.value
    if let reading, reading.seen > readings[.codex]?.seen ?? .distantPast { record(reading, for: .codex) }
  }

  // MARK: Reading the tools' reports

  /// Claude Code's `rate_limit_event` in its stream-json output, the last one if several.
  nonisolated static func claudeReading(_ jsonl: String, at now: Date = .now) -> Reading? {
    var found: Reading?
    for line in jsonl.split(separator: "\n") where line.contains("rate_limit_event") {
      guard let data = line.data(using: .utf8),
        let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
        event["type"] as? String == "rate_limit_event",
        let info = event["rate_limit_info"] as? [String: Any]
      else { continue }
      func window(_ name: String) -> Window? {
        if let w = (info["unifiedWindows"] as? [String: Any])?[name] as? [String: Any], let used = number(w["utilization"]) {
          return Window(used: min(1, max(0, used)), resets: number(w["resetsAt"]).map { Date(timeIntervalSince1970: $0) })
        }
        // Older reports carry one window at a time.
        guard info["rateLimitType"] as? String == name, let used = number(info["utilization"]) else { return nil }
        return Window(used: min(1, max(0, used)), resets: number(info["resetsAt"]).map { Date(timeIntervalSince1970: $0) })
      }
      let reading = Reading(fiveHour: window("five_hour"), weekly: window("seven_day"), seen: now)
      if reading.fiveHour != nil || reading.weekly != nil { found = reading }
    }
    return found
  }

  /// Claude Code's answer in its stream-json output: the result event's text.
  nonisolated static func claudeAnswer(_ jsonl: String) throws -> String {
    for line in jsonl.split(separator: "\n").reversed() where line.contains("\"result\"") {
      guard let data = line.data(using: .utf8),
        let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
        event["type"] as? String == "result"
      else { continue }
      let text = event["result"] as? String ?? ""
      if event["is_error"] as? Bool == true {
        throw AICommand.Failure("Claude Code stopped with an error\(text.isEmpty ? "" : ": \(text.prefix(200))").")
      }
      return text
    }
    throw AICommand.Failure("Claude Code didn't answer.")
  }

  /// Codex's `rate_limits` in one line of its session log, with primary and secondary windows.
  nonisolated static func codexReading(_ line: Substring, seen: Date) -> Reading? {
    guard line.contains("\"rate_limits\""), let data = line.data(using: .utf8),
      let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
    else { return nil }
    func find(_ value: Any) -> [String: Any]? {
      if let dict = value as? [String: Any] {
        if let limits = dict["rate_limits"] as? [String: Any] { return limits }
        for child in dict.values { if let limits = find(child) { return limits } }
      }
      return nil
    }
    guard let limits = find(event) else { return nil }
    var reading = Reading(seen: seen)
    for key in ["primary", "secondary"] {
      guard let w = limits[key] as? [String: Any], let percent = number(w["used_percent"]) else { continue }
      var resets = number(w["resets_at"]).map { Date(timeIntervalSince1970: $0) }
      if resets == nil, let seconds = number(w["resets_in_seconds"]) { resets = seen.addingTimeInterval(seconds) }
      let window = Window(used: min(1, max(0, percent / 100)), resets: resets)
      // Windows are told apart by their length: five hours, or a week.
      switch number(w["window_minutes"]) ?? (key == "primary" ? 300 : 10_080) {
      case ..<1_440: reading.fiveHour = window
      default: reading.weekly = window
      }
    }
    return reading.fiveHour != nil || reading.weekly != nil ? reading : nil
  }

  nonisolated private static func newestCodexReading() -> Reading? {
    let root = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".codex/sessions")
    guard let walker = FileManager.default.enumerator(at: root, includingPropertiesForKeys: [.contentModificationDateKey]) else {
      return nil
    }
    var newest: (url: URL, date: Date)?
    for case let url as URL in walker where url.pathExtension == "jsonl" {
      let date = (try? url.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
      if date > newest?.date ?? .distantPast { newest = (url, date) }
    }
    guard let newest, let text = try? String(contentsOf: newest.url, encoding: .utf8) else { return nil }
    for line in text.split(separator: "\n").reversed() {
      if let reading = codexReading(line, seen: newest.date) { return reading }
    }
    return nil
  }

  nonisolated private static func number(_ value: Any?) -> Double? {
    (value as? NSNumber)?.doubleValue ?? (value as? String).flatMap(Double.init)
  }
}
