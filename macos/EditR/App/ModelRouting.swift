import FoundationModels
import Network
import SwiftUI

/// No network probes and no persisted model health. Only a recent successful
/// turn or an authenticated provider reading is evidence of a usable account.
@MainActor final class ModelRouting: ObservableObject {
  static let shared = ModelRouting()
  @Published private(set) var disconnected = false
  @Published var forced = UserDefaults.standard.bool(forKey: "forceLocalModels") {
    didSet {
      UserDefaults.standard.set(forced, forKey: "forceLocalModels")
      enforce()
    }
  }
  var offline: Bool { forced || disconnected }
  private let monitor = NWPathMonitor()
  private var loss: Task<Void, Never>?
  private var successes: [AICommand.Kind: Date] = [:]
  private var failures: [String: Date] = [:]
  private var elapsed: [String: Double] = [:]
  func start() {
    disconnected = true
    monitor.pathUpdateHandler = { [weak self] path in
      let down = path.status != .satisfied
      Task { @MainActor in
        guard let self else { return }
        self.connection(down: down)
      }
    }
    monitor.start(queue: DispatchQueue(label: "com.editr.connectivity"))
  }
  /// Wi-Fi changing networks drops the path for a moment. Only a lasting loss ends replies and
  /// takes chats off air; Work offline still does so at once.
  func connection(down: Bool, grace: Duration = .seconds(5)) {
    loss?.cancel()
    loss = nil
    guard down else { disconnected = false; return }
    guard !disconnected else { enforce(); return }
    loss = Task { [weak self] in
      do { try await Task.sleep(for: grace) } catch { return }
      self?.disconnected = true
      self?.enforce()
    }
  }
  private func enforce() {
    guard offline else { return }
    for item in Brain.shared.chat.items {
      item.room.goOffAir()
      if item.room.members.contains(where: { !$0.onDevice }) {
        item.room.interruptReplies()
        item.council.stop()
      }
    }
  }
  func record(_ member: WavRRoom.Member, started: Date, success: Bool) {
    let key = keyFor(MixRMember(member.engine))
    if success {
      if let kind = MixRMember(member.engine).engine.command { successes[kind] = .now }
      failures[key] = nil
      elapsed[key] = Date.now.timeIntervalSince(started)
    } else if !offline || member.onDevice {
      failures[key] = .now
    }
  }
  private func keyFor(_ model: MixRMember) -> String {
    [model.engine.rawValue,model.model,model.effort].joined(separator: "/")
  }
  struct Selection: Decodable, Sendable {
    var index: Int?
    var level: Int
    var offline: Bool
  }
  /// route.rs selects a column by request size and file count. Keep the
  /// owner's Solo settings as the only source of the profile targets.
  enum Profile: Int, CaseIterable {
    case easy, standard, hard
    var title: String {
      switch self {
      case .easy: "Easy"
      case .standard: "Standard"
      case .hard: "Hard"
      }
    }
    func target(count: Int, start: Int) -> Int {
      let last = max(0, count - 1)
      switch self {
      case .easy: return 0
      case .standard: return min(last, max(0, start))
      case .hard: return last
      }
    }
  }

  static func ranks(index: Int, count: Int, start: Int) -> [Int] {
    // Additional local models follow every configured stop. Health, offline
    // restrictions and the owner's cost/speed preference still apply first.
    guard (0..<count).contains(index) else { return [100, 100, 100] }
    return Profile.allCases.map { abs(index - $0.target(count: count, start: start)) }
  }

  private func candidates() -> [MixRMember] {
    let configured = ChatLevels.shared.stops
    var result = configured
    if !result.contains(where: { $0.engine == .apple }), SystemLanguageModel.default.isAvailable {
      result.append(MixRMember(engine: .apple))
    }
    for member in Brain.shared.mixr.roster where member.enabled && member.engine == .lmStudio
      && !result.contains(where: { $0.model == member.model && $0.engine == .lmStudio }) {
      result.append(member)
    }
    return result
  }
  func choose(bytes: Int, files: Int, without: AICommand.Kind? = nil) async throws -> (WavRRoom.Member.Engine, String)? {
    let models = candidates().filter { without == nil || $0.engine.command != without }
    let levels = ChatLevels.shared
    let stops = levels.stops
    let start = levels.startLevel
    let offline = self.offline
    let preference = UserDefaults.standard.string(forKey: "routePreference") ?? "order"
    let choices: [[String: Any]] = models.enumerated().map { index, model in
      let kind = model.engine.command
      let key = keyFor(model)
      let installed: Bool
      if let kind {
        installed = Brain.shared.mixr.tools.contains { $0.kind == kind }
      } else if model.engine == .apple {
        installed = SystemLanguageModel.default.isAvailable
      } else {
        installed = LocalModels.shared.running && LocalModels.shared.model(model.model) != nil
      }
      let authenticated = kind.map { app in
        let latest = max(successes[app] ?? .distantPast, UsageLimits.shared.readings[app]?.seen ?? .distantPast)
        return latest.timeIntervalSinceNow > -3600
      } ?? true
      let speed = Int(min(255, max(0, elapsed[key] ?? 30)))
      let priority = Self.ranks(index: index, count: stops.count, start: start)
      return ["installed": installed, "local": kind == nil, "signed_in": authenticated,
        "limited": kind.flatMap { UsageLimits.shared.blocked($0) } != nil,
        "failing": (failures[key] ?? Date.distantPast).timeIntervalSinceNow > -120,
        "cost": kind == nil ? 0 : 1, "latency": speed, "rank": priority]
    }
    let request: [String: Any] = ["candidates": choices, "offline": offline,
      "preference": preference, "bytes": bytes, "attachments": files]
    let data = try JSONSerialization.data(withJSONObject: request)
    let selection = try await Brain.shared.engine.run(["route","--content-stdin"],
      input: String(decoding: data, as: UTF8.self), as: Selection.self)
    guard offline == self.offline, levels.stops == stops, levels.startLevel == start,
      let profile = Profile(rawValue: selection.level),
      let i = selection.index, models.indices.contains(i) else { return nil }
    var reason = profile.title
    if offline { reason += " · Offline" }
    if preference == "cost" { reason += " · Lower cost" }
    if preference == "speed" { reason += " · Recent speed" }
    return (WavRRoom.Member(models[i]).engine, reason)
  }
}

struct RoutingSettings: View {
  @ObservedObject private var routing = ModelRouting.shared
  @ObservedObject private var levels = ChatLevels.shared
  @AppStorage("routePreference") private var preference = "order"
  var body: some View {
    Section {
      Toggle("Work offline", isOn: $routing.forced)
      Picker("Auto prefers", selection: $preference) {
        Text("Solo order").tag("order")
        Text("Lower cost").tag("cost")
        Text("Recent speed").tag("speed")
      }
      ForEach(ModelRouting.Profile.allCases, id: \.rawValue) { profile in
        let stop = profile.target(count: levels.stops.count, start: levels.startLevel)
        let name = levels.name(at: stop)
        let effort = levels.effort(at: stop)
        LabeledContent(profile.title, value: effort.isEmpty ? name : name + " · " + effort)
      }
    } footer: {
      Text("Auto uses message length and file count. Easy starts at the first Solo stop, Standard at your starting stop and Hard at the last. Cost and speed can take priority. Offline uses local models only. To include a cloud AI, use it once or refresh its plan limits.")
    }
  }
}

struct OfflineStatus: View {
  @ObservedObject var room: WavRRoom
  @ObservedObject private var routing = ModelRouting.shared
  var body: some View {
    if routing.offline || !room.delayed.isEmpty {
      HStack {
        if routing.offline { Label("Offline · Local AIs only", systemImage: "wifi.slash") }
        if let first = room.delayed.first {
          Text("\(room.delayed.count) waiting · \(first.name)").lineLimit(1)
          if !routing.offline {
            Button("Review") { room.reviewDelayed() }.disabled(!room.draft.isEmpty || !room.pendingFiles.isEmpty)
          }
          Button("Discard") { room.delayed.removeFirst() }
        }
      }.editrFont(.caption).padding(.vertical, 6)
    }
  }
}
