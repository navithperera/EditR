import Foundation

/// How much of their plans' limits the AIs EditR runs have used: the 5-hour and weekly
/// windows of Claude and ChatGPT plans, and Antigravity's weekly one. Claude Code reports its
/// windows while it answers. Codex answers a limits request from its app server, and
/// Antigravity's `agy usage`, neither of which runs a model, so reading them costs nothing.
/// Each counts the account's use anywhere. The latest figures are kept in UserDefaults, with
/// when they were seen.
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
    /// The plan the AI says the account is on, when it says.
    var plan: Plan? = nil
    /// Further limits, such as another group of models in Antigravity, by name.
    var others: [String: Window] = [:]
  }

  enum Plan: String, CaseIterable, Identifiable, Codable, Sendable {
    case unknown, claudePro, claudeMax5, claudeMax20, claudeTeam, chatgptFree, chatgptPlus, chatgptPro, chatgptBusiness,
      geminiFree, geminiPro, geminiUltra, apiKey
    var id: String { rawValue }
    var title: String {
      switch self {
      case .unknown: "Not set"
      case .claudePro: "Pro"
      case .claudeMax5: "Max 5×"
      case .claudeMax20: "Max 20×"
      case .claudeTeam: "Team or Enterprise"
      case .chatgptFree: "Free"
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
      case .codex: [.unknown, .chatgptFree, .chatgptPlus, .chatgptPro, .chatgptBusiness, .apiKey]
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

  // MARK: At the limit

  /// When an AI's plan limit, if it's used up, resets: the later of its 5-hour and weekly
  /// windows that are full and haven't reset yet. Nil when it has room, or EditR doesn't know.
  func blocked(_ kind: AICommand.Kind, at now: Date = .now) -> Date? {
    guard let reading = readings[kind] else { return nil }
    return Self.blocked(reading, at: now)
  }
  nonisolated static func blocked(_ reading: Reading, at now: Date = .now) -> Date? {
    let full = [reading.fiveHour, reading.weekly].compactMap { $0 }.filter { window in
      guard window.used >= 0.99 else { return false }
      // A window without a reset time counts only while the reading is recent.
      if let resets = window.resets { return resets > now }
      return now.timeIntervalSince(reading.seen) < 5 * 3600
    }
    guard !full.isEmpty else { return nil }
    return full.compactMap(\.resets).max() ?? reading.seen.addingTimeInterval(5 * 3600)
  }
  /// Note that an AI said it's at its limit, so the next message goes elsewhere until it resets.
  func markBlocked(_ kind: AICommand.Kind, until: Date? = nil, now: Date = .now) {
    var reading = readings[kind] ?? Reading(seen: now)
    reading.fiveHour = Window(used: 1, resets: until ?? now.addingTimeInterval(3600))
    reading.seen = now
    record(reading, for: kind)
  }
  /// Whether an AI app's error says it's out of its plan's usage.
  nonisolated static func isLimitError(_ text: String) -> Bool {
    let lower = text.lowercased()
    return ["usage limit", "rate limit", "limit reached", "hit your limit", "reached your limit", "quota", "too many requests", "429"]
      .contains { lower.contains($0) }
  }
  /// Whether Solo moves to another stop when its AI is at its limit (Settings › Chats).
  static var fallsBack: Bool { UserDefaults.standard.object(forKey: "soloLimitFallback") as? Bool ?? true }

  /// The plan chosen in Settings, or else the one the AI reported.
  func plan(_ kind: AICommand.Kind) -> Plan {
    let chosen = Plan(rawValue: defaults.string(forKey: "usagePlan." + kind.rawValue) ?? "") ?? .unknown
    return chosen == .unknown ? readings[kind]?.plan ?? .unknown : chosen
  }
  func setPlan(_ plan: Plan, for kind: AICommand.Kind) {
    objectWillChange.send()
    defaults.set(plan.rawValue, forKey: "usagePlan." + kind.rawValue)
  }

  func record(_ reading: Reading, for kind: AICommand.Kind) {
    guard reading.fiveHour != nil || reading.weekly != nil || !reading.others.isEmpty else { return }
    readings[kind] = reading
    if let data = try? JSONEncoder().encode(reading) { defaults.set(data, forKey: Self.key(kind)) }
  }

  /// Asks Codex or Antigravity for their limits, which costs nothing. Claude Code reports only
  /// as it answers.
  func refresh(_ tool: AICommand.Tool) async {
    guard !ModelRouting.shared.offline else { return }
    let reading: Reading?
    switch tool.kind {
    case .claude: return
    case .codex: reading = await Self.askCodex(tool.url)
    case .gemini:
      let output = try? await AICommand.run(tool.url, ["usage", "--json"], in: FileManager.default.temporaryDirectory, seconds: 30)
      reading = output.flatMap { Self.antigravityReading($0) }
    }
    if let reading { record(reading, for: tool.kind) }
  }

  /// Codex's app server, started for one `account/rateLimits/read` request and then stopped.
  nonisolated private static func askCodex(_ exe: URL) async -> Reading? {
    await Task.detached {
      let process = Process()
      process.executableURL = exe
      process.arguments = ["app-server"]
      process.environment = ProcessInfo.processInfo.environment.merging(["EDITR_EXPLAINING": "1"]) { _, new in new }
      let input = Pipe(), output = Pipe()
      process.standardInput = input
      process.standardOutput = output
      process.standardError = FileHandle.nullDevice
      guard (try? process.run()) != nil else { return nil }
      let lines = [
        #"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"clientInfo":{"name":"editr","title":"EditR","version":"1"}}}"#,
        #"{"jsonrpc":"2.0","method":"initialized"}"#,
        #"{"jsonrpc":"2.0","id":2,"method":"account/rateLimits/read"}"#,
      ]
      input.fileHandleForWriting.write((lines.joined(separator: "\n") + "\n").data(using: .utf8)!)
      DispatchQueue.global().asyncAfter(deadline: .now() + 15) { if process.isRunning { process.terminate() } }
      defer { if process.isRunning { process.terminate() } }
      var buffer = Data()
      while true {
        let chunk = output.fileHandleForReading.availableData
        if chunk.isEmpty { return nil }
        buffer.append(chunk)
        while let end = buffer.firstIndex(of: 0x0A) {
          let line = Data(buffer[buffer.startIndex..<end])
          buffer.removeSubrange(buffer.startIndex...end)
          if let reading = codexReading(line, seen: .now) { return reading }
          if let event = try? JSONSerialization.jsonObject(with: line) as? [String: Any],
            number(event["id"]) == 2, event["error"] != nil
          { return nil }
        }
      }
    }.value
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

  /// Codex's answer to `account/rateLimits/read`: primary and secondary windows, and the plan.
  nonisolated static func codexReading(_ line: Data, seen: Date) -> Reading? {
    guard let event = try? JSONSerialization.jsonObject(with: line) as? [String: Any], number(event["id"]) == 2,
      let limits = (event["result"] as? [String: Any])?["rateLimits"] as? [String: Any]
    else { return nil }
    var reading = Reading(seen: seen)
    for key in ["primary", "secondary"] {
      guard let w = limits[key] as? [String: Any], let percent = number(w["usedPercent"]) else { continue }
      let window = Window(used: min(1, max(0, percent / 100)), resets: number(w["resetsAt"]).map { Date(timeIntervalSince1970: $0) })
      // Windows are told apart by their length: five hours, or a week.
      if (number(w["windowDurationMins"]) ?? (key == "primary" ? 300 : 10_080)) < 1_440 {
        reading.fiveHour = window
      } else {
        reading.weekly = window
      }
    }
    switch (limits["planType"] as? String)?.lowercased() {
    case "free"?: reading.plan = .chatgptFree
    case "plus"?: reading.plan = .chatgptPlus
    case "pro"?: reading.plan = .chatgptPro
    case "business"?, "team"?, "enterprise"?, "edu"?: reading.plan = .chatgptBusiness
    default: break
    }
    return reading.fiveHour != nil || reading.weekly != nil ? reading : nil
  }

  /// `agy usage --json`: groups of models, each with buckets of what's left. The first group
  /// is the main one; others are listed by name.
  nonisolated static func antigravityReading(_ json: String, at now: Date = .now) -> Reading? {
    guard let data = json.data(using: .utf8),
      let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
      let groups = ((root["command"] as? [String: Any])?["data"] as? [String: Any])?["groups"] as? [[String: Any]]
    else { return nil }
    var reading = Reading(seen: now)
    let dates = ISO8601DateFormatter()
    for (index, group) in groups.enumerated() {
      for bucket in group["buckets"] as? [[String: Any]] ?? [] {
        guard let left = number(bucket["remaining_fraction"]) else { continue }
        let window = Window(used: min(1, max(0, 1 - left)), resets: (bucket["reset_time"] as? String).flatMap { dates.date(from: $0) })
        let span = (bucket["window"] as? String ?? "").lowercased()
        if index == 0 && span == "weekly" && reading.weekly == nil {
          reading.weekly = window
        } else if index == 0 && span.contains("hour") && reading.fiveHour == nil {
          reading.fiveHour = window
        } else {
          let name = [group["name"] as? String, bucket["name"] as? String].compactMap { $0 }.joined(separator: " · ")
          reading.others[name.replacingOccurrences(of: " Remaining", with: "")] = window
        }
      }
    }
    return reading.fiveHour != nil || reading.weekly != nil || !reading.others.isEmpty ? reading : nil
  }

  nonisolated private static func number(_ value: Any?) -> Double? {
    (value as? NSNumber)?.doubleValue ?? (value as? String).flatMap(Double.init)
  }
}
