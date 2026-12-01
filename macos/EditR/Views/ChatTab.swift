import SwiftUI

/// The Chat tab's list: the open chats and saved chats.
struct ChatList: View {
  @ObservedObject var chat: ChatHub
  @ObservedObject var library = Brain.shared.chats
  var body: some View {
    List(selection: Binding(
      get: { library.opened == nil ? chat.shown?.id : nil },
      set: { id in
        guard let id else { return }
        chat.selected = id
        library.opened = nil
      })
    ) {
      Section("Open chats") {
        ForEach(chat.items) { item in
          OpenChatRow(item: item) { chat.close(item) }.tag(item.id)
        }
        // Hidden while the chat shown is already a new, empty one.
        if library.opened != nil || !(chat.shown?.isUnused ?? false) {
          Button("New Chat", systemImage: "plus") {
            chat.open()
            library.opened = nil
          }
          .buttonStyle(.borderless)
          .help("Open another chat. Several can run at once, each with its own AIs.")
        }
      }
      SavedChatList(library: library)
    }
    .task(id: Brain.shared.vault?.id) { await library.reload() }
  }
}

/// An open chat in the list, with its mode, whether it is on air or working, and a close button.
private struct OpenChatRow: View {
  let item: ChatHub.Item
  let close: () -> Void
  var body: some View {
    HStack(spacing: 8) {
      Image(systemName: item.council.on ? "circle.hexagongrid" : "bubble.left.and.bubble.right")
        .foregroundStyle(item.room.onAir ? Color.teal : Color.secondary)
        .symbolEffect(.variableColor.iterative, options: .repeating, isActive: item.busy)
        .help(item.council.on ? "Council mode" : "Group mode")
      VStack(alignment: .leading, spacing: 1) {
        Text(item.title).lineLimit(1)
        Text(status).editrFont(.caption).foregroundStyle(.secondary)
      }
      Spacer()
      Button(action: close) {
        Image(systemName: "xmark.circle.fill").foregroundStyle(.tertiary)
      }
      .buttonStyle(.borderless)
      .help(item.room.autosave ? "Close this chat. Its history is saved." : "Close this chat")
    }
  }
  private var status: String {
    if item.council.running { return "Council working…" }
    if item.isUnused { return "New" }
    let people = "\(item.room.participants.count + 1) in the chat"
    return people + (item.room.onAir ? " · on air" : "") + (item.room.autosave ? " · saving" : "")
  }
}

/// The selected chat, with its AIs beside it, which can be hidden. The chat list is the window's
/// sidebar, hidden with its own button.
struct ChatDetail: View {
  @ObservedObject var chat: ChatHub
  @ObservedObject var library = Brain.shared.chats
  @AppStorage("chatShowsAIs") private var showsAIs = true
  var body: some View {
    Group {
      if let saved = library.opened {
        SavedChatView(chat: saved, room: chat.shown?.room ?? chat.room, library: library)
      } else if let item = chat.shown {
        HStack(spacing: 0) {
          ChatView(room: item.room, council: item.council).id(item.id)
          if showsAIs {
            Divider()
            ChatMembers(room: item.room, council: item.council).frame(width: 290).id(item.id)
              .transition(.move(edge: .trailing))
          }
        }
      }
    }
    .toolbar {
      ToolbarItem {
        Button(showsAIs ? "Hide AIs" : "Show AIs", systemImage: "sidebar.right") {
          withAnimation { showsAIs.toggle() }
        }
        .help(showsAIs ? "Hide the chat's AIs" : "Show the chat's AIs: who's here, models, effort and the invite")
      }
    }
  }
}
