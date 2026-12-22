import CryptoKit
import Foundation

/// Which AI reorganizes memories: one AI with its model and effort, or the MixR council.
struct ReorganizeChoice: Codable, Equatable, Sendable {
  var member: MixRMember
  var council = false
  var name: String { council ? "MixR council" : member.name }
}

/// What the AI proposes for the chosen notes, shown before anything is written.
struct ReorganizePlan: Codable, Sendable, Equatable {
  struct Change: Identifiable, Codable, Sendable, Equatable {
    let path: String
    /// The note now; nil for a note the AI creates.
    let before: String?
    /// The AI's version; nil when it deletes the note.
    let after: String?
    var id: String { path }
    var kind: String { before == nil ? "New" : after == nil ? "Deleted" : "Changed" }
  }
  var changes: [Change]
  var summary: String
  /// Changes the AI suggested outside the chosen notes, which are left alone.
  var skipped: [String] = []
}

/// Building the AI's instructions and reading its reply. Writing happens in the engine, which
/// keeps a backup for a day.
enum Reorganizer {
  static let folders = ["profile/", "projects/", "knowledge/", "journal/"]
  /// Apple Intelligence's context is small; larger requests go to another AI.
  static let appleLimit = 9000

  /// A name that is only a date, such as 2026-11-28, 2026-03 or 2026. Matches the engine's rule.
  static func isDateLike(_ name: String) -> Bool {
    name.range(of: #"^\d{4}([-_./]\d{1,2}){0,2}$"#, options: .regularExpression) != nil
  }

  static func hash(_ text: String) -> String {
    SHA256.hash(data: Data(text.utf8)).map { String(format: "%02x", $0) }.joined()
  }

  static func prompt(instruction: String, notes: [(path: String, raw: String)]) -> String {
    let files = notes.map { "=== \($0.path) ===\n\($0.raw)" }.joined(separator: "\n\n")
    return """
      You are reorganizing notes in the owner's memory folder, following the owner's instruction.

      The owner's instruction:
      \(instruction)

      Rules:
      - Keep every fact unless the instruction says to remove it. Don't add facts that aren't in the notes.
      - Each note is Markdown with YAML frontmatter between --- lines. Keep its frontmatter fields \
      (title, type, sensitivity, dates and so on) unless the instruction asks to change them.
      - Some facts end with a tag in italics such as _(chatgpt · learned 2026-03 · personal)_. Keep each tag \
      exactly as written, on the same line as its fact.
      - Notes live in profile/, projects/, knowledge/ or journal/ with lowercase-hyphenated .md names. \
      New notes go in those folders too. Link related notes with [[note name]] where it helps.
      - A date is never a category, branch, heading or note name; keep dates in each fact's tag.
      - Change, create or delete only these notes.

      Reply with one JSON object and nothing else:
      {"summary": "one or two sentences on what you changed", \
      "notes": [{"path": "folder/name.md", "content": "the complete new file"}], \
      "delete": ["folder/name.md"]}
      List only notes that change or are new.

      The notes:
      \(files)
      """
  }

  struct Failure: LocalizedError {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
  }

  /// Read the AI's JSON, keeping only changes to valid memory paths and deletions of chosen notes.
  static func parse(_ reply: String, notes: [(path: String, raw: String)], existing: Set<String>) throws -> ReorganizePlan {
    guard let start = reply.firstIndex(of: "{"), let end = reply.lastIndex(of: "}"), start < end,
      let object = try? JSONSerialization.jsonObject(with: Data(reply[start...end].utf8)) as? [String: Any]
    else {
      throw Failure("The AI didn't reply in the expected format. Try again, or choose another AI in More.")
    }
    let chosen = Dictionary(notes.map { ($0.path, $0.raw) }, uniquingKeysWith: { a, _ in a })
    var changes: [ReorganizePlan.Change] = []
    var skipped: [String] = []
    var seen = Set<String>()
    func valid(_ path: String) -> Bool {
      folders.contains { path.hasPrefix($0) } && path.hasSuffix(".md") && !path.contains("..")
        && !path.split(separator: "/").contains { $0.hasPrefix(".") || $0.hasPrefix("_") }
    }
    for item in object["notes"] as? [[String: Any]] ?? [] {
      guard let path = (item["path"] as? String)?.trimmingCharacters(in: .whitespaces),
        let content = item["content"] as? String, !seen.contains(path)
      else { continue }
      // Overwriting a note the AI wasn't shown would lose what's in it.
      // A new note is never named for a date.
      let stem = (path as NSString).lastPathComponent.replacingOccurrences(of: ".md", with: "")
      let dated = chosen[path] == nil && isDateLike(stem)
      guard valid(path), !dated, chosen[path] != nil || !existing.contains(path) else {
        skipped.append(path)
        continue
      }
      seen.insert(path)
      if chosen[path] == content { continue }
      changes.append(.init(path: path, before: chosen[path], after: content))
    }
    for path in object["delete"] as? [String] ?? [] where !seen.contains(path) {
      guard let before = chosen[path] else {
        skipped.append(path)
        continue
      }
      seen.insert(path)
      changes.append(.init(path: path, before: before, after: nil))
    }
    return ReorganizePlan(
      changes: changes, summary: (object["summary"] as? String ?? "").trimmingCharacters(in: .whitespacesAndNewlines),
      skipped: skipped)
  }

  /// The engine's input for a plan: each note's new content, checked against what the AI was shown.
  static func applyInput(_ plan: ReorganizePlan, instruction: String, ai: String, kind: String = "reorganize") throws -> String {
    let changes = plan.changes.map { c -> [String: Any] in
      ["path": c.path, "base_sha256": c.before.map(hash) ?? "absent", "content": c.after.map { $0 as Any } ?? NSNull()]
    }
    let data = try JSONSerialization.data(withJSONObject: ["prompt": instruction, "ai": ai, "kind": kind, "changes": changes])
    return String(decoding: data, as: UTF8.self)
  }
}

/// A reorganization that can still be undone.
struct ReorganizeBackup: Decodable, Identifiable, Sendable, Equatable {
  let id, created, expires, prompt, ai: String
  /// "reorganize" or "dream".
  var kind: String? = nil
  let paths: [String]
  var expiryDate: Date? { ISO8601DateFormatter().date(from: expires) }
}

/// The reorganize feature's state. It lives in Brain so a long AI request survives closing the sheet.
@MainActor final class ReorganizeSession: ObservableObject {
  enum Phase: Equatable {
    case choosing
    case working(Date)
    case preview(ReorganizePlan)
    case applied(ReorganizeBackup)
  }
  @Published var phase = Phase.choosing
  @Published var selected = Set<String>()
  @Published var instruction = ""
  @Published var choice: ReorganizeChoice? { didSet { save() } }
  @Published var backups: [ReorganizeBackup] = []
  @Published var issue = ""
  /// The council's latest step, while it works.
  @Published var progress = ""
  private var task: Task<Void, Never>?

  init() {
    choice = UserDefaults.standard.data(forKey: "reorganizeAI").flatMap { try? JSONDecoder().decode(ReorganizeChoice.self, from: $0) }
  }
  private func save() {
    if let data = try? JSONEncoder().encode(choice) { UserDefaults.standard.set(data, forKey: "reorganizeAI") }
  }

  /// A mid-level AI by default: Claude Sonnet, else Codex at medium effort, else Apple Intelligence.
  static func defaultChoice(_ tools: [AICommand.Tool]) -> ReorganizeChoice {
    if tools.contains(where: { $0.kind == .claude }) {
      return ReorganizeChoice(member: MixRMember(engine: .claude, model: "sonnet", effort: "medium"))
    }
    if tools.contains(where: { $0.kind == .codex }) {
      return ReorganizeChoice(member: MixRMember(engine: .codex, model: MixRCatalog.codexDefaultModel(), effort: "medium"))
    }
    return ReorganizeChoice(member: MixRMember(engine: .apple))
  }

  func prepare(_ brain: Brain) async {
    if brain.mixr.tools.isEmpty { await brain.mixr.load() }
    if choice == nil { choice = Self.defaultChoice(brain.mixr.tools) }
    await loadBackups(brain)
  }

  /// Lists what can be undone; the engine deletes backups older than a day as it does.
  func loadBackups(_ brain: Brain) async {
    backups = (try? await brain.engine.run(["reorganize", "list"] + brain.guardArgs, as: [ReorganizeBackup].self)) ?? []
  }

  func start(_ brain: Brain) {
    guard var choice, !selected.isEmpty,
      !instruction.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    else { return }
    issue = ""
    progress = ""
    if ModelRouting.shared.offline, !choice.council, choice.member.engine.command != nil {
      choice = ReorganizeChoice(member: MixRMember(engine: .apple))
    }
    phase = .working(.now)
    let paths = selected.sorted()
    let instruction = instruction
    task = Task {
      do {
        struct Snapshot: Decodable { let raw: String? }
        var notes: [(path: String, raw: String)] = []
        for p in paths {
          let s = try await brain.engine.run(["note", "snapshot", "--path", p] + brain.guardArgs, as: Snapshot.self)
          if let raw = s.raw { notes.append((p, raw)) }
        }
        let prompt = Reorganizer.prompt(instruction: instruction, notes: notes)
        let reply: String
        if choice.council {
          let mixr = brain.mixr
          let seats = mixr.seats()
          guard !seats.isEmpty else { throw Reorganizer.Failure("Turn on at least one member in MixR first.") }
          let room = brain.wavr
          if !room.live { room.start() }
          room.councilPost(sender: WavRRoom.ownerName, message: "Reorganize \(notes.count) notes: \(instruction)", owner: true)
          let council = MixRCouncil(
            seats: seats, budget: mixr.budget, leadership: mixr.leadership,
            onEvent: { event in
              self.progress = event.role == .system ? event.text : "\(event.speaker) · round \(event.round)"
              room.councilPost(sender: event.role == .system ? "MixR" : event.speaker + " · MixR", message: event.text)
            })
          reply = await council.run(question: prompt, context: "").answer
        } else {
          guard let seat = brain.mixr.seat(for: choice.member) else {
            throw Reorganizer.Failure("\(choice.name) isn't available on this Mac. Choose another AI in More.")
          }
          if choice.member.engine == .apple && prompt.count > Reorganizer.appleLimit {
            throw Reorganizer.Failure(
              "That's too much for Apple Intelligence at once. Choose fewer or shorter notes, or another AI in More.")
          }
          reply = try await seat.reply(prompt)
        }
        try Task.checkCancellation()
        let plan = try Reorganizer.parse(reply, notes: notes, existing: Set(brain.notes.map(\.path)))
        guard !plan.changes.isEmpty else {
          throw Reorganizer.Failure(plan.summary.isEmpty ? "The AI didn't suggest any changes." : plan.summary)
        }
        phase = .preview(plan)
      } catch is CancellationError {
        phase = .choosing
      } catch {
        if Task.isCancelled { return }
        issue = error.localizedDescription
        phase = .choosing
      }
    }
  }
  func cancel() {
    task?.cancel()
    task = nil
    phase = .choosing
  }

  func apply(_ plan: ReorganizePlan, _ brain: Brain) async {
    issue = ""
    do {
      let input = try Reorganizer.applyInput(plan, instruction: instruction, ai: choice?.name ?? "AI")
      let backup = try await brain.engine.run(
        ["reorganize", "apply", "--content-stdin"] + brain.guardArgs, input: input, as: ReorganizeBackup.Applied.self)
      // Close a changed note so the editor doesn't save over the new version.
      if let open = brain.selection, plan.changes.contains(where: { $0.path == open }) { brain.selection = nil }
      await brain.refresh()
      await loadBackups(brain)
      phase = .applied(backups.first { $0.id == backup.id } ?? ReorganizeBackup(
        id: backup.id, created: backup.created, expires: backup.expires, prompt: instruction, ai: choice?.name ?? "AI",
        paths: backup.paths))
      selected = []
      instruction = ""
    } catch {
      issue = error.localizedDescription
    }
  }

  /// Put the notes back. Returns the engine's message when notes changed since; `force` reverts anyway.
  @discardableResult
  func revert(_ backup: ReorganizeBackup, force: Bool = false, _ brain: Brain) async -> String? {
    issue = ""
    do {
      struct Reverted: Decodable { let reverted: Int }
      _ = try await brain.engine.run(
        ["reorganize", "revert", "--id", backup.id] + (force ? ["--force", "true"] : []) + brain.guardArgs,
        as: Reverted.self)
      if let open = brain.selection, backup.paths.contains(open) { brain.selection = nil }
      await brain.refresh()
      await loadBackups(brain)
      if case .applied(let b) = phase, b.id == backup.id { phase = .choosing }
      return nil
    } catch {
      let message = error.localizedDescription
      if message.contains("Changed since") { return message }
      issue = message
      return nil
    }
  }

  func keep(_ backup: ReorganizeBackup, _ brain: Brain) async {
    struct Discarded: Decodable { let discarded: Bool }
    _ = try? await brain.engine.run(["reorganize", "discard", "--id", backup.id] + brain.guardArgs, as: Discarded.self)
    await loadBackups(brain)
  }
}

extension ReorganizeBackup {
  struct Applied: Decodable, Sendable {
    let id, created, expires: String
    let paths: [String]
  }
}
