import Foundation
import Combine

struct CodeWorkspace: Codable, Sendable, Identifiable, Equatable {
  static let key = "showCodeMode"
  static var enabled: Bool { UserDefaults.standard.bool(forKey: key) }
  struct Tree: Codable, Sendable, Equatable { let path, branch, base: String }
  struct Changes: Decodable, Sendable { let text, status, snapshot: String }
  struct Removal: Decodable, Sendable { let removed, deletedBranch: Bool }
  let id: UUID
  let vault, repository, parent: String
  let tree: Tree
  var chat: String?
  var folder: URL { URL(fileURLWithPath: tree.path, isDirectory: true) }
  func arguments(_ verb: String) -> [String] {
    ["code",verb,"--path",repository,"--parent",parent,"--id",id.uuidString,"--base",tree.base,"--vault-id",vault]
  }
  func changes(_ scope: String, file: String? = nil, backup: String? = nil) async throws -> Changes {
    var args = arguments("changes") + ["--scope", scope]
    if let file, let backup { args += ["--file",file,"--backup",backup] }
    return try await EditrEngineClient().run(args, as: Changes.self)
  }
}

/// Store workspace identities outside the chat. A saved transcript cannot supply
/// a checkout path, a branch to delete or an instruction to share the worktree.
@MainActor final class CodeLibrary: ObservableObject {
  static let shared = CodeLibrary()
  @Published private(set) var items: [CodeWorkspace] = []
  @Published var issue = ""
  private var changing = Set<UUID>()
  private var readable = true
  private var file: URL { ChatFiles.folder.deletingLastPathComponent().appendingPathComponent("Worktrees.json") }
  init() {
    guard FileManager.default.fileExists(atPath: file.path) else { return }
    do { items = try JSONDecoder().decode([CodeWorkspace].self, from: Data(contentsOf: file)) }
    catch { issue = error.localizedDescription; readable = false }
  }
  func save(_ list: [CodeWorkspace]) {
    guard readable, items != list else { return }
    do {
      try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      try JSONEncoder().encode(list).write(to: file, options: [.atomic,.completeFileProtection])
      issue = ""
      items = list
    } catch { issue = error.localizedDescription }
  }
  func bind(_ space: CodeWorkspace, chat: String) {
    guard let i = items.firstIndex(where: { $0.id == space.id }), items[i].chat == nil else { return }
    var list = items
    list[i].chat = chat
    save(list)
  }
  func available(_ space: CodeWorkspace, room: WavRRoom) -> Bool {
    space.vault == Brain.shared.vault?.id && (space.chat == nil || space.chat == room.chatID)
      && !changing.contains(space.id)
      && !Brain.shared.chat.items.contains { $0.room.workspace?.id == space.id }
  }
  func create(repo: URL, parent: URL, room: WavRRoom) async throws -> CodeWorkspace {
    guard readable, CodeWorkspace.enabled, let vault = Brain.shared.vault?.id else {
      throw EngineFailure(message: "Open a vault and enable Code mode first.")
    }
    let id = UUID()
    let source = ChatFolders.resolved(repo), destination = ChatFolders.resolved(parent)
    let tree = try await EditrEngineClient().run(["code","create","--path",source,"--parent",destination,
      "--id",id.uuidString,"--vault-id",vault], as: CodeWorkspace.Tree.self)
    let item = CodeWorkspace(id: id, vault: vault, repository: source, parent: destination, tree: tree, chat: room.chatID)
    save(items + [item])
    guard items.contains(item) else { throw EngineFailure(message: issue + " Worktree kept at " + tree.path) }
    return item
  }
  func remove(_ space: CodeWorkspace) async {
    guard !Brain.shared.chat.items.contains(where: { $0.room.workspace?.id == space.id }),
      changing.insert(space.id).inserted else { return }
    defer { changing.remove(space.id) }
    do {
      let result = try await EditrEngineClient().run(space.arguments("remove"), as: CodeWorkspace.Removal.self)
      guard result.removed else { return }
      save(items.filter { $0.id != space.id })
      if !result.deletedBranch { issue = "Kept the branch " + space.tree.branch }
    } catch { issue = error.localizedDescription }
  }
  func deleted(chat: String, vault: String) async {
    for space in items where space.chat == chat && space.vault == vault {
      await remove(space)
      if items.contains(space) {
        var kept = space
        kept.chat = nil
        let reason = issue
        save(items.map { $0.id == space.id ? kept : $0 })
        Brain.shared.status = reason + " Check Settings › Chats."
      }
    }
  }
}
