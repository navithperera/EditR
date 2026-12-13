import SwiftUI

/// The Chat tab's list: every chat, newest first, as in Claude Code. A new chat sits at the top
/// until it's saved; any chat opens to carry on where it stopped, with its AIs.
struct ChatList: View {
  @ObservedObject var chat: ChatHub
  @ObservedObject var library = Brain.shared.chats
  var body: some View {
    List(selection: Binding(get: { chat.shown?.id }, set: { id in if let id { chat.selected = id } })) {
      Section {
        Button("New Chat", systemImage: "plus") { chat.open() }
          .buttonStyle(.borderless)
          .help("Start a chat. Several can run at once, each with its own AIs.")
        // Chats not saved yet: new ones, and any whose saving is off.
        ForEach(chat.items.reversed().filter { item in !library.chats.contains { $0.id == item.room.chatID } }) { item in
          OpenChatRow(item: item) { chat.close(item) }.tag(item.id)
        }
      }
      SavedChatList(library: library, hub: chat)
    }
    .task(id: Brain.shared.vault?.id) { await library.reload() }
  }
}

/// An open chat in the list, with its mode, whether it is on air or working, and a close button.
private struct OpenChatRow: View {
  @Environment(\.accessibilityReduceMotion) private var reduced
  let item: ChatHub.Item
  let close: () -> Void
  var body: some View {
    HStack(spacing: 8) {
      Image(systemName: item.mode.symbol)
        .foregroundStyle(item.room.onAir ? Color.teal : Color.secondary)
        .symbolEffect(.variableColor.iterative, options: .repeating, isActive: item.busy && !reduced)
        .help(item.mode.title + " mode")
      VStack(alignment: .leading, spacing: 1) {
        Text(item.title).lineLimit(1)
        Text(status).editrFont(.caption).foregroundStyle(.secondary)
      }
      Spacer()
      Button(action: close) {
        Image(systemName: "xmark.circle.fill").foregroundStyle(.tertiary)
      }
      .buttonStyle(.borderless)
      .accessibilityLabel("Close \(item.title)")
      .help(item.room.autosave ? "Close this chat. Its history is saved." : "Close this chat")
    }
  }
  private var status: String {
    if item.council.running { return "Council working…" }
    if item.isUnused { return "New" }
    if !item.room.autosave { return "Not saved" }
    if item.mode == .solo, let member = item.room.soloMember {
      return member.name + (item.room.onAir ? " · on air" : "") + (item.room.autosave ? " · saving" : "")
    }
    let people = "\(item.room.participants.count + 1) in the chat"
    return people + (item.room.onAir ? " · on air" : "") + (item.room.autosave ? " · saving" : "")
  }
}

/// The selected chat, with its AIs in the window's inspector, like a note's details. The chat list
/// is the window's sidebar, hidden with its own button.
struct ChatDetail: View {
  @Environment(\.theme) private var theme
  @ObservedObject var chat: ChatHub
  @AppStorage("chatShowsAIs") private var showsAIs = true
  var body: some View {
    Group {
      if let item = chat.shown {
        ChatView(room: item.room, council: item.council).id(item.id)
      }
    }
    // Hide AIs is the window's panel button in VaultHome, so the toolbar is the same in every place.
    .inspector(
      isPresented: Binding(
        get: { showsAIs && chat.shown != nil },
        set: { showsAIs = $0 })
    ) {
      if let item = chat.shown {
        ChatMembers(room: item.room, council: item.council).id(item.id)
          .scrollContentBackground(.hidden)
          .background(theme.isNative ? Color.clear : theme.canvas)
          .inspectorColumnWidth(min: 260, ideal: 290, max: 420)
      }
    }
  }
}
