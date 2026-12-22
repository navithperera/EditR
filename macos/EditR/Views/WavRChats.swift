import AppKit
import SwiftUI

/// A saved WavR chat as the engine lists it.
struct SavedChat: Decodable, Identifiable, Hashable, Sendable {
  let id, title, project, path, created, updated: String
  let posts: Int
  let participants: [String]
  var pinned: Bool? = nil
  var pins: [Int]? = nil
  var branch: String? = nil
  var branches: [String]? = nil
}
/// A saved chat with its messages.
struct SavedChatContent: Decodable, Sendable {
  struct Message: Decodable, Sendable {
    let id: Int
    let sender, message, date, kind: String
    var attachments: [ChatAttachment]? = nil
    /// Said in Live voice.
    var spoken: Bool? = nil
    var answer_to: Int? = nil
    var original: String? = nil
    var usage: ReplyUsage? = nil
    var helpers: [ChatHelper]? = nil
  }
  let id, title, project, path, updated: String
  let messages: [Message]
  var pinned: Bool? = nil
  var pins: [Int]? = nil
  var branch: String? = nil
  var branches: [String]? = nil
  /// Folders the chat's AIs could read, offered again when it's continued.
  var folders: [String]? = nil
  /// The AIs EditR ran in the chat, brought back when it's continued.
  var members: [Member]? = nil

  /// An AI from the chat: its app or model, settings, and its own conversation to resume.
  struct Member: Decodable, Sendable, Equatable {
    let name, engine: String
    var model: String? = nil
    var effort: String? = nil
    var search: Bool? = nil
    var session: String? = nil
    var folder: String? = nil
    var cleared_through: Int? = nil
  }
}

/// Saved WavR chats, kept in `_chats/` in the memory folder and grouped into projects.
@MainActor final class WavRLibrary: ObservableObject {
  @Published private(set) var chats: [SavedChat] = []
  private var brain: Brain { Brain.shared }

  /// Project names in use, alphabetically.
  var projects: [String] { Set(chats.map(\.project)).filter { !$0.isEmpty && $0 != HandsFree.historyProject }.sorted() }
  /// The chats in the chat list: every saved chat except Go Live's sessions.
  var listed: [SavedChat] { chats.filter { !HandsFree.isHistory($0) } }
  /// Go Live's saved sessions, for Settings › History.
  var goLiveHistory: [SavedChat] { chats.filter(HandsFree.isHistory) }

  func reload() async {
    guard brain.vault != nil else {
      chats = []
      return
    }
    do {
      chats = try await brain.engine.run(["chats", "list"] + brain.guardArgs, as: [SavedChat].self)
    } catch { brain.error = error.localizedDescription }
  }
  /// A saved chat's messages and AIs.
  func content(_ id: String, branch: String? = nil) async -> SavedChatContent? {
    do {
      return try await brain.engine.run(["chats", "read", "--id", id, "--originals", "desktop"] + (branch.map { ["--branch", $0] } ?? []) + brain.guardArgs, as: SavedChatContent.self)
    } catch {
      brain.error = error.localizedDescription
      return nil
    }
  }
  /// Opens a saved chat to carry on, with its AIs back and remembering it, as any chat.
  func open(_ id: String, in hub: ChatHub) async {
    if let open = hub.items.first(where: { $0.room.chatID == id }) {
      hub.selected = open.id
      return
    }
    if let content = await content(id) { hub.resume(content) }
  }
  /// Save the room's chat, updating the chat it continues. Returns false when saving failed.
  func save(_ room: WavRRoom, title: String, project: String) async -> Bool {
    struct Saved: Decodable { let id: String }
    var input: [String: Any] = ["title": title, "project": project, "posts": room.savedMessages,
      "branch": room.branch, "pins": room.pins.sorted(), "pinned": room.pinned]
    if !room.folders.isEmpty, room.workspace == nil { input["folders"] = room.folders.map(\.path) }
    if !room.members.isEmpty { input["members"] = room.savedMembers }
    if let id = room.chatID { input["id"] = id }
    do {
      let data = try JSONSerialization.data(withJSONObject: input)
      let saved = try await brain.engine.run(
        ["chats", "save", "--content-stdin"] + brain.guardArgs,
        input: String(decoding: data, as: UTF8.self), as: Saved.self)
      room.chatID = saved.id
      if let space = room.workspace { CodeLibrary.shared.bind(space, chat: saved.id) }
      room.chatTitle = title
      room.chatProject = project
      await reload()
      return true
    } catch {
      brain.error = error.localizedDescription
      return false
    }
  }
  /// Delete saved chats, as in Settings › History, and close any of them that are open.
  func delete(_ ids: [String]) async {
    for id in ids {
      let vault = brain.vault?.id
      do {
        _ = try await brain.engine.run(["chats", "delete", "--id", id] + brain.guardArgs, as: Ignored.self)
      } catch {
        brain.error = error.localizedDescription
        continue
      }
      if let open = brain.chat.items.first(where: { $0.room.chatID == id }) {
        open.room.stop()
        brain.chat.close(open)
      }
      if let vault, CodeWorkspace.enabled { await CodeLibrary.shared.deleted(chat: id, vault: vault) }
    }
    await reload()
    // Their files' copies go once nothing else uses them.
    await ChatFiles.cleanUp(brain)
  }
  /// Pinning a closed chat must never start a room or load its AI sessions.
  func togglePin(_ chat: SavedChat) {
    if let open = brain.chat.items.first(where: { $0.room.chatID == chat.id }) {
      open.room.pin()
      return
    }
    guard let vault = brain.vault?.id else { return }
    let pinned = chat.pinned != true
    Task {
      guard brain.vault?.id == vault else { return }
      await change(["pin", "--id", chat.id, "--pinned", String(pinned)])
    }
  }
  func change(_ args: [String]) async {
    do {
      _ = try await brain.engine.run(["chats"] + args + brain.guardArgs, as: Ignored.self)
      await reload()
      // A deleted chat that was open closes, so saving as it goes doesn't bring it back.
      if args.first == "delete", let id = args.firstIndex(of: "--id").map({ args[$0 + 1] }),
        let open = brain.chat.items.first(where: { $0.room.chatID == id })
      {
        open.room.stop()
        brain.chat.close(open)
      }
      // Open chats take a new name or project too, so their next save keeps it.
      for item in brain.chat.items {
        guard let saved = chats.first(where: { $0.id == item.room.chatID }) else { continue }
        item.room.chatTitle = saved.title
        item.room.chatProject = saved.project
      }
    } catch { brain.error = error.localizedDescription }
  }
  private struct Ignored: Decodable {}
}

/// Asks for a title and project, then saves the room's chat. When ending, it can also end the
/// room without saving.
struct SaveChatSheet: View {
  let ending: Bool
  @ObservedObject var room: WavRRoom
  @ObservedObject var library: WavRLibrary
  @Environment(\.dismiss) private var dismiss
  @State private var title = ""
  @State private var project = ""
  @State private var newProject = ""
  @State private var saving = false
  private static let newTag = "\u{0}new"
  var body: some View {
    VStack(spacing: 0) {
      Form {
        Section {
          TextField("Title", text: $title, prompt: Text("What was this chat about?"))
          Picker("Project", selection: $project) {
            Text("No project").tag("")
            ForEach(library.projects, id: \.self) { Text($0).tag($0) }
            Divider()
            Text("New project…").tag(Self.newTag)
          }
          if project == Self.newTag {
            TextField("New project", text: $newProject, prompt: Text("Name the project"))
          }
        } header: {
          Text(ending ? "Save this chat before ending?" : "Save this chat").editrFont(.title3, weight: .bold)
        } footer: {
          Text(
            (room.chatID != nil ? "This updates the chat you continued. " : "")
              + "Saved chats go in the _chats folder of your memory folder. AIs can't read them through EditR. Click it in the chat list to carry on."
          )
        }
      }
      .formStyle(.grouped).scrollDisabled(true).fixedSize(horizontal: false, vertical: true)
      HStack {
        if ending {
          Button("End Without Saving", role: .destructive) {
            room.stop()
            dismiss()
          }.help("End the room and erase this chat")
        }
        Spacer()
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Button(ending ? "Save and End" : "Save") {
          saving = true
          Task {
            let name = project == Self.newTag ? newProject.trimmingCharacters(in: .whitespaces) : project
            if await library.save(room, title: title.trimmingCharacters(in: .whitespaces), project: name) {
              if ending { room.stop() }
              dismiss()
            }
            saving = false
          }
        }
        .keyboardShortcut(.defaultAction)
        .disabled(
          saving || title.trimmingCharacters(in: .whitespaces).isEmpty
            || (project == Self.newTag && newProject.trimmingCharacters(in: .whitespaces).isEmpty))
      }.padding([.horizontal, .bottom], 20)
    }
    .frame(width: 460).editrCanvas()
    .onAppear {
      title = room.chatTitle.isEmpty ? Self.suggestedTitle(room) : room.chatTitle
      project = room.chatProject
    }
  }
  /// The first words of the owner's first message, or the date.
  static func suggestedTitle(_ room: WavRRoom) -> String {
    if let first = room.transcript.first(where: { $0.kind == .owner })?.message {
      let words = first.split(whereSeparator: \.isWhitespace).prefix(7).joined(separator: " ")
      return words.trimmingCharacters(in: .punctuationCharacters)
    }
    return "Chat on " + Date.now.formatted(date: .abbreviated, time: .shortened)
  }
}

/// When a chat was last saved, for the list.
enum ChatDates {
  static func when(_ iso: String) -> String {
    guard let date = try? Date(iso, strategy: .iso8601) else { return iso }
    return date.formatted(.relative(presentation: .named))
  }
}

/// Rename, move, reveal and delete actions for one saved chat, as a menu.
struct ChatActions: View {
  let chat: SavedChat
  @ObservedObject var library: WavRLibrary
  @State private var renaming = false
  @State private var newTitle = ""
  @State private var newProject = false
  @State private var projectName = ""
  @State private var deleting = false
  var body: some View {
    Menu {
      ChatMenuItems(chat: chat, library: library, renaming: $renaming, newTitle: $newTitle,
        newProject: $newProject, projectName: $projectName, deleting: $deleting)
    } label: {
      Image(systemName: "ellipsis.circle")
    }
    .menuStyle(.borderlessButton).fixedSize()
    .help("Pin, rename, move or delete this chat")
    .modifier(ChatPrompts(chat: chat, library: library, renaming: $renaming, newTitle: $newTitle,
      newProject: $newProject, projectName: $projectName, deleting: $deleting))
  }
}

/// The menu commands for a saved chat, shared by its context menu and its actions menu.
struct ChatMenuItems: View {
  let chat: SavedChat
  @ObservedObject var library: WavRLibrary
  @Binding var renaming: Bool
  @Binding var newTitle: String
  @Binding var newProject: Bool
  @Binding var projectName: String
  @Binding var deleting: Bool
  var body: some View {
    Button(chat.pinned == true ? "Unpin Chat" : "Pin Chat", systemImage: "pin") {
      library.togglePin(chat)
    }
    Button("Rename…", systemImage: "pencil") {
      newTitle = chat.title
      renaming = true
    }
    Menu("Move to Project") {
      Button("No Project") { Task { await library.change(["move", "--id", chat.id, "--project", ""]) } }
        .disabled(chat.project.isEmpty)
      ForEach(library.projects, id: \.self) { name in
        Button(name) { Task { await library.change(["move", "--id", chat.id, "--project", name]) } }
          .disabled(name == chat.project)
      }
      Divider()
      Button("New Project…") {
        projectName = ""
        newProject = true
      }
    }
    Button("Show in Finder", systemImage: "folder") {
      if let root = Brain.shared.vault?.path {
        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: root).appendingPathComponent(chat.path)])
      }
    }
    Divider()
    Button("Delete", systemImage: "trash", role: .destructive) { deleting = true }
  }
}

/// The rename, new-project and delete prompts for a saved chat.
struct ChatPrompts: ViewModifier {
  let chat: SavedChat
  @ObservedObject var library: WavRLibrary
  @Binding var renaming: Bool
  @Binding var newTitle: String
  @Binding var newProject: Bool
  @Binding var projectName: String
  @Binding var deleting: Bool
  func body(content: Content) -> some View {
    content
      .alert("Rename chat", isPresented: $renaming) {
        TextField("Title", text: $newTitle)
        Button("Rename") { Task { await library.change(["rename", "--id", chat.id, "--title", newTitle]) } }
          .disabled(newTitle.trimmingCharacters(in: .whitespaces).isEmpty)
        Button("Cancel", role: .cancel) {}
      }
      .alert("Move to a new project", isPresented: $newProject) {
        TextField("Project name", text: $projectName)
        Button("Move") { Task { await library.change(["move", "--id", chat.id, "--project", projectName]) } }
          .disabled(projectName.trimmingCharacters(in: .whitespaces).isEmpty)
        Button("Cancel", role: .cancel) {}
      }
      // Asked as an alert with Cancel and Delete, as Claude Code asks before deleting a session.
      .alert("Delete chat?", isPresented: $deleting) {
        Button("Cancel", role: .cancel) {}
        Button("Delete", role: .destructive) { Task { await library.change(["delete", "--id", chat.id]) } }
      } message: {
        Text("\u{201C}\(chat.title)\u{201D} will be moved to the Trash, where you can still recover it.")
      }
  }
}

/// Saved chats in projects, a section for each, after the chat list's Recents.
struct SavedChatList: View {
  let chats: [SavedChat]
  @ObservedObject var library: WavRLibrary
  @ObservedObject var hub: ChatHub
  @State private var renamingProject: String?
  @State private var projectName = ""
  @AppStorage("chatGroupOrder") private var preferences = Data()
  private var vault: String { Brain.shared.vault?.id ?? "" }
  private var allGroups: [String: ChatGroups] {
    (try? JSONDecoder().decode([String: ChatGroups].self, from: preferences)) ?? [:]
  }
  private func update(_ change: (inout ChatGroups) -> Void) {
    var all = allGroups
    change(&all[vault, default: ChatGroups()])
    if let data = try? JSONEncoder().encode(all) { preferences = data }
  }
  var body: some View {
    let groups = Dictionary(grouping: chats.filter { !$0.project.isEmpty }, by: \.project)
    let saved = allGroups[vault] ?? ChatGroups()
    let ordered = saved.arranged(library.projects)
    ForEach(ordered.filter { groups[$0] != nil }, id: \.self) { name in
      let folded = saved.collapsed.contains(name)
      let pinned = saved.pinned.contains(name)
      let index = ordered.firstIndex(of: name) ?? 0
      Section {
        if !folded {
          ForEach(groups[name] ?? []) { chat in
            ChatRow(chat: chat, library: library, hub: hub)
          }
        }
      } header: {
        Button {
          update { $0.collapsed.formSymmetricDifference([name]) }
        } label: {
          Label(name, systemImage: pinned ? "pin.fill" : (folded ? "folder" : "folder.fill"))
        }.buttonStyle(.plain)
          .dropDestination(for: String.self) { ids, _ in
            guard ids.count == 1, let id = ids.first,
              library.listed.contains(where: { $0.id == id && $0.project != name }) else { return false }
            Task { await library.change(["move", "--id", id, "--project", name]) }
            return true
          }
          .contextMenu {
            Button(pinned ? "Unpin Project" : "Pin Project") {
              update { $0.pinned.formSymmetricDifference([name]) }
            }
            Button("Move Up") {
              update { $0.order = ordered; $0.order.swapAt(index, index - 1) }
            }.disabled(index == 0 || saved.pinned.contains(ordered[index - 1]) != pinned)
            Button("Move Down") {
              update { $0.order = ordered; $0.order.swapAt(index, index + 1) }
            }.disabled(index + 1 == ordered.count || saved.pinned.contains(ordered[index + 1]) != pinned)
            Button("Rename Project…", systemImage: "pencil") {
              projectName = name
              renamingProject = name
            }
          }
      }
    }
    .alert(
      "Rename project",
      isPresented: Binding(get: { renamingProject != nil }, set: { if !$0 { renamingProject = nil } })
    ) {
      TextField("Project name", text: $projectName)
      Button("Rename") {
        if let from = renamingProject {
          Task { await library.change(["rename-project", "--from", from, "--to", projectName]) }
        }
      }
      Button("Cancel", role: .cancel) {}
    } message: {
      Text("Every chat in the project moves to the new name.")
    }
  }
}

/// A chat in the list, as in Claude Code: its title on one line, with a mark while it's working;
/// when it last changed is in its help. Hovering shows × to delete it, after asking.
struct ChatRow: View {
  let chat: SavedChat
  @ObservedObject var library: WavRLibrary
  @ObservedObject var hub: ChatHub
  @Environment(\.accessibilityReduceMotion) private var reduced
  @State private var renaming = false
  @State private var newTitle = ""
  @State private var newProject = false
  @State private var projectName = ""
  @State private var deleting = false
  @State private var hovering = false
  var body: some View {
    let open = hub.items.first { $0.room.chatID == chat.id }
    let selected = open != nil && open?.id == hub.shown?.id
    HStack(spacing: 8) {
      if chat.pinned == true { Image(systemName: "pin.fill").accessibilityLabel("Pinned") }
      Text(open?.title ?? chat.title).lineLimit(1).truncationMode(.tail)
        .help(subtitle(open))
      if open?.busy == true {
        Image(systemName: "ellipsis").symbolEffect(.variableColor.iterative, options: .repeating, isActive: !reduced)
          .foregroundStyle(.secondary).accessibilityLabel(subtitle(open))
      }
      Spacer(minLength: 0)
      // A ⋯ menu on hover, as in Claude Code: the same items as the right-click menu.
      Menu {
        if let open {
          Button("Close", systemImage: "xmark.circle") { hub.close(open) }
          Divider()
        }
        ChatMenuItems(chat: chat, library: library, renaming: $renaming, newTitle: $newTitle,
          newProject: $newProject, projectName: $projectName, deleting: $deleting)
      } label: {
        Image(systemName: "ellipsis").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
          .frame(width: 20, height: 18).contentShape(Rectangle())
      }
      .menuStyle(.button).buttonStyle(.borderless).menuIndicator(.hidden).fixedSize()
      .opacity(hovering || selected ? 1 : 0)
      .accessibilityLabel("Options for \(chat.title)")
      .help("Pin, rename, move or delete this chat")
    }
    .contentShape(Rectangle())
    .onHover { hovering = $0 }
    // Any chat opens to carry on, as in Claude Code: no difference between new and saved.
    .onTapGesture { Task { await library.open(chat.id, in: hub) } }
    .accessibilityAction(named: chat.pinned == true ? "Unpin Chat" : "Pin Chat") { library.togglePin(chat) }
    .draggable(chat.id)
    .tag(open?.id)
    .contextMenu {
      if let open {
        Button("Close", systemImage: "xmark.circle") { hub.close(open) }
        Divider()
      }
      ChatMenuItems(chat: chat, library: library, renaming: $renaming, newTitle: $newTitle,
        newProject: $newProject, projectName: $projectName, deleting: $deleting)
    }
    .modifier(ChatPrompts(chat: chat, library: library, renaming: $renaming, newTitle: $newTitle,
      newProject: $newProject, projectName: $projectName, deleting: $deleting))
  }
  private func subtitle(_ open: ChatHub.Item?) -> String {
    if let open, open.busy { return open.council.running ? "Council working…" : "Writing…" }
    return (open.map { $0.mode.title + " · " } ?? "") + "Updated " + ChatDates.when(chat.updated)
  }
}
