import AppKit
import Foundation

/// Snapshots of the memory folder and its history in a folder the owner chooses, such as an
/// external drive: made each day when turned on, the newest 14 kept. The engine writes and
/// restores them (`editr-engine backup`).
@MainActor final class Snapshots: ObservableObject {
  static let shared = Snapshots()
  static let keep = 14

  struct Entry: Decodable, Sendable, Identifiable {
    let file: String
    let when: String
    let bytes: Int64
    var id: String { file }
    var size: String { ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file) }
    /// "19 Dec 2026, 2:30 pm" from "2026-12-19 143005".
    var date: String {
      let parser = DateFormatter()
      parser.locale = Locale(identifier: "en_US_POSIX")
      parser.dateFormat = "yyyy-MM-dd HHmmss"
      return parser.date(from: when).map { $0.formatted(date: .abbreviated, time: .shortened) } ?? when
    }
  }

  @Published var folder: String? {
    didSet { UserDefaults.standard.set(folder, forKey: "snapshotFolder") }
  }
  @Published var daily: Bool {
    didSet { UserDefaults.standard.set(daily, forKey: "snapshotDaily") }
  }
  @Published private(set) var entries: [Entry] = []
  @Published private(set) var working = false
  @Published private(set) var issue = ""
  private var last: Date? {
    get { UserDefaults.standard.object(forKey: "snapshotLast") as? Date }
    set { UserDefaults.standard.set(newValue, forKey: "snapshotLast") }
  }

  private init() {
    folder = UserDefaults.standard.string(forKey: "snapshotFolder")
    daily = UserDefaults.standard.bool(forKey: "snapshotDaily")
  }

  /// Whether the folder is there now: an external drive may be unplugged.
  var reachable: Bool {
    guard let folder else { return false }
    var isFolder: ObjCBool = false
    return FileManager.default.fileExists(atPath: folder, isDirectory: &isFolder) && isFolder.boolValue
  }

  func choose() {
    let panel = NSOpenPanel()
    panel.canChooseFiles = false
    panel.canChooseDirectories = true
    panel.canCreateDirectories = true
    panel.prompt = "Keep Snapshots Here"
    panel.message = "Choose a folder on another disk, such as an external drive, so one failed disk can't take your memories and their snapshots."
    guard panel.runModal() == .OK, let url = panel.url else { return }
    folder = url.path
    issue = ""
  }

  func load(_ engine: EditrEngineClient) async {
    guard reachable, let folder else {
      entries = []
      return
    }
    entries = (try? await engine.run(["backup", "list", "--folder", folder], as: [Entry].self)) ?? []
  }

  func make(_ engine: EditrEngineClient) async {
    guard !working, let folder else { return }
    guard reachable else {
      issue = "\(CheckUp.tidy(folder)) isn't available. Connect its drive, or choose another folder."
      return
    }
    working = true
    defer { working = false }
    struct Made: Decodable, Sendable { let file: String }
    do {
      _ = try await engine.run(["backup", "create", "--folder", folder, "--keep", String(Self.keep)], as: Made.self)
      last = Date()
      issue = ""
    } catch {
      issue = "Couldn't make a snapshot: \(error.localizedDescription)"
    }
    await load(engine)
  }

  /// Make the day's snapshot if it's on and one is due. Quiet when the folder's drive is away.
  func runIfDue(_ engine: EditrEngineClient) async {
    guard daily, reachable, !working else { return }
    if let last, Date().timeIntervalSince(last) < 86_400 { return }
    await make(engine)
  }

  /// Unpack a snapshot into a new folder, then offer to use it as the memory folder.
  func restore(_ brain: Brain) async {
    let open = NSOpenPanel()
    open.allowedContentTypes = [.init(filenameExtension: "gz") ?? .data]
    open.directoryURL = folder.map { URL(fileURLWithPath: $0) }
    open.prompt = "Restore"
    open.message = "Choose a snapshot to restore."
    guard open.runModal() == .OK, let file = open.url else { return }
    let save = NSSavePanel()
    save.nameFieldStringValue = "Restored Memories"
    save.prompt = "Restore Here"
    save.message = "Name a new folder for the restored memories. Nothing that exists is changed."
    guard save.runModal() == .OK, let dest = save.url else { return }
    working = true
    defer { working = false }
    struct Restored: Decodable, Sendable { let folder: String; let history: String? }
    do {
      let restored = try await brain.engine.run(
        ["backup", "restore", "--file", file.path, "--dest", dest.path], as: Restored.self)
      let alert = NSAlert()
      alert.messageText = "Snapshot Restored"
      alert.informativeText = "The memories are in \(restored.folder)."
        + (restored.history.map { " Their history is beside it, in \(URL(fileURLWithPath: $0).lastPathComponent), which Git can open." } ?? "")
        + "\n\nUse the restored folder as your memory folder? Your current one stays as it is."
      alert.addButton(withTitle: "Use Restored Folder")
      alert.addButton(withTitle: "Not Now")
      if alert.runModal() == .alertFirstButtonReturn {
        brain.change(["vault", "open", "--path", restored.folder, "--name", dest.lastPathComponent])
      }
    } catch {
      issue = "Couldn't restore: \(error.localizedDescription)"
    }
  }
}
