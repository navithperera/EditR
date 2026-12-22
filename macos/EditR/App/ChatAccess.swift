import Combine
import CoreFoundation
import CryptoKit
import Darwin
import Foundation

enum ChatAccess: String, CaseIterable, Identifiable {
  case read = "Read only", ask = "Ask each time", edits = "Auto-accept edits", full = "Full access"
  var id: Self { self }
  func allowed(desktop: Bool, onAir: Bool, enabled: Bool) -> Bool {
    self == .read || (desktop && (self != .full || (enabled && !onAir)))
  }
}

/// Only documents. Never run a shell, interpret model text, or write through a
/// symlink. Resolve each component relative to a pinned directory descriptor.
struct ChatDocument {
  let path: String
  let root: String
  let bytes: Data
  let device: dev_t
  let inode: ino_t
  var source = false
  var hash: SHA256.Digest { SHA256.hash(data: bytes) }
  static func refused() -> EngineFailure {
    EngineFailure(message: "Choose an existing, visible text document up to 256 KB inside a shared folder.")
  }
  static func read(_ path: String, roots: [String], source: Bool = false) throws -> Self {
    let ext = (path as NSString).pathExtension.lowercased()
    let code = ["swift","rs","kt","java","py","js","ts","tsx","jsx","html","css","svelte","c","cpp","h","go","rb","json","toml","yaml","yml"]
    guard let root = roots.first(where: { path.hasPrefix($0 + "/") }),
      ["txt","md","markdown","csv","tsv"].contains(ext) || (source && code.contains(ext)),
      !path.unicodeScalars.contains(where: { CharacterSet.controlCharacters.contains($0) }),
      !path.utf8.contains(0), path.utf8.count <= 4096 else { throw refused() }
    return try within(path) { dir, name in
      let fd = openat(dir, name, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC)
      guard fd >= 0 else { throw refused() }
      let handle = FileHandle(fileDescriptor: fd, closeOnDealloc: true)
      var info = stat()
      guard fstat(fd, &info) == 0, (info.st_mode & S_IFMT) == S_IFREG,
        info.st_mode & 0o111 == 0, info.st_mode & S_IWUSR != 0, info.st_nlink == 1, info.st_size <= 262144,
        info.st_uid == getuid() else { throw refused() }
      let data = try handle.read(upToCount: 262145) ?? Data()
      guard data.count == info.st_size, data.count <= 262144,
        String(data: data, encoding: .utf8) != nil, !data.contains(0) else { throw refused() }
      return Self(path: path, root: root, bytes: data, device: info.st_dev, inode: info.st_ino, source: source)
    }
  }
  static func within<T>(_ path: String, _ action: (Int32, String) throws -> T) throws -> T {
    let pieces = path.dropFirst().split(separator: "/", omittingEmptySubsequences: false).map(String.init)
    guard path.hasPrefix("/"), let name = pieces.last,
      pieces.allSatisfy({ !$0.isEmpty && !$0.hasPrefix(".") && !$0.lowercased().hasSuffix(".app") })
    else { throw refused() }
    let flags = O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC
    var dir = open("/", flags)
    guard dir >= 0 else { throw refused() }
    defer { close(dir) }
    for part in pieces.dropLast() {
      let child = openat(dir, part, flags)
      guard child >= 0 else { throw refused() }
      close(dir)
      dir = child
    }
    return try action(dir, name)
  }

  func replace(with data: Data, approved: Bool) throws {
    guard approved else { throw EngineFailure(message: "The edit was declined.") }
    try Self.within(path) { dir, name in
      let temp = ".editr-" + UUID().uuidString
      let fd = openat(dir, temp, O_WRONLY | O_NOFOLLOW | O_CREAT | O_EXCL | O_CLOEXEC, mode_t(0o600))
      guard fd >= 0 else { throw Self.refused() }
      defer { _ = unlinkat(dir, temp, 0) }
      defer { Darwin.close(fd) }
      try FileHandle(fileDescriptor: fd, closeOnDealloc: false).write(contentsOf: data)
      // The new file takes the old one's place, so it keeps its tags, permissions and access list.
      let original = openat(dir, name, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC)
      guard original >= 0 else { throw Self.refused() }
      defer { Darwin.close(original) }
      var old = stat()
      guard fstat(original, &old) == 0, old.st_ino == inode, old.st_dev == device
      else { throw EngineFailure(message: "The file changed. Review it before trying again.") }
      guard fcopyfile(original, fd, nil, copyfile_flags_t(COPYFILE_XATTR | COPYFILE_ACL)) == 0,
        fchmod(fd, old.st_mode & 0o777) == 0 else {
        throw EngineFailure(message: "EditR couldn't keep this file's tags and permissions, so it left the file alone.")
      }
      let current = try Self.read(path, roots: [root], source: source)
      var info = stat()
      guard current.hash == hash, current.device == device, current.inode == inode,
        fstatat(dir, name, &info, AT_SYMLINK_NOFOLLOW) == 0, info.st_ino == inode, info.st_dev == device
      else { throw EngineFailure(message: "The file changed. Review it before trying again.") }
      guard renameat(dir, temp, dir, name) == 0 else {
        // A copied rule against deleting would also keep the temporary file.
        if let none = acl_init(1) { acl_set_fd(fd, none); acl_free(UnsafeMutableRawPointer(none)) }
        throw Self.refused()
      }
    }
  }
}

/// One endpoint per desktop-initiated CLI turn. No connection to the room's
/// invitation code, normal permissions channel, companion, or Computer Use.
@MainActor final class ChatEdits: ObservableObject {
  struct Request: Identifiable {
    let id = UUID().uuidString
    let original: ChatDocument
    let replacement: Data
  }
  struct Backup {
    let file: URL
    let path, branch: String
    let turn: Int
    let before, after: SHA256.Digest
    let expires: Date
  }
  @Published private(set) var modes: [String: ChatAccess] = [:]
  @Published private(set) var pending: Request?
  @Published private(set) var backups: [Backup] = []
  private weak var room: WavRRoom?
  private var port: CFMessagePort?
  private var token: String?
  private var results: [String: [String: String]] = [:]
  private var turn = 0
  private var roots: [String] = []
  private(set) var member: WavRRoom.Member?
  @Published private(set) var approvedReferences = Set<String>()
  private(set) var activeReferences: [ChatPlugin.Reference] = []
  var editing: Bool { mode != .read }
  func allowReference(_ reference: ChatPlugin.Reference, allowed: Bool) {
    close()
    if allowed { approvedReferences.insert(reference.id) }
    else { approvedReferences.remove(reference.id) }
  }
  func revokePlugin(_ digest: String) {
    if activeReferences.contains(where: { $0.digest == digest }) { close() }
    approvedReferences = approvedReferences.filter { !$0.hasPrefix(digest + "/") }
  }
  private var mode = ChatAccess.read
  private var expiry: Task<Void, Never>?
  static var fullEnabled: Bool { UserDefaults.standard.bool(forKey: "offerFullChatAccess") }
  static var location: URL { ChatFiles.folder.deletingLastPathComponent().appendingPathComponent("ChatBackups") }

  static func purgeExpired() {
    let files = (try? FileManager.default.contentsOfDirectory(at: location,
      includingPropertiesForKeys: [.creationDateKey])) ?? []
    for file in files where UUID(uuidString: file.lastPathComponent) != nil {
      if let created = try? file.resourceValues(forKeys: [.creationDateKey]).creationDate,
        created.timeIntervalSinceNow <= -86400 { try? FileManager.default.removeItem(at: file) }
    }
  }

  func set(_ value: ChatAccess, for member: WavRRoom.Member, in room: WavRRoom) {
    guard value.allowed(desktop: true, onAir: room.onAir, enabled: Self.fullEnabled),
      room.members.contains(member), !room.folders.isEmpty || value == .read else { return }
    if member.id == self.member?.id { close() }
    modes[member.id] = value == .read ? nil : value
  }
  func revoke() {
    close()
    modes = [:]
    approvedReferences = []
  }
  func stop() {
    revoke()
    expiry?.cancel()
    for backup in backups { try? FileManager.default.removeItem(at: backup.file) }
    backups = []
  }

  func start(_ room: WavRRoom, member: WavRRoom.Member, turn: Int) -> String? {
    guard room.computerUse == .off, room.live else { return nil }
    let access = modes[member.id] ?? .read
    let refs: [ChatPlugin.Reference] = room.onAir ? [] : ChatSnippets.shared.references.filter { approvedReferences.contains($0.id) }
    guard access.allowed(desktop: true, onAir: room.onAir, enabled: Self.fullEnabled),
      access != .read ? !room.folders.isEmpty : !refs.isEmpty else { return nil }
    close()
    let key = UUID().uuidString.lowercased()
    var context = CFMessagePortContext(version: 0, info: Unmanaged.passUnretained(self).toOpaque(),
      retain: nil, release: nil, copyDescription: nil)
    let callback: CFMessagePortCallBack = { _, _, packet, info in
      guard let packet, let info else { return nil }
      let bytes = packet as Data
      let broker = Unmanaged<ChatEdits>.fromOpaque(info).takeUnretainedValue()
      let data = MainActor.assumeIsolated {
        broker.receive(bytes)
      }
      return Unmanaged.passRetained(data as CFData)
    }
    var existing = DarwinBoolean(false)
    guard let port = CFMessagePortCreateLocal(nil, "com.editr.usr.\(key)" as CFString, callback, &context, &existing),
      !existing.boolValue, let source = CFMessagePortCreateRunLoopSource(nil, port, 0) else { return nil }
    self.port = port
    self.room = room
    self.member = member
    self.turn = turn
    roots = room.folders.map(\.path)
    activeReferences = refs
    mode = access
    token = key
    CFRunLoopAddSource(CFRunLoopGetMain(), source, .commonModes)
    return key
  }
  func close(_ key: String? = nil) {
    guard key == nil || key == token else { return }
    if let port { CFMessagePortInvalidate(port) }
    port = nil
    token = nil
    activeReferences = []
    mode = .read
    member = nil
    pending = nil
    results = [:]
    roots = []
  }

  private func permitted() -> [String] {
    guard let room, let member, room.members.contains(member), room.live,
      room.computerUse == .off, room.transcript.last?.id == turn || room.transcript.last(where: { $0.kind == .owner })?.id == turn,
      modes[member.id] == mode, mode.allowed(desktop: true, onAir: room.onAir, enabled: Self.fullEnabled)
    else { return [] }
    return Self.validRoots(room).filter { roots.contains($0) }
  }
  private static func validRoots(_ room: WavRRoom) -> [String] {
    guard let config = Brain.shared.config else { return [] }
    return room.folders.filter {
      ChatFolders.resolved($0) == $0.path && ChatFolders.refusal($0, vaults: config.vaults.map(\.path)) == nil
    }.map(\.path)
  }
  func receive(_ bytes: Data) -> Data {
    func encode(_ value: [String: Any]) -> Data { (try? JSONSerialization.data(withJSONObject: value)) ?? Data() }
    guard bytes.count < 600000, port != nil,
      let obj = (try? JSONSerialization.jsonObject(with: bytes)) as? [String: Any] else { return Data() }
    let id = obj["id"] as? String ?? ""
    switch obj["action"] as? String {
    case "start":
      do {
        if obj["tool"] as? String == "chat_lookup" {
          guard let room, room.live, !room.onAir, room.computerUse == .off, let member, room.members.contains(member),
            room.transcript.last(where: { $0.kind == .owner })?.id == turn, results.count < 8,
            let name = (obj["args"] as? [String:String])?["name"],
            let ref = activeReferences.first(where: { $0.name == name }),
            approvedReferences.contains(ref.id), ChatSnippets.shared.references.contains(ref) else {
            throw EngineFailure(message: "Reference access ended.")
          }
          let key = UUID().uuidString
          results[key] = ["text":ref.text]
          return encode(["id":key])
        }
        guard editing, pending == nil, results.count < 8, obj["tool"] as? String == "chat_edit",
          let args = obj["args"] as? [String: String], let path = args["path"], let text = args["text"],
          text.utf8.count <= 262144, !text.utf8.contains(0) else { throw ChatDocument.refused() }
        let request = Request(original: try ChatDocument.read(path, roots: permitted(), source: room?.workspace != nil && CodeWorkspace.enabled), replacement: Data(text.utf8))
        pending = request
        if mode == .edits || mode == .full { decide(request.id, allow: true) }
        return encode(["id":request.id])
      } catch {
        let key = UUID().uuidString
        if results.count < 8 { results[key] = ["error":error.localizedDescription] }
        return encode(["id":key])
      }
    case "cancel":
      if pending?.id == id { pending = nil }
      results[id] = nil
      return encode(["ok":true])
    case "status":
      if pending?.id == id { return encode(["done":false]) }
      if let result = results.removeValue(forKey: id) {
        var answer: [String: Any] = result
        answer["done"] = true
        return encode(answer)
      }
      fallthrough
    default: return encode(["done":true, "error":"This action is unavailable."])
    }
  }

  func decide(_ id: String, allow: Bool) {
    guard let request = pending, request.id == id else { return }
    pending = nil
    let doc = request.original
    guard allow, permitted().contains(doc.root), let room else {
      results[id] = ["error":"The edit was declined."]
      return
    }
    do {
      let folder = Self.location
      try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true,
        attributes: [.posixPermissions: 0o700])
      let copy = folder.appendingPathComponent(UUID().uuidString)
      try doc.bytes.write(to: copy, options: .withoutOverwriting)
      do { try doc.replace(with: request.replacement, approved: allow) }
      catch { try? FileManager.default.removeItem(at: copy); throw error }
      backups.append(Backup(file: copy, path: doc.path, branch: room.branch, turn: turn, before: doc.hash,
        after: SHA256.hash(data: request.replacement), expires: .now.addingTimeInterval(86400)))
      expire()
      results[id] = ["text":"Saved \(doc.path)"]
    } catch { results[id] = ["error":error.localizedDescription] }
  }

  private func expire() {
    expiry?.cancel()
    let now = Date.now
    for backup in backups where backup.expires <= now { try? FileManager.default.removeItem(at: backup.file) }
    backups.removeAll { $0.expires <= now }
    if let date = backups.first?.expires {
      expiry = Task { [weak self] in
        do { try await Task.sleep(for: .seconds(max(1,date.timeIntervalSinceNow))) } catch { return }
        self?.expire()
      }
    }
  }
  func restore(_ room: WavRRoom, branch: String, from turn: Int) throws {
    let roots = Self.validRoots(room)
    for backup in backups.reversed() where backup.branch == branch && backup.turn >= turn && backup.expires > .now {
      let doc = try ChatDocument.read(backup.path, roots: roots, source: room.workspace != nil && CodeWorkspace.enabled)
      let original = try Data(contentsOf: backup.file)
      guard doc.hash == backup.after, SHA256.hash(data: original) == backup.before else {
        throw EngineFailure(message: "Restore stopped. \(backup.path) changed after the edit.")
      }
      try doc.replace(with: original, approved: true)
      try? FileManager.default.removeItem(at: backup.file)
      backups.removeAll { $0.file == backup.file }
    }
  }
}
