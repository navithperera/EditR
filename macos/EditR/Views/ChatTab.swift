import SwiftUI

/// The Chat tab's list, as in Claude Code: New and Search as rows, then every chat as one line in
/// Recents, newest first, with projects after. A chat not saved yet sits with the rest; an
/// untouched new chat is the New row, selected. Go Live's sessions are kept in Settings › History instead.
struct ChatList: View {
  @ObservedObject var chat: ChatHub
  @ObservedObject var library = Brain.shared.chats
  @State private var search = ""
  @FocusState private var searching: Bool
  /// The New row's tag: selected while an untouched new chat is showing.
  private static let newTag = UUID()
  var body: some View {
    // Open chats not saved yet: started ones, and any whose saving is off. Untouched ones are
    // the New row, selected while shown, rather than a row of their own.
    let unsaved = chat.items.reversed().filter { item in
      !item.isUnused && !library.chats.contains { $0.id == item.room.chatID } && matches(item.title)
    }
    let saved = library.listed.filter { matches($0.title) || matches($0.project) }
    let recents = saved.filter { $0.project.isEmpty && $0.pinned != true }
    List(selection: Binding(
      get: { chat.shown?.isUnused == true ? Self.newTag : chat.shown?.id },
      set: { id in
        if id == Self.newTag { chat.open() } else if let id { chat.selected = id }
      })
    ) {
      Section {
        Label("New", systemImage: "plus").tag(Self.newTag)
          .help("Start a chat. Several can run at once, each with its own AIs.")
        Label {
          TextField("Search", text: $search).textFieldStyle(.plain).focused($searching)
            .accessibilityLabel("Search chats")
        } icon: {
          Image(systemName: "magnifyingglass")
        }
        .onTapGesture { searching = true }
      }
      Section {
        ForEach(saved.filter { $0.pinned == true }) { pinned in
          ChatRow(chat: pinned, library: library, hub: chat)
        }
        ForEach(unsaved) { item in
          OpenChatRow(item: item, close: { chat.close(item) }).tag(item.id)
        }
        ForEach(recents) { saved in
          ChatRow(chat: saved, library: library, hub: chat)
        }
        if unsaved.isEmpty && saved.isEmpty {
          Text(search.isEmpty ? "Your chats show here, newest first." : "No chats match \u{201C}\(search)\u{201D}.")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
      } header: {
        Text("Recents")
      }
      if !search.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
        MessageSearch(hub: chat, library: library, query: search)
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
      Text(item.title).lineLimit(1).truncationMode(.tail)
        .help(item.mode.title + " · " + status)
      if item.busy {
        Image(systemName: "ellipsis").symbolEffect(.variableColor.iterative, options: .repeating, isActive: !reduced)
          .foregroundStyle(.secondary).accessibilityLabel(status)
      }
      Spacer(minLength: 0)
      Menu {
        Button("Delete", systemImage: "trash", role: .destructive) { confirming = true }
      } label: {
        Image(systemName: "ellipsis").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
          .frame(width: 20, height: 18).contentShape(Rectangle())
      }
      .menuStyle(.button).buttonStyle(.borderless).menuIndicator(.hidden).fixedSize()
      .opacity(hovering ? 1 : 0)
      .accessibilityLabel("Options for \(item.title)")
      .help("Delete this chat")
    }
    .onHover { hovering = $0 }
    .contextMenu {
      Button("Delete", systemImage: "trash", role: .destructive) { confirming = true }
    }
    .alert("Delete chat?", isPresented: $confirming) {
      Button("Cancel", role: .cancel) {}
      Button("Delete", role: .destructive, action: close)
    } message: {
      Text("\u{201C}\(item.title)\u{201D} isn't saved yet, so its messages can't be recovered.")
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
  var focusMode = false
  /// Tells the window whether this chat has a panel, for the toolbar's button.
  @Binding var hasPanel: Bool
  @AppStorage("chatShowsAIs") private var showsAIs = true
  private var panel: Bool { chat.shown?.hasPanel == true }
  var body: some View {
    Group {
      if let item = chat.shown {
        ChatView(room: item.room, council: item.council).id(item.id)
      }
    }
    // Hide AIs is the window's panel button in VaultHome, so the toolbar is the same in every place.
    .inspector(
      isPresented: Binding(
        get: { !focusMode && showsAIs && panel },
        // Focus and Solo hide the panel through the old binding, so ask for both as they are now.
        set: { if !Brain.shared.focusMode, panel { showsAIs = $0 } })
    ) {
      if let item = chat.shown {
        ChatMembers(room: item.room, council: item.council).id(item.id)
          .scrollContentBackground(.hidden)
          .background(theme.isNative ? Color.clear : theme.canvas)
          .inspectorColumnWidth(min: 260, ideal: 290, max: 420)
      }
    }
    .onChange(of: panel, initial: true) { hasPanel = panel }
  }
}
