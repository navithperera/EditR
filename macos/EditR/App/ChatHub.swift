import Combine
import SwiftUI

/// The Chat tab's open chats: WavR rooms and MixR conversations. Several of each can run at once.
@MainActor final class ChatHub: ObservableObject {
  enum Kind: String, CaseIterable, Identifiable {
    case wavr = "WavR", mixr = "MixR"
    var id: Self { self }
  }
  /// One open chat. A MixR chat also has a room, where its council's discussion is posted.
  @MainActor final class Item: Identifiable {
    let id = UUID()
    let kind: Kind
    let room: WavRRoom
    let council: MixRConversation?
    init(kind: Kind, room: WavRRoom, council: MixRConversation?) {
      self.kind = kind
      self.room = room
      self.council = council
    }
    var title: String {
      if let council { return council.title }
      if !room.chatTitle.isEmpty { return room.chatTitle }
      return room.transcript.isEmpty ? (room.live ? "Waiting for messages" : "New chat") : room.titleForSaving
    }
    var busy: Bool { council?.running ?? (room.live && !room.typing.isEmpty) }
    var live: Bool { council?.running ?? room.live }
  }

  @Published private(set) var items: [Item] = []
  @Published var selected: Item.ID?
  /// Which kind of chat the Chat tab lists.
  @Published var kind: Kind = .wavr
  /// Saves a room's chat to the library; set by the app and given to every room.
  var saver: (@MainActor (WavRRoom) async -> Void)? {
    didSet { for item in items { item.room.saver = saver } }
  }
  private let setup: () -> MixRSession
  private var watching: [UUID: [AnyCancellable]] = [:]

  init(setup: @escaping () -> MixRSession) {
    self.setup = setup
    // There is always a WavR chat, so features that post to a room have one.
    add(Item(kind: .wavr, room: WavRRoom(), council: nil))
  }

  /// Open a new chat of this kind and select it. An unused one is reused rather than piling up.
  @discardableResult func open(_ kind: Kind) -> Item {
    self.kind = kind
    if let idle = items.first(where: { $0.kind == kind && $0.isUnused }) {
      selected = idle.id
      return idle
    }
    let room = WavRRoom()
    let item = Item(kind: kind, room: room, council: kind == .mixr ? MixRConversation(setup: setup(), room: room) : nil)
    add(item)
    selected = item.id
    return item
  }
  /// Close a chat: stop its council and end its room. A chat that saves as it goes saves first.
  func close(_ item: Item) {
    item.council?.stop()
    Task { await item.room.end() }
    watching[item.id] = nil
    items.removeAll { $0.id == item.id }
    if !items.contains(where: { $0.kind == .wavr }) { add(Item(kind: .wavr, room: WavRRoom(), council: nil)) }
    if selected == item.id { selected = items.last { $0.kind == item.kind }?.id ?? items.last?.id }
  }
  /// Continue a saved chat: in the open WavR chat if it isn't on air, otherwise in a new one.
  func resume(_ chat: SavedChatContent) {
    let item = current.flatMap { $0.kind == .wavr && !$0.room.live ? $0 : nil } ?? open(.wavr)
    item.room.resume(chat)
    kind = .wavr
    selected = item.id
  }

  var current: Item? { items.first { $0.id == selected } }
  /// The chat shown for the list's kind: the selected one, else the newest.
  var shown: Item? {
    if let current, current.kind == kind { return current }
    return items.last { $0.kind == kind }
  }
  /// The room other features use (Explain, Ask connected AIs, Reorganize's council): the
  /// selected WavR chat when on air, else any WavR chat on air, else the selected or first one.
  var room: WavRRoom {
    let rooms = items.filter { $0.kind == .wavr }
    if let current, current.kind == .wavr, current.room.live { return current.room }
    return (rooms.first { $0.room.live } ?? rooms.first { $0.id == selected } ?? rooms[0]).room
  }
  /// Whether any chat is on air, and whether an AI is writing in one: for the menu bar.
  var anyLive: Bool { items.contains { $0.room.live } }
  var anyTyping: Bool { items.contains { !$0.room.typing.isEmpty } }

  private func add(_ item: Item) {
    item.room.saver = saver
    // Lists, titles and the menu bar follow every chat's changes.
    var subscriptions = [item.room.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() }]
    if let council = item.council {
      subscriptions.append(council.objectWillChange.sink { [weak self] _ in self?.objectWillChange.send() })
    }
    watching[item.id] = subscriptions
    items.append(item)
  }
}

@MainActor extension ChatHub.Item {
  /// Not started and nothing said: a fresh chat that "New" can reuse.
  var isUnused: Bool {
    !room.live && room.transcript.isEmpty && (council?.messages.isEmpty ?? true) && !(council?.running ?? false)
  }
}
