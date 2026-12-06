import AppKit
import SwiftUI

/// A saved WavR chat as the engine lists it.
struct SavedChat: Decodable, Identifiable, Hashable, Sendable {
  let id, title, project, path, created, updated: String
  let posts: Int
  let participants: [String]
}
/// A saved chat with its messages.
struct SavedChatContent: Decodable, Sendable {
  struct Message: Decodable, Sendable {
    let id: Int
    let sender, message, date, kind: String
    var attachments: [ChatAttachment]? = nil
    /// Said in Live voice.
    var spoken: Bool? = nil
  }
  let id, title, project, path, updated: String
  let messages: [Message]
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
  }
}

/// Saved WavR chats, kept in `_chats/` in the memory folder and grouped into projects.
@MainActor final class WavRLibrary: ObservableObject {
  @Published private(set) var chats: [SavedChat] = []
  @Published var opened: SavedChatContent?
  private var brain: Brain { Brain.shared }

  /// Project names in use, alphabetically.
  var projects: [String] { Set(chats.map(\.project)).filter { !$0.isEmpty }.sorted() }

  func reload() async {
    guard brain.vault != nil else {
      chats = []
      return
    }
    do {
      chats = try await brain.engine.run(["chats", "list"] + brain.guardArgs, as: [SavedChat].self)
      if let id = opened?.id, !chats.contains(where: { $0.id == id }) { opened = nil }
    } catch { brain.error = error.localizedDescription }
  }
  func open(_ id: String) async {
    do {
      opened = try await brain.engine.run(["chats", "read", "--id", id] + brain.guardArgs, as: SavedChatContent.self)
    } catch { brain.error = error.localizedDescription }
  }
  /// Save the room's chat, updating the chat it continues. Returns false when saving failed.
  func save(_ room: WavRRoom, title: String, project: String) async -> Bool {
    struct Saved: Decodable { let id: String }
    var input: [String: Any] = ["title": title, "project": project, "posts": room.savedMessages]
    if !room.folders.isEmpty { input["folders"] = room.folders.map(\.path) }
    if !room.members.isEmpty { input["members"] = room.savedMembers }
    if let id = room.chatID { input["id"] = id }
    do {
      let data = try JSONSerialization.data(withJSONObject: input)
      let saved = try await brain.engine.run(
        ["chats", "save", "--content-stdin"] + brain.guardArgs,
        input: String(decoding: data, as: UTF8.self), as: Saved.self)
      room.chatID = saved.id
      room.chatTitle = title
      room.chatProject = project
      await reload()
      return true
    } catch {
      brain.error = error.localizedDescription
      return false
    }
  }
  func change(_ args: [String]) async {
    do {
      _ = try await brain.engine.run(["chats"] + args + brain.guardArgs, as: Ignored.self)
      await reload()
      if let id = opened?.id, chats.contains(where: { $0.id == id }) { await open(id) }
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
              + "Saved chats go in the _chats folder of your memory folder. AIs can't read them through EditR. You can continue a saved chat later from the WavR list."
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
    .frame(width: 460)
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

/// A saved chat to read, continue, rename, move or delete.
struct SavedChatView: View {
  let chat: SavedChatContent
  @ObservedObject var room: WavRRoom
  @ObservedObject var library: WavRLibrary
  @State private var draft = ""
  @FocusState private var typing: Bool
  var body: some View {
    VStack(spacing: 0) {
      HStack(alignment: .top, spacing: 14) {
        VStack(alignment: .leading, spacing: 4) {
          Text(chat.title).editrFont(.title2, weight: .semibold)
          Text(
            [chat.project.isEmpty ? nil : chat.project, "\(chat.messages.count) messages",
             aiNames.isEmpty ? nil : "with " + aiNames, Self.when(chat.updated)].compactMap { $0 }.joined(separator: " · ")
          ).editrFont(.callout).foregroundStyle(.secondary)
        }
        Spacer()
        ChatActions(chat: SavedChat(
          id: chat.id, title: chat.title, project: chat.project, path: chat.path, created: "",
          updated: chat.updated, posts: chat.messages.count, participants: []), library: library)
        Button("Continue This Chat", systemImage: "antenna.radiowaves.left.and.right") {
          Brain.shared.chat.resume(chat)
          library.opened = nil
        }.editrButton(.primary).tint(.teal)
          .help("Open this chat again with its AIs, who remember it. Or just type below.")
      }.padding(.horizontal, 22).padding(.top, 18).padding(.bottom, 12)
      Divider()
      ScrollView {
        LazyVStack(alignment: .leading, spacing: 10) {
          let posts = chat.messages.map {
            WavRRoom.Post(
              id: $0.id, sender: $0.sender, message: $0.message,
              date: ISO8601DateFormatter().date(from: $0.date) ?? .now,
              kind: WavRRoom.Post.Kind(rawValue: $0.kind) ?? .ai,
              attachments: $0.attachments.flatMap { $0.isEmpty ? nil : $0 })
          }
          ForEach(Array(posts.enumerated()), id: \.element.id) { index, post in
            WavRBubble(post: post, showName: index == 0 || posts[index - 1].sender != post.sender)
          }
        }.padding(.horizontal, 22).padding(.vertical, 14)
      }
      .defaultScrollAnchor(.bottom)
      Divider()
      // Type to pick the chat up where it stopped, with the same AIs.
      HStack(alignment: .bottom, spacing: 10) {
        TextField(continuePrompt, text: $draft, axis: .vertical)
          .textFieldStyle(.plain).lineLimit(1...20)
          .padding(.horizontal, 12).padding(.vertical, 8)
          .editrField()
          .focused($typing)
          .onSubmit(send)
        Button(action: send) {
          Image(systemName: "arrow.up.circle.fill").font(.system(size: 26))
        }.buttonStyle(.plain).foregroundStyle(.tint)
          .disabled(draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || draft.utf8.count > WavRRoom.messageLimit)
          .keyboardShortcut(.return, modifiers: .command)
          .help("Continue this chat with your message (⌘↩)")
      }
      .padding(.horizontal, 22).padding(.vertical, 12)
    }
    .onAppear { typing = true }
  }
  private var aiNames: String { (chat.members ?? []).map(\.name).joined(separator: ", ") }
  private var continuePrompt: String {
    aiNames.isEmpty ? "Message to continue this chat" : "Message \(aiNames) to continue this chat"
  }
  /// Continues the chat, with its AIs back and remembering it, and sends the message.
  private func send() {
    let message = draft.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !message.isEmpty, message.utf8.count <= WavRRoom.messageLimit else { return }
    let continued = Brain.shared.chat.resume(chat)
    guard continued.say(message) else { return }
    draft = ""
    library.opened = nil
  }
  static func when(_ iso: String) -> String {
    guard let date = try? Date(iso, strategy: .iso8601) else { return iso }
    return "saved " + date.formatted(.relative(presentation: .named))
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
    .help("Rename, move or delete this chat")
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
    Button("Delete…", systemImage: "trash", role: .destructive) { deleting = true }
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
      .confirmationDialog("Delete \u{201C}\(chat.title)\u{201D}?", isPresented: $deleting) {
        Button("Move to Trash", role: .destructive) { Task { await library.change(["delete", "--id", chat.id]) } }
      } message: {
        Text("The chat's file goes to the Trash, where you can still recover it.")
      }
  }
}

/// Saved chats in the WavR list, grouped by project.
struct SavedChatList: View {
  @ObservedObject var library: WavRLibrary
  @State private var renamingProject: String?
  @State private var projectName = ""
  var body: some View {
    let groups = Dictionary(grouping: library.chats, by: \.project)
    let names = groups.keys.sorted { a, b in a.isEmpty ? false : b.isEmpty ? true : a < b }
    if library.chats.isEmpty {
      Section("Saved chats") {
        Text("New chats, and chats you save, appear here.").foregroundStyle(.secondary)
      }
    }
    ForEach(names, id: \.self) { name in
      Section {
        ForEach(groups[name] ?? []) { chat in
          ChatRow(chat: chat, library: library)
        }
      } header: {
        Text(name.isEmpty ? "Saved chats" : name)
          .contextMenu {
            if !name.isEmpty {
              Button("Rename Project…", systemImage: "pencil") {
                projectName = name
                renamingProject = name
              }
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

private struct ChatRow: View {
  let chat: SavedChat
  @ObservedObject var library: WavRLibrary
  @State private var renaming = false
  @State private var newTitle = ""
  @State private var newProject = false
  @State private var projectName = ""
  @State private var deleting = false
  var body: some View {
    Button {
      Task { await library.open(chat.id) }
    } label: {
      VStack(alignment: .leading, spacing: 2) {
        Text(chat.title).editrFont(.headline).lineLimit(2)
        Text(
          ([chat.participants.joined(separator: ", ")].filter { !$0.isEmpty } + [SavedChatView.when(chat.updated)])
            .joined(separator: " · ")
        ).editrFont(.caption).foregroundStyle(.secondary).lineLimit(1)
      }.frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
    }
    .buttonStyle(.plain)
    .padding(.vertical, 2)
    .listRowBackground(
      library.opened?.id == chat.id ? Color.accentColor.opacity(0.18) : Color.clear)
    .help("Open this chat")
    .contextMenu {
      Button("Continue This Chat", systemImage: "antenna.radiowaves.left.and.right") {
        Task {
          await library.open(chat.id)
          if let content = library.opened {
            Brain.shared.chat.resume(content)
            library.opened = nil
          }
        }
      }
      Divider()
      ChatMenuItems(chat: chat, library: library, renaming: $renaming, newTitle: $newTitle,
        newProject: $newProject, projectName: $projectName, deleting: $deleting)
    }
    .modifier(ChatPrompts(chat: chat, library: library, renaming: $renaming, newTitle: $newTitle,
      newProject: $newProject, projectName: $projectName, deleting: $deleting))
  }
}
