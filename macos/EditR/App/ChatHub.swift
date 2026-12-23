import Combine
import SwiftUI

/// The Chat tab's open chats. Each is a room with the AIs EditR runs and any AI chats invited
/// in, and a council: in Council mode its AIs answer as one (MixR). Several can run at once.
@MainActor final class ChatHub: ObservableObject {
  /// One open chat: its room, and the council that answers in it in Council mode.
  @MainActor final class Item: Identifiable {
    let id = UUID()
    let room: WavRRoom
    let council: MixRConversation
    init(room: WavRRoom, council: MixRConversation) {
      self.room = room
      self.council = council
    }
    var title: String {
      if !room.chatTitle.isEmpty { return room.chatTitle }
      return room.transcript.isEmpty ? "New chat" : room.titleForSaving
    }
    /// Solo, Group or Council. Changing it keeps the chat and its transcript.
    var mode: ChatMode {
      get { ChatMode.of(room, council) }
      set { ChatMode.set(newValue, room, council) }
    }
    var busy: Bool { council.running || (room.live && !room.typing.isEmpty) }
    var live: Bool { room.live || council.running }
  }

  @Published private(set) var items: [Item] = []
  @Published var selected: Item.ID?
  /// Saves a room's chat to the library; set by the app and given to every room.
  var saver: (@MainActor (WavRRoom) async -> Void)? {
    didSet { for item in items { item.room.saver = saver } }
  }
  private let setup: () -> MixRSession
  private var watching: [UUID: [AnyCancellable]] = [:]

  init(setup: @escaping () -> MixRSession) {
    self.setup = setup
    // There is always a chat, so features that post to a room have one.
    add(make())
  }
  private func make() -> Item {
    let room = WavRRoom()
    let item = Item(room: room, council: MixRConversation(setup: setup(), room: room))
    // Solo goes on as the chat opens; Council can be on before.
    item.council.on = ChatMode.forNewChats == .council
    return item
  }

  /// Open a new chat and select it. An unused one is reused rather than piling up.
  @discardableResult func open() -> Item {
    if let idle = items.first(where: \.isUnused) {
      selected = idle.id
      return idle
    }
    let item = make()
    add(item)
    selected = item.id
    return item
  }
  /// Capture and Finder always get a fresh room, never someone's unsent draft.
  @discardableResult func freshSolo() -> Item {
    let room = WavRRoom()
    room.start(onAir: false)
    room.setSolo(true)
    return adopt(room)
  }
  @discardableResult func adopt(_ room: WavRRoom) -> Item {
    let item = Item(room: room, council: MixRConversation(setup: setup(), room: room))
    add(item)
    selected = item.id
    room.keepHistory(true)
    return item
  }
  /// Close a chat: stop its council and end its room. A chat that saves as it goes saves first.
  func close(_ item: Item) {
    item.council.stop()
    Task { await item.room.end() }
    watching[item.id] = nil
    items.removeAll { $0.id == item.id }
    if items.isEmpty { add(make()) }
    if selected == item.id { selected = items.last?.id }
  }
  /// Continue a saved chat: in the selected chat if nothing has happened in it, otherwise in a
  /// new one.
  @discardableResult func resume(_ chat: SavedChatContent) -> WavRRoom {
    // Already open: go to it rather than starting it twice.
    if let open = items.first(where: { $0.room.live && $0.room.chatID == chat.id }) {
      selected = open.id
      return open.room
    }
    let item = current.flatMap { $0.isUnused ? $0 : nil } ?? open()
    item.room.resume(chat, onAir: WavRRoom.startsOnAir)
    selected = item.id
    return item.room
  }

  var current: Item? { items.first { $0.id == selected } }
  /// The chat shown: the selected one, else the newest.
  var shown: Item? { current ?? items.last }
  /// The room other features use (Explain, Ask connected AIs, Reorganize's council): the
  /// selected chat when AIs are in it, else any chat with AIs, else the selected or first one.
  var room: WavRRoom {
    func busy(_ item: Item) -> Bool { item.room.live && !item.room.participants.isEmpty }
    if let current, busy(current) { return current.room }
    return (items.first(where: busy) ?? current ?? items[0]).room
  }
  /// Whether any chat is on air or has AIs in it, and whether an AI is writing in one: for the
  /// menu bar.
  var anyLive: Bool { items.contains { $0.room.onAir || ($0.room.live && !$0.room.participants.isEmpty) } }
  var anyTyping: Bool { items.contains { !$0.room.typing.isEmpty || $0.council.running } }

  private func add(_ item: Item) {
    item.room.saver = saver
    // Lists, titles and the menu bar follow every chat's changes.
    watching[item.id] = [
      item.room.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() },
      item.council.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() },
    ]
    items.append(item)
  }
}

@MainActor extension ChatHub.Item {
  /// Whether the chat's AIs are listed beside it. Solo has one AI, chosen with the effort slider,
  /// so it has no list. A chat still opening goes by the mode new chats start in.
  var hasPanel: Bool {
    room.live ? mode != .solo : council.on || ChatMode.forNewChats != .solo
  }
  /// No AIs, nothing said and nothing typed: a fresh chat that "New" can reuse. A chat with a
  /// draft counts as started, so New Chat opens another.
  var isUnused: Bool {
    room.transcript.isEmpty && room.participants.isEmpty && room.pendingFiles.isEmpty && !council.running
      && room.draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
  }
}

extension ChatMode {
  /// A chat's mode, from its room and its council.
  @MainActor static func of(_ room: WavRRoom, _ council: MixRConversation) -> ChatMode {
    room.workspace != nil && CodeWorkspace.enabled ? .code : room.solo ? .solo : council.on ? .council : .group
  }
  /// Change a chat's mode. The transcript stays; a council that is answering finishes first.
  @MainActor static func set(_ mode: ChatMode, _ room: WavRRoom, _ council: MixRConversation) {
    guard mode != .code, mode != of(room, council), !council.running else { return }
    room.exitCode()
    council.on = mode == .council
    room.setSolo(mode == .solo)
  }
}
