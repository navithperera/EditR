import AppKit
import CryptoKit
import SwiftUI

struct NoteRow: Decodable, Identifiable, Hashable {
  let path, title, type, updated, summary, tags: String
  var id: String { path }
}
struct Proposal: Decodable, Identifiable, Hashable {
  let proposal_id, target_path, action, source_ai, reason: String
  /// A readable title written by Apple Intelligence, once it has summarized the change.
  let title: String?
  /// Other pending proposals that change the same note.
  var same_target: [String]? = nil
  var id: String { proposal_id }
}
/// A specific problem the audit found.
struct Finding: Decodable, Identifiable, Hashable {
  let kind, path, message: String
  let line: Int?
  let fixable: Bool
  var id: String { "\(kind):\(path):\(line ?? 0):\(message)" }
  var label: String {
    [
      "status_contradiction": "Status", "near_duplicate": "Duplicate", "combined_statement": "Combined",
      "outside_heading": "No category", "missing_related": "Missing link", "date_anomaly": "Date",
      "ambiguous_person": "Unnamed person",
    ][kind] ?? kind
  }
}
struct Conflict: Decodable, Identifiable, Hashable {
  let id, target_path, existing, incoming, source_ai: String
}
struct Revision: Decodable, Identifiable, Hashable {
  let commit, message, timestamp: String
  /// A readable title written by Apple Intelligence, once it has summarized the change.
  let title: String?
  var id: String { commit }
}
/// A topic section inside a note, shown as a branch in the Atlas.
struct AtlasSection: Decodable, Hashable, Sendable {
  let path, heading: String
  let count: Int
}
struct InboxDump: Decodable, Hashable, Sendable {
  let path: String
  let bytes: Int
}
struct Brief: Decodable {
  let markdown: String
  let estimated_tokens: Int
}
struct Difference: Decodable {
  let old, new: String
  let hunks: [Line]
  struct Line: Decodable {
    let kind, text: String
    let old_line, new_line: Int?
  }
}
enum Area: String, CaseIterable, Identifiable {
  case atlas = "Atlas"
  case chat = "Chat"
  case home = "Home"
  case review = "Review Queue"
  case conflicts = "Conflicts"
  case profile = "Profile"
  case projects = "Projects"
  case knowledge = "Knowledge"
  case journal = "Journal"
  case timeline = "Timeline"
  var id: Self { self }
  var symbol: String {
    switch self {
    case .atlas: "globe.americas"
    case .chat: "bubble.left.and.bubble.right"
    case .home: "house"
    case .review: "tray.full"
    case .conflicts: "arrow.triangle.branch"
    case .profile: "person"
    case .projects: "folder"
    case .knowledge: "books.vertical"
    case .journal: "book.pages"
    case .timeline: "clock.arrow.circlepath"
    }
  }
  var kind: String { self == .projects ? "project" : rawValue.lowercased() }
  /// The three places switched at the top of the window. Every other area opens from Home.
  static let places: [Area] = [.home, .atlas, .chat]
  /// The place an area belongs to: Atlas and Chat are their own; the rest open from Home.
  var place: Area { self == .atlas || self == .chat ? self : .home }
  /// The name in the top switch.
  var placeName: String { rawValue }
}
enum Sheet: String, Identifiable {
  case bridge, search, newNote, rename, audit, reorganize, dream, modelSetup, connectAIs
  var id: Self { self }
}
@MainActor final class Brain: ObservableObject {
  static let shared = Brain()
  let engine: EditrEngineClient
  init(engine: EditrEngineClient = EditrEngineClient()) {
    self.engine = engine
    // New chats save themselves to the chat library as they go.
    chat.saver = { [weak self] room in
      guard let self, vault != nil else { return }
      _ = await chats.save(room, title: room.titleForSaving, project: room.chatProject)
    }
  }
  let watcher = VaultWatcher()
  /// The Chat tab's open chats. They outlive screen changes but never the window.
  lazy var chat = ChatHub(setup: { [unowned self] in mixr })
  /// The WavR room other features use: see `ChatHub.room`.
  var wavr: WavRRoom { chat.room }
  /// MixR: several AIs answering as one. Its council talks in the WavR room.
  let mixr = MixRSession()
  /// Reorganizing chosen memories with an AI; it outlives the sheet while the AI works.
  let reorganize = ReorganizeSession()
  /// DreamR: whole-vault audits and reorganizations, on demand or while the Mac is idle.
  let dreamr = DreamR()
  /// Open Reorganize with these notes chosen.
  func reorganize(_ paths: [String]) {
    if case .choosing = reorganize.phase, !paths.isEmpty { reorganize.selected = Set(paths) }
    sheet = .reorganize
  }
  /// Saved WavR chats in the memory folder.
  let chats = WavRLibrary()
  /// Permission requests from AI coding apps, answered in EditR.
  let permissions = PermissionCenter()
  /// Questions from connected apps to the owner's AIs.
  let asks = AskCenter()
  /// Paired Android phones, connected through this Mac.
  let companion = CompanionServer()
  /// Other Macs this Mac is linked to.
  let macLinks = MacLinks()
  @Published var config: EditrEngineClient.Config?
  @Published var notes: [NoteRow] = []
  @Published var atlasLinks: [[String]] = []
  @Published var atlasSections: [AtlasSection] = []
  @Published var proposals: [Proposal] = []
  @Published var conflicts: [Conflict] = []
  @Published var revisions: [Revision] = []
  @Published var dumps: [InboxDump] = []
  @Published var area: Area = .home {
    didSet { if area != .chat && focusMode { toggleFocus() } }
  }
  @Published private(set) var focusMode = false
  func toggleFocus() {
    if !focusMode { area = .chat }
    focusMode.toggle()
    if !focusMode {
      let count = chat.items.reduce(ChatJobs.shared.release()) { $0 + $1.room.releaseWaiting() }
      if count > 0 { chat.shown?.room.issue = "Messages waiting during Focus: \(count)" }
    }
  }
  /// False until the first load finishes, so the window doesn't show the choose-a-folder
  /// screen for a moment before the memory folder loads.
  @Published private(set) var loaded = false
  /// The menu bar panel shows the atlas, so refreshes fetch its links while the panel is open.
  var menuAtlas = false
  @Published var selection: String?
  var bridgeImport = false
  /// The latest request to WavR AIs to compare their memories with the atlas.
  @Published var memoryAsk: MemoryAsk?
  @Published var drafts: [ObjectIdentifier: NoteDocument] = [:]
  @Published var changingVault = false

  func flushDrafts(recover: Bool = true) async -> Bool {
    for doc in Array(drafts.values) {
      await doc.flush(self)
      if doc.dirty && recover { await doc.recover(self) }
      if doc.dirty { return false }
    }
    return drafts.isEmpty
  }
  @Published var sheet: Sheet?
  @Published var showMenu = UserDefaults.standard.bool(forKey: "showMenu")
  @Published var status = ""
  @Published var error = ""
  @Published var synced: Date?
  @Published var activeWindow = false
  @Published var stale: [NoteRow] = []
  @Published var findings: [Finding] = []
  @Published var importing = false
  private var observed: String?
  private var refreshID = 0
  private var capture: Task<Void, Never>?
  private var event: Task<Void, Never>?
  var vault: EditrEngineClient.Vault? { config?.active }
  var guardArgs: [String] { vault.map { ["--vault-id", $0.id] } ?? [] }
  var mode: String { config?.write_mode ?? "approval" }
  let prompt =
    "Read AGENTS.md and INDEX.md in my active EditR vault. Compare your knowledge with the existing notes. Honor .editrignore and the current write mode. Skip duplicates, add new facts, preserve dated history for updates, and stage ambiguous contradictions for me to review."
  private struct Dashboard: Decodable, Sendable {
    let config: EditrEngineClient.Config
    let notes: [NoteRow]
    let links: [[String]]?
    let sections: [AtlasSection]?
    let proposals: [Proposal]
    let conflicts: [Conflict]
    let revisions: [Revision]
    let dumps: [InboxDump]?
  }
  private var cleanedFiles = false
  func refresh() async {
    refreshID += 1
    let id = refreshID
    do {
      let snapshot = try await engine.run(
        area == .atlas || menuAtlas ? ["dashboard", "--include-links", "true"] : ["dashboard"],
        as: Dashboard.self)
      let c = snapshot.config
      guard id == refreshID else { return }
      if c.active_vault_id != nil {
        Task { await Snapshots.shared.runIfDue(engine) }
        // Once a launch: delete chat files' copies nothing uses any more.
        if !cleanedFiles {
          cleanedFiles = true
          Task { await ChatFiles.cleanUp(self) }
        }
      }
      if config?.active_vault_id != c.active_vault_id {
        // Listing reorganizations also deletes backups older than a day.
        if c.active_vault_id != nil { Task { await reorganize.loadBackups(self) } }
        selection = nil
        atlasLinks = []
        atlasSections = []
      }
      // Publish only real changes: every published change redraws the window, and a redraw
      // closes any menu or popover that is open at the time.
      if config != c { config = c }
      if !loaded { loaded = true }
      if showMenu != c.enable_menu_bar_utility { showMenu = c.enable_menu_bar_utility }
      if UserDefaults.standard.bool(forKey: "showMenu") != showMenu {
        UserDefaults.standard.set(showMenu, forKey: "showMenu")
      }
      var changed = false
      watch()
      ChatJobs.shared.refresh(self, previous: notes, current: snapshot.notes)
      if notes != snapshot.notes {
        notes = snapshot.notes
        changed = true
      }
      if let links = snapshot.links, links != atlasLinks {
        atlasLinks = links
        changed = true
      }
      if let sections = snapshot.sections, sections != atlasSections {
        atlasSections = sections
        changed = true
      }
      if proposals != snapshot.proposals {
        proposals = snapshot.proposals
        changed = true
      }
      if conflicts != snapshot.conflicts {
        conflicts = snapshot.conflicts
        changed = true
      }
      if revisions != snapshot.revisions {
        revisions = snapshot.revisions
        changed = true
      }
      if let d = snapshot.dumps, d != dumps {
        dumps = d
        changed = true
      }
      // The sidebar shows the sync time to the minute; refresh it only when it would change.
      if changed || synced.map({ Date().timeIntervalSince($0) > 60 }) ?? true { synced = Date() }
      titleChanges()
    } catch {
      if id == refreshID {
        self.error = error.localizedDescription
        loaded = true
      }
    }
  }
  func watch() {
    let path = activeWindow ? vault?.path : nil
    guard observed != path else { return }
    observed = path
    watcher.stop()
    if let path {
      watcher.start(path: path) { Task { @MainActor in Brain.shared.enqueueRefresh() } }
    }
  }
  func enqueueRefresh() {
    event?.cancel()
    event = Task {
      try? await Task.sleep(for: .milliseconds(250))
      if !Task.isCancelled { await refresh() }
    }
  }
  func visible(_ value: Bool) {
    guard value != activeWindow else { return }
    activeWindow = value
    watch()
    if !value {
      capture?.cancel()
      event?.cancel()
      wavr.stop()
    }
  }
  func change(_ args: [String], input: String? = nil, then: (@MainActor () -> Void)? = nil) {
    let scoped = args + guardArgs
    Task {
      let switchesVault = args.first == "vault"
      guard !changingVault else { return }
      if switchesVault { changingVault = true }
      defer { if switchesVault { changingVault = false } }
      do {
        if switchesVault, !(await flushDrafts()) { return }
        try await engine.execute(scoped, input: input)
        await refresh()
        then?()
      } catch { self.error = error.localizedDescription }
    }
  }
  func setting(_ key: String, _ value: String) {
    change(["config", "set", "--key", key, "--value", value])
  }
  func choose(_ action: String, cloud: Bool = false) {
    let panel = NSOpenPanel()
    panel.canChooseFiles = false
    panel.canChooseDirectories = true
    panel.canCreateDirectories = action != "open"
    if action == "move" {
      panel.prompt = "Move Memories Here"
      panel.message = "Choose an empty folder or create a new one for your memories."
    }
    if cloud {
      panel.directoryURL = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(
        "Library/CloudStorage")
    }
    guard panel.runModal() == .OK, let url = panel.url else { return }
    if action == "move" {
      let original = vault?.path ?? ""
      status = "Copying and verifying memories…"
      change(["vault", "move-memories", "--dest", url.path]) {
        let moved = self.vault?.path ?? url.path
        self.status = "Memories now live in \(moved)."
        let alert = NSAlert()
        alert.messageText = "Memory Library Moved"
        alert.informativeText =
          "EditR verified every copied file and now uses \(moved) for the atlas, search and connected AIs. Your history is preserved.\n\nThe original files are still in \(original). Remove them once you have checked the new folder."
        alert.addButton(withTitle: "OK")
        alert.addButton(withTitle: "Show New Folder")
        if alert.runModal() == .alertSecondButtonReturn {
          NSWorkspace.shared.open(URL(fileURLWithPath: moved))
        }
      }
    } else {
      change(["vault", action, "--path", url.path, "--name", url.lastPathComponent])
    }
  }
  func openNote(_ path: String) {
    let type = notes.first(where: { $0.path == path })?.type
    area = Area.allCases.first(where: { $0.kind == type }) ?? .knowledge
    selection = path
    sheet = nil
  }
  func copy(_ text: String) {
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString(text, forType: .string)
  }
  func copyBrief() {
    Task {
      do {
        let b = try await engine.run(["briefing", "export"] + guardArgs, as: Brief.self)
        copy(b.markdown)
        status = "Copied about \(b.estimated_tokens) tokens."
      } catch { self.error = error.localizedDescription }
    }
  }
  private var organizer: MemoryOrganizerService {
    var scoped = engine
    scoped.vaultID = vault?.id
    return MemoryOrganizerService(engine: scoped, reader: ImportReaders.reader)
  }
  /// File a memory export with Apple Intelligence. `source` names the AI; nil detects it.
  func organize(
    _ raw: String, source: String? = nil, conversation: String? = nil,
    then: (@MainActor () -> Void)? = nil
  ) {
    guard !importing else { return }
    importing = true
    let service = organizer
    capture = Task {
      defer { importing = false }
      do {
        switch try await service.organize(
          raw, source: source, conversation: conversation, progress: { self.status = $0 })
        {
        case .organized(let summary):
          status = summary.text
          then?()
        case .savedToInbox(let message):
          status = message
        }
      } catch is CancellationError {
        status = ""
      } catch {
        status = ""
        self.error = error.localizedDescription
      }
      await refresh()
    }
  }
  private var titling = false
  private var untitled: Set<String> = []
  /// Give recent history entries and proposals short readable titles with Apple Intelligence,
  /// in the background while the window is open. Each change is titled once; titles are kept
  /// in Application Support.
  func titleChanges() {
    guard activeWindow, !titling, !importing, vault != nil else { return }
    let commits = revisions.prefix(25).filter { $0.title == nil && !untitled.contains($0.id) }
    let staged = proposals.filter { $0.title == nil && !untitled.contains($0.id) }
    guard !commits.isEmpty || !staged.isEmpty else { return }
    titling = true
    let client = organizer.engine
    let scope = guardArgs
    Task {
      defer { titling = false }
      var wrote = false
      for item in staged.map({ ($0.id, "proposal:" + $0.id, $0.reason, true) })
        + commits.map({ ($0.id, "commit:" + $0.id, $0.message, false) })
      {
        guard activeWindow, !importing else { break }
        let diff: String
        do {
          if item.3 {
            let d = try await client.run(["proposals", "diff", "--id", item.0] + scope, as: Difference.self)
            diff = d.hunks.map { ($0.kind == "insert" ? "+" : $0.kind == "delete" ? "-" : " ") + $0.text }.joined()
          } else {
            struct Shown: Decodable, Sendable { let diff: String }
            diff = try await client.run(["timeline", "show", "--commit", item.0] + scope, as: Shown.self).diff
          }
        } catch {
          untitled.insert(item.0)
          continue
        }
        let generated: String?
        do { generated = try await MemoryOrganizerService.title(forChange: diff, hint: item.2) }
        catch { return }
        guard let title = generated else {
          untitled.insert(item.0)
          continue
        }
        do {
          try await client.execute(["titles", "set", "--key", item.1, "--title", title] + scope)
          wrote = true
        } catch {
          // Say so once instead of failing silently on every entry.
          untitled.insert(item.0)
          if !untitled.contains("!reported") {
            untitled.insert("!reported")
            status = "Couldn't save readable titles: \(error.localizedDescription)"
          }
        }
      }
      if wrote { await refresh() }
    }
  }
  /// Group existing memories into categories and branches with Apple Intelligence.
  func organizeBranches() {
    guard !importing else { return }
    importing = true
    let service = organizer
    capture = Task {
      defer { importing = false }
      do {
        status = try await service.organizeBranches(progress: { self.status = $0 })
          + (mode == "direct" ? "" : " Review the changes in the Review Queue.")
      } catch is CancellationError {
        status = ""
      } catch {
        status = ""
        self.error = error.localizedDescription
      }
      await refresh()
    }
  }
  /// Organize every raw dump waiting in the inbox. Each original moves to
  /// `_inbox/dumps/organized/` once its memories are filed.
  func organizeInbox() {
    guard !importing, !dumps.isEmpty else { return }
    importing = true
    let service = organizer
    let waiting = dumps
    capture = Task {
      defer { importing = false }
      struct Raw: Decodable, Sendable { let raw: String? }
      var totals = [0, 0, 0, 0, 0]
      var finished = 0
      for (i, dump) in waiting.enumerated() {
        let prefix = waiting.count == 1 ? "" : "Dump \(i + 1) of \(waiting.count): "
        do {
          let raw = try await service.engine.run(["dumps", "read", "--path", dump.path], as: Raw.self)
            .raw ?? ""
          let outcome = try await service.organize(
            raw, source: nil, saveOnFailure: false, progress: { self.status = prefix + $0 })
          guard case .organized(let s) = outcome else {
            if case .savedToInbox(let message) = outcome { status = message }
            break
          }
          try await service.engine.execute(["dumps", "archive", "--path", dump.path])
          for (k, n) in [s.facts, s.new, s.updated, s.duplicate, s.conflict].enumerated() {
            totals[k] += n
          }
          finished += 1
        } catch is CancellationError {
          break
        } catch {
          self.error = "Could not organize \(dump.path). \(error.localizedDescription)"
          break
        }
      }
      if finished > 0 {
        status =
          "Organized \(finished) inbox \(finished == 1 ? "dump" : "dumps"): \(totals[0]) memories, \(totals[1]) new, \(totals[2]) updated, \(totals[3]) already known, \(totals[4]) to resolve. "
          + (mode == "direct" ? "Notes saved." : "Changes are in the Review Queue.")
          + " Originals are kept in _inbox/dumps/organized."
      }
      await refresh()
    }
  }
  /// Approve every pending proposal, oldest first. One whose note changed since it was proposed
  /// stays in the queue. Reports a one-line summary.
  func approveAll(then: @escaping @MainActor (String) -> Void) {
    struct Result: Decodable {
      struct Failed: Decodable { let target_path: String }
      let approved: Int
      let failed: [Failed]
    }
    Task {
      do {
        let r = try await engine.run(["proposals", "approve-all"] + guardArgs, as: Result.self)
        var summary = "Approved \(r.approved) \(r.approved == 1 ? "change" : "changes")."
        if !r.failed.isEmpty {
          summary +=
            " \(r.failed.count) stayed in the queue because \(r.failed.count == 1 ? "its note" : "their notes") changed after they were proposed: "
            + r.failed.map(\.target_path).joined(separator: ", ") + "."
        }
        await refresh()
        then(summary)
      } catch { self.error = error.localizedDescription }
    }
  }
  /// Check the vault. With `stageFixes`, also stage proposals for the problems a rule can fix.
  /// Tidy Up: stage the note-format upgrade, including re-filing anything filed under a date,
  /// then show the suggested changes in the Review Queue. Returns a sentence for the owner.
  @discardableResult func tidyUp() async -> String {
    struct Migration: Decodable { struct Staged: Decodable { let path: String }; let staged: [Staged] }
    do {
      let result = try await engine.run(["migrate"] + guardArgs, as: Migration.self)
      let notes = Set(result.staged.map(\.path)).count
      await refresh()
      guard notes > 0 else {
        status = "Your notes are already tidy."
        return status
      }
      area = .review
      status = "Suggested changes to \(notes) \(notes == 1 ? "note" : "notes"). Review them in the Review Queue; nothing changes until you approve."
      return status
    } catch {
      self.error = error.localizedDescription
      return error.localizedDescription
    }
  }

  func audit(stageFixes: Bool = false) {
    struct Report: Decodable {
      struct Staged: Decodable { let path: String }
      let stale_projects: [NoteRow]
      let findings: [Finding]
      let staged: [Staged]?
    }
    Task {
      do {
        let report = try await engine.run(
          ["audit"] + (stageFixes ? ["--stage-fixes", "true"] : []) + guardArgs, as: Report.self)
        stale = report.stale_projects
        findings = report.findings
        if let staged = report.staged {
          status =
            staged.isEmpty
            ? "Nothing to fix automatically."
            : "Staged fixes for \(staged.count) \(staged.count == 1 ? "note" : "notes") in the Review Queue."
          await refresh()
        }
        sheet = .audit
      } catch { self.error = error.localizedDescription }
    }
  }
}
extension String {
  var sha256: String { SHA256.hash(data: Data(utf8)).map { String(format: "%02x", $0) }.joined() }
}

/// Display a response only for the key and request that produced it.
struct ViewResult<Value> {
  private var key: String?
  private var generation = 0
  private var value: Value?
  mutating func begin(_ key: String?) -> Int {
    generation += 1
    self.key = key
    value = nil
    return generation
  }
  func accepts(_ token: Int) -> Bool { generation == token }
  mutating func finish(_ token: Int, value: Value?) {
    if accepts(token) { self.value = value }
  }
  func result(for key: String) -> Value? { self.key == key ? value : nil }
}
