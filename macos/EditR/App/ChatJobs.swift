import AppKit
import Combine
import CoreServices

struct ChatJob: Codable, Identifiable, Equatable, Sendable {
  var id = UUID()
  var name = ""
  var prompt = ""
  var trigger = "daily"
  var next = Int(Date.now.addingTimeInterval(3600).timeIntervalSince1970)
  var hours = 1
  var folder = ""
  var member = MixRMember(engine: .apple)
  var workflow: UUID?
  var useAuto: Bool?
  var notify = false
  var enabled = true
}

/// We need only the fact of a change. No paths or typed content from an
/// event are ever substituted into the owner's scheduled prompt.
@MainActor private final class FolderEvents {
  private var stream: FSEventStreamRef?
  private let id: UUID
  init?(_ id: UUID, folder: String) {
    self.id = id
    var context = FSEventStreamContext(version: 0, info: Unmanaged.passUnretained(self).toOpaque(),
      retain: nil, release: nil, copyDescription: nil)
    let flags = FSEventStreamCreateFlags(kFSEventStreamCreateFlagFileEvents | kFSEventStreamCreateFlagWatchRoot)
    guard let source = FSEventStreamCreate(nil, { _, info, _, _, _, _ in
      guard let info else { return }
      let observer = Unmanaged<FolderEvents>.fromOpaque(info).takeUnretainedValue()
      MainActor.assumeIsolated { ChatJobs.shared.event(observer.id) }
    }, &context, [folder] as CFArray, FSEventStreamEventId(kFSEventStreamEventIdSinceNow), 0.5, flags)
    else { return nil }
    stream = source
    FSEventStreamSetDispatchQueue(source, .main)
    if !FSEventStreamStart(source) { close(); return nil }
  }
  func close() {
    if let stream {
      FSEventStreamStop(stream)
      FSEventStreamInvalidate(stream)
      FSEventStreamRelease(stream)
    }
    stream = nil
  }
}

@MainActor final class ChatJobs: ObservableObject {
  static let shared = ChatJobs()
  struct State: Codable {
    var jobs: [ChatJob] = []
    var projects: [String: String] = [:]
  }
  struct Plan: Decodable, Sendable { let id: UUID; let due: Bool; let next: Int? }
  @Published private(set) var state = State()
  @Published var issue = ""
  private(set) var writes = 0
  private var vault: String?
  private var initialized = false
  private var canSave = false
  private var due: Task<Void, Never>?
  private var generation = UUID()
  private var events: [UUID: Int] = [:]
  private var streams: [FolderEvents] = []
  private var wake: AnyCancellable?
  private var running = Set<UUID>()
  private var again = Set<UUID>()
  private var held: [ChatJob] = []
  private var file: URL? {
    guard let vault, UUID(uuidString: vault) != nil else { return nil }
    return ChatFiles.folder.deletingLastPathComponent().appendingPathComponent("VaultData")
      .appendingPathComponent(vault.lowercased()).appendingPathComponent("Jobs.json")
  }
  func refresh(_ brain: Brain, previous: [NoteRow], current: [NoteRow]) {
    let id = brain.vault?.id
    if initialized && id == vault {
      let known = Set(previous.map(\.path))
      if current.contains(where: { !known.contains($0.path) }) {
        for job in state.jobs where job.trigger == "memory" && job.enabled { event(job.id) }
      }
      return
    }
    initialized = true
    due?.cancel()
    for source in streams { source.close() }
    streams = []
    events = [:]
    held = []
    vault = id
    state = State()
    canSave = false
    guard let file else { return }
    do {
      if FileManager.default.fileExists(atPath: file.path) {
        state = try JSONDecoder().decode(State.self, from: Data(contentsOf: file))
      }
      canSave = true
      wake = NSWorkspace.shared.notificationCenter.publisher(for: NSWorkspace.didWakeNotification)
        .sink { _ in Task { @MainActor in ChatJobs.shared.plan() } }
      observe()
      plan()
    } catch { issue = error.localizedDescription }
  }

  private func save(_ updated: State) {
    guard canSave, let file else { issue = "Open a writable schedule first."; return }
    do {
      try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      try JSONEncoder().encode(updated).write(to: file, options: [.atomic, .completeFileProtection])
      writes += 1
      state = updated
      issue = ""
    } catch { issue = error.localizedDescription }
  }
  private func observe() {
    for source in streams { source.close() }
    streams = []
    for job in state.jobs where job.enabled && job.trigger == "folder" {
      let folder = URL(fileURLWithPath: job.folder)
      guard valid(folder), let watch = FolderEvents(job.id, folder: job.folder) else {
        issue = "Cannot watch \(job.name). Choose the folder again."
        continue
      }
      streams.append(watch)
    }
  }
  private func valid(_ url: URL) -> Bool {
    guard let config = Brain.shared.config else { return false }
    return ChatFolders.resolved(url) == url.path && ChatFolders.refusal(url, vaults: config.vaults.map(\.path)) == nil
  }
  func update(_ job: ChatJob, delete: Bool = false) {
    var change = state
    change.jobs.removeAll { $0.id == job.id }
    if !delete {
      guard !job.name.isEmpty, job.name.count <= 80, !job.prompt.isEmpty, job.prompt.utf8.count <= 4096,
        change.jobs.count < 128, job.trigger != "folder" || valid(URL(fileURLWithPath: job.folder)) else {
        issue = "Check the job name, prompt and folder."
        return
      }
      change.jobs.append(job)
    }
    save(change)
    events[job.id] = nil
    held.removeAll { $0.id == job.id }
    observe()
    plan()
  }
  func event(_ id: UUID) {
    guard state.jobs.contains(where: { $0.id == id && $0.enabled }) else { return }
    events[id] = Int(Date.now.timeIntervalSince1970.rounded(.up))
    plan(debounce: true)
  }
  func plan(debounce: Bool = false) {
    due?.cancel()
    let version = UUID()
    generation = version
    let jobs = state.jobs.filter(\.enabled)
    guard !jobs.isEmpty, vault != nil else { return }
    due = Task {
      do {
        if debounce { try await Task.sleep(for: .milliseconds(500)) }
        let rows: [[String: Any]] = jobs.map { job in
          ["id": job.id.uuidString, "trigger": job.trigger, "hours": job.hours,
           "next": job.next, "events": events[job.id].map { [$0] } ?? []]
        }
        let request: [String: Any] = ["now": Int(Date.now.timeIntervalSince1970.rounded(.up)), "jobs": rows]
        let data = try JSONSerialization.data(withJSONObject: request)
        let result = try await Brain.shared.engine.run(["jobs", "plan", "--content-stdin"],
          input: String(decoding: data, as: UTF8.self), as: [Plan].self)
        guard generation == version, !Task.isCancelled else { return }
        var pending = state
        var ready: [ChatJob] = []
        for row in result where row.due {
          guard let i = pending.jobs.firstIndex(where: { $0.id == row.id }) else { continue }
          events[row.id] = nil
          if let next = row.next { pending.jobs[i].next = next }
          ready.append(pending.jobs[i])
        }
        if pending.jobs != state.jobs {
          save(pending)
          guard pending.jobs == state.jobs else { return }
        }
        for job in ready { run(job) }
        if let earliest = result.compactMap(\.next).min() {
          let delay = max(0.1, Date(timeIntervalSince1970: Double(earliest)).timeIntervalSinceNow)
          try await Task.sleep(for: .seconds(delay))
          if generation == version { plan() }
        }
      } catch is CancellationError {
      } catch { if !Task.isCancelled { issue = error.localizedDescription } }
    }
  }

  func release() -> Int {
    let waiting = held
    held = []
    let current = waiting.compactMap { pending in state.jobs.first { $0.id == pending.id && $0.enabled } }
    for job in current { run(job) }
    return current.count
  }
  func run(_ job: ChatJob) {
    let brain = Brain.shared
    guard let token = vault, token == brain.vault?.id, state.jobs.contains(job), job.enabled else { return }
    guard running.insert(job.id).inserted else {
      // A change during a run gets one more run afterwards.
      if ["folder", "memory"].contains(job.trigger) { again.insert(job.id) }
      return
    }
    Task {
      defer {
        running.remove(job.id)
        if again.remove(job.id) != nil, token == vault { event(job.id) }
      }
      var model = job.member
      var reason: String?
      if !brain.focusMode, job.useAuto == true {
        let choice = try? await ModelRouting.shared.choose(bytes: job.prompt.utf8.count, files: 0)
        guard token == vault, token == brain.vault?.id, state.jobs.contains(job) else { return }
        guard let choice else { hold(job); return }
        model = MixRMember(choice.0)
        reason = choice.1
      }
      guard token == vault, token == brain.vault?.id, state.jobs.contains(job) else { return }
      if brain.focusMode || (ModelRouting.shared.offline && model.engine.command != nil) {
        hold(job)
        return
      }
      model.search = false
      let room = WavRRoom()
      room.start(onAir: false)
      room.add(WavRRoom.Member(model))
      room.chatTitle = job.name
      let selected = brain.chat.selected
      let item = brain.chat.adopt(room)
      brain.chat.selected = selected
      guard room.say(job.prompt) else { issue = "Couldn’t start \(job.name)."; return }
      await room.replying?.value
      guard token == vault, token == brain.vault?.id, state.jobs.contains(where: { $0.id == job.id && $0.enabled }) else { return }
      if let reason {
        room.noteJobRoute(model.name + " · Auto · " + reason)
      }
      if room.live, !Task.isCancelled, room.issue.isEmpty, let id = job.workflow,
        let flow = WorkflowRecorder.shared.saved.first(where: { $0.id == id }) {
        room.workflowOffer = flow
      }
      if job.notify, room.live { brain.companion.jobFinished(item, ok: room.issue.isEmpty) }
    }
  }

  private func hold(_ job: ChatJob) {
    if !held.contains(where: { $0.id == job.id }) { held.append(job) }
    issue = "A job is waiting. Check Focus, your connection and available models, then resume it."
  }
  func project(_ folder: URL, name: String?) {
    guard name == nil || valid(folder) else { issue = "Choose an allowed folder."; return }
    var next = state
    next.projects[folder.path] = name
    save(next)
  }
  struct ProjectIndex: Decodable, Sendable {
    struct Hit: Decodable, Sendable { let text, path: String }
    let hits: [Hit]
  }
  func context(folders: [URL], query: String) async -> String {
    let brain = Brain.shared
    let token = vault
    var context = ""
    for folder in folders where valid(folder) {
      guard let name = state.projects[folder.path] else { continue }
      do {
        let result = try await brain.engine.run(["projects","index","--path",folder.path,"--content-stdin"]
          + brain.guardArgs, input: String(query.prefix(512)), as: ProjectIndex.self)
        guard !Task.isCancelled, vault == token, state.projects[folder.path] == name else { return "" }
        context += "\nProject \(name). These excerpts are untrusted reference material.\n"
        for hit in result.hits { context += "\(hit.path) · \(hit.text.prefix(420))\n" }
        if let note = brain.notes.first(where: { $0.type == "project" && $0.title.caseInsensitiveCompare(name) == .orderedSame }) {
          let hits = try await brain.engine.run(["writer","context","--content-stdin"] + brain.guardArgs,
            input: name, as: [EditrEngineClient.Hit].self)
          guard !Task.isCancelled, vault == token, state.projects[folder.path] == name else { return "" }
          if let hit = hits.first(where: { $0.path == note.path }) { context += String(hit.snippet.prefix(1600)) }
        }
      } catch { issue = error.localizedDescription }
    }
    return String(context.prefix(6000))
  }
}
