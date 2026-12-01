import SwiftUI

/// The Chat tab's list: WavR or MixR, the open chats of that kind, and saved WavR chats.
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
      Picker("Kind", selection: $chat.kind) {
        ForEach(ChatHub.Kind.allCases) { Text($0.rawValue).tag($0) }
      }
      .pickerStyle(.segmented).labelsHidden()
      .help("WavR: a group chat with your AIs. MixR: several AIs answer as one.")
      Section(chat.kind == .wavr ? "WavR chats" : "MixR chats") {
        ForEach(chat.items.filter { $0.kind == chat.kind }) { item in
          OpenChatRow(item: item) { chat.close(item) }.tag(item.id)
        }
        Button("New \(chat.kind.rawValue) Chat", systemImage: "plus") {
          chat.open(chat.kind)
          library.opened = nil
        }
        .buttonStyle(.borderless)
        .help(chat.kind == .wavr
          ? "Open another WavR room. Each has its own room code, and several can be on air at once."
          : "Start another MixR chat. Several can work at once.")
      }
      if chat.kind == .wavr {
        SavedChatList(library: library)
      }
    }
    .task(id: Brain.shared.vault?.id) { await library.reload() }
  }
}

/// An open chat in the list, with whether it is on air or working, and a close button.
private struct OpenChatRow: View {
  let item: ChatHub.Item
  let close: () -> Void
  var body: some View {
    HStack(spacing: 8) {
      Image(systemName: item.kind == .mixr ? "circle.hexagongrid" : "antenna.radiowaves.left.and.right")
        .foregroundStyle(item.live ? Color.teal : Color.secondary)
        .symbolEffect(.variableColor.iterative, options: .repeating, isActive: item.busy)
      VStack(alignment: .leading, spacing: 1) {
        Text(item.title).lineLimit(1)
        Text(status).editrFont(.caption).foregroundStyle(.secondary)
      }
      Spacer()
      Button(action: close) {
        Image(systemName: "xmark.circle.fill").foregroundStyle(.tertiary)
      }
      .buttonStyle(.borderless)
      .help(item.kind == .wavr && item.room.autosave ? "Close this chat. Its history is saved." : "Close this chat")
    }
  }
  private var status: String {
    if let council = item.council {
      return council.running ? "Working…" : council.messages.isEmpty ? "Not started" : "\(council.messages.count / 2) answered"
    }
    guard item.room.live else { return "Not on air" }
    let people = "\(item.room.participants.count + 1) in the room"
    return people + (item.room.autosave ? " · saving" : "")
  }
}

/// The selected chat, with its members beside it.
struct ChatDetail: View {
  @ObservedObject var chat: ChatHub
  @ObservedObject var library = Brain.shared.chats
  @EnvironmentObject private var brain: Brain
  var body: some View {
    if chat.kind == .wavr, let saved = library.opened {
      SavedChatView(chat: saved, room: chat.shown?.room ?? chat.room, library: library)
    } else if let item = chat.shown {
      HStack(spacing: 0) {
        Group {
          if let council = item.council {
            MixRView(session: brain.mixr, conversation: council, room: item.room)
          } else {
            WavRView(room: item.room)
          }
        }
        .id(item.id)
        Divider()
        Group {
          if item.kind == .mixr {
            MixRMembers(session: brain.mixr)
          } else {
            WavRParticipants(room: item.room)
          }
        }
        .frame(width: 270)
        .id(item.id)
      }
    } else {
      ContentUnavailableView {
        Label("No MixR chats", systemImage: "circle.hexagongrid")
      } description: {
        Text("Start a MixR chat: several AIs work your question out together and answer as one. You can run several at once.")
      } actions: {
        Button("New MixR Chat", systemImage: "plus") { chat.open(.mixr) }.editrButton(.primary)
      }
    }
  }
}
