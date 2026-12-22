import SwiftUI

struct ChatWindow: View {
  @ObservedObject var hub: ChatHub
  let id: UUID
  var body: some View {
    if let item = hub.items.first(where: { $0.id == id }) {
      HSplitView {
        ChatView(room: item.room, council: item.council).frame(minWidth: 480)
        ChatMembers(room: item.room, council: item.council).frame(minWidth: 230, idealWidth: 270)
      }.navigationTitle(item.title)
    } else {
      ContentUnavailableView("Chat closed", systemImage: "bubble")
    }
  }
}

struct ChatHistoryBar: View {
  @ObservedObject var room: WavRRoom
  @ObservedObject var council: MixRConversation
  @Environment(\.openWindow) private var openWindow
  var body: some View {
    HStack {
      if let item = Brain.shared.chat.items.first(where: { $0.room === room }) {
        Button("Open in Window", systemImage: "macwindow.badge.plus") {
          openWindow(id: "chat", value: item.id)
        }.labelStyle(.iconOnly).help("Open in Window")
      }
      if room.branches.count > 1 { BranchMenu(room: room, council: council) }
      ScrollView(.horizontal, showsIndicators: false) {
        HStack {
          ForEach(room.transcript.filter { room.pins.contains($0.id) }) { post in
            Button {
              room.scrollTarget = post.id
            } label: {
              Label(String(post.message.prefix(36)), systemImage: "pin.fill").lineLimit(1)
            }
          }
        }
      }.fixedSize(horizontal: false, vertical: true)
    }.padding(.horizontal, 20).padding(.top, 6).buttonStyle(.borderless).editrFont(.caption)
  }
}

private struct BranchMenu: View {
  @ObservedObject var room: WavRRoom
  @ObservedObject var council: MixRConversation
  var body: some View {
    let number = (room.branches.firstIndex(of: room.branch) ?? 0) + 1
    Menu("Branch \(number) / \(room.branches.count)") {
      ForEach(Array(room.branches.enumerated()), id: \.element) { index, key in
        Button(key == "main" ? "Original" : "Branch \(index + 1)") {
          Task { await room.changeHistory(to: key) }
        }.disabled(room.branch == key)
      }
    }.fixedSize().disabled(!room.canBranch || room.switching || council.running)
      .help("Switch branches while the chat is saved, off air and idle.")
  }
}

struct MessageActions: ViewModifier {
  @ObservedObject var room: WavRRoom
  @ObservedObject var council: MixRConversation
  let post: WavRRoom.Post
  @State private var rewind = false
  @State private var editing = false
  func body(content: Content) -> some View {
    HStack(alignment: .top, spacing: 4) {
      content
      Spacer(minLength: 0)
      Menu {
        Button(room.pins.contains(post.id) ? "Unpin" : "Pin", systemImage: "pin") { room.pin(post.id) }
        if post.kind == .owner {
          if room.branches.count > 1 { BranchMenu(room: room, council: council) }
          if room.canBranch && !council.on && !council.running {
            Button("Edit and Branch…") { editing = true }
            Button("Rewind to Here…") { rewind = true }
          } else {
            Text("To branch, save the chat and go off air in an idle Solo or Group chat.")
          }
        }
      } label: {
        Image(systemName: room.pins.contains(post.id) ? "pin.fill" : "ellipsis")
      }.menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
        .accessibilityLabel("Message actions").disabled(room.switching)
    }
    .confirmationDialog("Rewind to this message?", isPresented: $rewind) {
      if room.edits.backups.contains(where: { $0.branch == room.branch && $0.turn >= post.id }) {
        Button("Rewind and Restore Files") { Task { await room.changeHistory(at: post, restore: true) } }
      }
      Button("Rewind") { Task { await room.changeHistory(at: post) } }
    } message: { Text("Later messages stay in the original branch.") }
    .sheet(isPresented: $editing) {
      BranchEditor(text: post.message) { text in
        Task { await room.changeHistory(at: post, edit: text) }
      }
    }
  }
}

/// Owns its text, so the sheet always opens with the message as it was sent.
private struct BranchEditor: View {
  @Environment(\.dismiss) private var dismiss
  @State private var draft: String
  let send: (String) -> Void
  init(text: String, send: @escaping (String) -> Void) {
    _draft = State(initialValue: text)
    self.send = send
  }
  var body: some View {
    VStack(alignment: .leading) {
      Text("Edit and branch").editrFont(.title3, weight: .bold)
      TextEditor(text: $draft).frame(height: 140).accessibilityLabel("Message")
      HStack {
        Spacer()
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Button("Send in New Branch") {
          dismiss()
          send(draft)
        }.keyboardShortcut(.defaultAction)
          .disabled(draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            || draft.utf8.count > WavRRoom.messageLimit)
      }
    }.padding(20).frame(width: 460).editrCanvas()
  }
}

struct MessageSearch: View {
  struct Hit: Decodable, Identifiable, Sendable {
    let chat, title, date, sender, message: String
    let post: Int
    var open: UUID? = nil
    var id: String { "\(chat)-\(post)" }
  }
  @ObservedObject var hub: ChatHub
  @ObservedObject var library: WavRLibrary
  let query: String
  @State private var results: [Hit] = []
  @State private var error = ""
  var body: some View {
    Section("Messages") {
      ForEach(results) { hit in
        Button {
          Task {
            if let open = hit.open {
              hub.selected = open
            } else {
              await library.open(hit.chat, in: hub)
            }
            if let item = hub.shown, item.id == hit.open || item.room.chatID == hit.chat {
              item.room.scrollTarget = hit.post
            }
          }
        } label: {
          VStack(alignment: .leading, spacing: 3) {
            Text(hit.title).lineLimit(1)
            Text("\(hit.sender) · \(ChatDates.when(hit.date))").foregroundStyle(.secondary)
            Text(hit.message).lineLimit(2)
          }.editrFont(.caption)
        }.buttonStyle(.plain)
      }
      if !error.isEmpty { Text(error).foregroundStyle(.secondary) }
    }
    .task(id: query) {
      error = ""
      results = []
      try? await Task.sleep(for: .milliseconds(220))
      guard !Task.isCancelled else { return }
      let brain = Brain.shared
      let words = query.split(whereSeparator: \.isWhitespace).prefix(16).map(String.init)
      var hits: [Hit] = []
      for item in hub.items {
        for post in item.room.transcript.reversed() where hits.count < 100 {
          let text = "\(item.title) \(post.sender) \(post.message)"
          guard words.allSatisfy({ text.localizedCaseInsensitiveContains($0) }) else { continue }
          hits.append(Hit(chat: item.id.uuidString, title: item.title, date: post.date.ISO8601Format(),
            sender: post.sender, message: post.message, post: post.id, open: item.id))
        }
      }
      results = hits
      do {
        let saved = try await brain.engine.run(["chats", "search", "--query", query] + brain.guardArgs, as: [Hit].self)
        guard !Task.isCancelled else { return }
        let closed = Set(library.listed.map(\.id)).subtracting(hub.items.compactMap { $0.room.chatID })
        results += saved.filter { closed.contains($0.chat) }
      } catch let failure {
        if !Task.isCancelled { error = failure.localizedDescription }
      }
    }
  }
}

struct ChatGroups: Codable {
  var collapsed = Set<String>()
  var pinned = Set<String>()
  var order: [String] = []
  func arranged(_ names: [String]) -> [String] {
    let keys = order.filter { names.contains($0) } + names.filter { !order.contains($0) }.sorted()
    return keys.filter(pinned.contains) + keys.filter { !pinned.contains($0) }
  }
}
