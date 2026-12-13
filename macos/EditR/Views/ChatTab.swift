import SwiftUI

/// The Chat tab's list, as in Claude Code: New Chat, a search field, then every chat in one list,
/// newest first, with projects after. A chat not saved yet sits with the rest; an untouched new
/// chat shows as New Chat itself. Go Live's sessions are kept in Settings › Computer Use instead.
struct ChatList: View {
  @ObservedObject var chat: ChatHub
  @ObservedObject var library = Brain.shared.chats
  @Environment(\.theme) private var theme
  @State private var search = ""
  var body: some View {
    // Open chats not saved yet: started ones, and any whose saving is off. Untouched ones are
    // New Chat, highlighted while shown, rather than a row of their own.
    let unsaved = chat.items.reversed().filter { item in
      !item.isUnused && !library.chats.contains { $0.id == item.room.chatID } && matches(item.title)
    }
    let saved = library.listed.filter { matches($0.title) || matches($0.project) }
    let recents = saved.filter { $0.project.isEmpty }
    let fresh = chat.shown?.isUnused == true
    List(selection: Binding(get: { chat.shown?.id }, set: { id in if let id { chat.selected = id } })) {
      Section {
        Button {
          chat.open()
        } label: {
          Label("New Chat", systemImage: "square.and.pencil")
            .frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
        }
        .buttonStyle(.borderless)
        .padding(.vertical, 4).padding(.horizontal, 6)
        .background(fresh ? theme.primaryContainer : .clear, in: RoundedRectangle(cornerRadius: theme.controlRadius, style: .continuous))
        .foregroundStyle(fresh ? theme.onPrimaryContainer : theme.text)
        .help("Start a chat. Several can run at once, each with its own AIs.")
        TextField("Search chats", text: $search)
          .textFieldStyle(.roundedBorder)
          .accessibilityLabel("Search chats")
      }
      Section {
        ForEach(unsaved) { item in
          OpenChatRow(item: item, close: { chat.close(item) }).tag(item.id)
        }
        ForEach(recents) { saved in
          ChatRow(chat: saved, library: library, hub: chat)
        }
        if unsaved.isEmpty && recents.isEmpty {
          Text(search.isEmpty ? "Your chats show here, newest first." : "No chats match \u{201C}\(search)\u{201D}.")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
      } header: {
        Text("Recents")
      }
      SavedChatList(chats: saved, library: library, hub: chat)
    }
    .task(id: Brain.shared.vault?.id) { await library.reload() }
  }
  private func matches(_ text: String) -> Bool {
    let query = search.trimmingCharacters(in: .whitespaces)
    return query.isEmpty || text.localizedCaseInsensitiveContains(query)
  }
}

/// An open chat that isn't saved yet, styled like a saved one. × deletes it, after asking, since
/// its messages aren't kept anywhere else.
private struct OpenChatRow: View {
  @Environment(\.accessibilityReduceMotion) private var reduced
  let item: ChatHub.Item
  let close: () -> Void
  @State private var hovering = false
  @State private var confirming = false
  var body: some View {
    HStack(spacing: 8) {
      Image(systemName: item.mode.symbol)
        .foregroundStyle(item.room.onAir ? Color.teal : Color.secondary)
        .symbolEffect(.variableColor.iterative, options: .repeating, isActive: item.busy && !reduced)
        .frame(width: 18)
        .help(item.mode.title + " mode")
      VStack(alignment: .leading, spacing: 1) {
        Text(item.title).lineLimit(1)
        Text(status).editrFont(.caption).foregroundStyle(.secondary).lineLimit(1)
      }
      Spacer(minLength: 0)
      Button {
        confirming = true
      } label: {
        Image(systemName: "xmark").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
          .frame(width: 18, height: 18).contentShape(Rectangle())
      }
      .buttonStyle(.borderless)
      .opacity(hovering ? 1 : 0)
      .accessibilityLabel("Delete \(item.title)")
      .help("Delete this chat")
    }
    .padding(.vertical, 3)
    .onHover { hovering = $0 }
    .confirmationDialog("Delete \u{201C}\(item.title)\u{201D}?", isPresented: $confirming) {
      Button("Delete Chat", role: .destructive, action: close)
    } message: {
      Text("This chat isn't saved, so its messages can't be recovered.")
    }
  }
  private var status: String {
    if item.council.running { return "Council working…" }
    if item.busy { return "Writing…" }
    if !item.room.autosave { return "Not saved" }
    return "Saving…"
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
