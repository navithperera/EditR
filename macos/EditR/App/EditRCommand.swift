import SwiftUI

enum CommandMatch {
  static func matches(_ text: String, _ query: String) -> Bool {
    guard !query.isEmpty else { return true }
    var chars = text.lowercased().makeIterator()
    for wanted in query.lowercased() where !wanted.isWhitespace {
      while true {
        guard let next = chars.next() else { return false }
        if next == wanted { break }
      }
    }
    return true
  }
}

@MainActor struct EditRCommand: Identifiable {
  let id, title, shortcut: String
  let action: @MainActor () -> Void

  private static var recent: [String] = []
  func perform() {
    Self.recent.removeAll { $0 == id }
    Self.recent = [id] + Array(Self.recent.prefix(14))
    Brain.shared.sheet = nil
    Task { @MainActor in
      await Task.yield()
      action()
    }
  }

  /// Derive menu commands and shortcuts directly from the running app, including
  /// the current vault's draft recovery submenu. Never invoke a disabled item.
  static func menuRows(_ menu: NSMenu, path: String = "") -> [EditRCommand] {
    var result: [EditRCommand] = []
    for (index, item) in menu.items.enumerated() where !item.isHidden && !item.isSeparatorItem {
      let id = path + "/\(index)-" + item.title
      if let child = item.submenu {
        result += menuRows(child, path: id)
      } else if !item.title.isEmpty, item.action != nil {
        let flags = item.keyEquivalentModifierMask
        let modifiers = (flags.contains(.control) ? "⌃" : "") + (flags.contains(.option) ? "⌥" : "")
          + (flags.contains(.shift) ? "⇧" : "") + (flags.contains(.command) ? "⌘" : "")
        let shortcut = item.keyEquivalent.isEmpty ? "" : modifiers + item.keyEquivalent.uppercased()
        result.append(EditRCommand(id: id, title: item.title, shortcut: shortcut) { [weak item] in
          guard let item, let menu = item.menu else { return }
          menu.update()
          let position = menu.index(of: item)
          guard position >= 0, item.isEnabled, !item.isHidden else { NSSound.beep(); return }
          menu.performActionForItem(at: position)
        })
      }
    }
    return result
  }

  static func rows(_ brain: Brain, settings: OpenSettingsAction) -> [EditRCommand] {
    var rows: [EditRCommand] = []
    func add(_ id: String, _ name: String, _ run: @escaping @MainActor () -> Void) {
      rows.append(EditRCommand(id: id, title: name, shortcut: "", action: run))
    }
    add("capture", "Quick capture") { QuickAccess.shared.open(.capture) }
    add("computer", "Computer Use shortcut settings") {
      UserDefaults.standard.set(SettingsPane.computerUse.rawValue, forKey: "settingsPane")
      settings()
    }
    for pane in SettingsPane.allCases {
      add("settings/" + pane.rawValue, "Settings › " + pane.title) {
        UserDefaults.standard.set(pane.rawValue, forKey: "settingsPane")
        settings()
      }
    }
    for item in brain.chat.items {
      add(item.id.uuidString, "Chat › " + item.title) { brain.chat.selected = item.id; brain.area = .chat }
    }
    for saved in brain.chats.listed where !brain.chat.items.contains(where: { $0.room.chatID == saved.id }) {
      add("saved/" + saved.id, "Saved › " + saved.title) {
        Task { await brain.chats.open(saved.id, in: brain.chat); brain.area = .chat }
      }
    }
    for (level, _) in ChatLevels.shared.stops.enumerated() {
      add("solo/\(level)", "Solo › " + ChatLevels.shared.name(at: level)) {
        let item = brain.chat.shown ?? brain.chat.open()
        guard !item.busy, item.room.computerUse == .off else { NSSound.beep(); return }
        brain.area = .chat
        if !item.room.live { item.room.newChat(members: [], saveHistory: true, onAir: false, solo: true) }
        item.mode = .solo
        item.room.setSoloLevel(level)
      }
    }
    if let item = brain.chat.shown {
      for member in item.room.members {
        guard case .command(let kind, _, _, _) = member.engine else { continue }
        for model in WavRModels.list(kind) + WavRModels.older(kind) {
          add("model/" + member.id + "/" + model.slug, member.name + " › " + model.name) {
            guard item.room.members.contains(member), !item.busy else { return }
            item.room.setModel(member.name, model.slug)
            brain.area = .chat
          }
        }
      }
      func insert(_ text: String) {
        brain.area = .chat
        if !item.room.live { item.room.newChat(members: [], saveHistory: true, onAir: false, solo: true) }
        if !item.room.draft.isEmpty { item.room.draft += " " }
        item.room.draft += "/" + text + " "
      }
      for snippet in ChatSnippets.shared.all {
        add(snippet.commandID, (snippet.source ?? "Snippet") + " › /" + snippet.name) { insert(snippet.name) }
      }
      for command in CommandCatalog.shared.commands {
        add("command/" + command.id, command.ai + " › /" + command.name) { insert(command.name) }
      }
    }
    if let menu = NSApp.mainMenu { rows += menuRows(menu) }
    var seen: Set<String> = []
    return rows.filter { seen.insert($0.id).inserted }.sorted {
      (recent.firstIndex(of: $0.id) ?? 100) < (recent.firstIndex(of: $1.id) ?? 100)
    }
  }
}
