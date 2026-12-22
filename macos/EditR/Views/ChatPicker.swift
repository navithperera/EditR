import SwiftUI

struct SnippetSettings: View {
  @ObservedObject private var snippets = ChatSnippets.shared
  @State private var editing: ChatSnippet?
  var body: some View {
    Section("Snippets") {
      ForEach(snippets.items) { item in
        Button("/" + item.name) { editing = item }
      }
      Button("New Snippet…") { editing = ChatSnippet() }
      if !snippets.errorText.isEmpty { Text(snippets.errorText).foregroundStyle(.orange) }
    }.sheet(item: $editing) { SnippetEditor(item: $0) }
  }
}

struct SnippetEditor: View {
  @State var item: ChatSnippet
  @ObservedObject private var snippets = ChatSnippets.shared
  @Environment(\.dismiss) private var dismiss
  var body: some View {
    VStack(alignment: .leading) {
      Text("Snippet").font(.headline)
      TextField("Short name", text: $item.name)
      TextEditor(text: $item.text).frame(height: 156).editrField()
      Text("Write {{topic}} to ask for a topic each time.").foregroundStyle(.secondary)
      if !snippets.errorText.isEmpty { Text(snippets.errorText).foregroundStyle(.orange) }
      HStack {
        if snippets.items.contains(where: { $0.id == item.id }) {
          Button("Delete", role: .destructive) { if snippets.save(item, delete: true) { dismiss() } }
        }
        Spacer()
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Button("Save") { if snippets.save(item) { dismiss() } }.keyboardShortcut(.defaultAction)
      }
    }.padding().frame(width: 420).editrCanvas()
  }
}

private struct FillSnippet: View {
  let item: ChatSnippet
  let insert: (String) -> Void
  @State private var values: [String: String] = [:]
  @Environment(\.dismiss) private var dismiss
  var body: some View {
    VStack {
      Text(item.name).font(.headline)
      ScrollView {
        ForEach(item.variables, id: \.self) { key in
          TextField(key, text: Binding(get: { values[key] ?? "" }, set: { values[key] = $0 }))
        }
      }.frame(maxHeight: 240)
      HStack {
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Button("Insert") { insert(item.filled(values)); dismiss() }.keyboardShortcut(.defaultAction)
      }
    }.padding().frame(width: 380).editrCanvas()
  }
}

/// Non-modal so the field keeps keyboard focus while the list filters.
struct ChatPicker: View {
  struct Row: Identifiable {
    let title, detail: String
    var member = false
    var snippet: ChatSnippet?
    var commandID: String?
    var id: String { commandID ?? snippet?.id.uuidString ?? title }
  }
  let rows: [Row]
  let selection: Int
  let pick: (Row) -> Void
  let edit: (ChatSnippet) -> Void
  let empty: String
  let commands: Bool
  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      if rows.isEmpty { Text(empty).foregroundStyle(.secondary).padding(6) }
      else {
        ScrollViewReader { proxy in
          ScrollView {
            LazyVStack(spacing: 2) {
              ForEach(Array(rows.enumerated()), id: \.element.id) { index, row in
                HStack {
                  Button { pick(row) } label: {
                    HStack {
                      if row.member { WavRAvatar(name: String(row.title.dropFirst())).accessibilityHidden(true) }
                      VStack(alignment: .leading) {
                        Text(row.title).fontWeight(.medium)
                        Text(row.detail).editrFont(.caption).foregroundStyle(.secondary).lineLimit(2)
                      }
                      Spacer()
                    }.padding(6).contentShape(Rectangle())
                  }.buttonStyle(.plain).accessibilityAddTraits(index == selection ? .isSelected : [])
                  if let snippet = row.snippet, snippet.pluginKey == nil {
                    Button("Edit") { edit(snippet) }.accessibilityLabel("Edit " + snippet.name)
                  }
                }.id(row.id).background(index == selection ? Color.accentColor.opacity(0.16) : .clear,
                  in: RoundedRectangle(cornerRadius: 8))
              }
            }
          }.frame(height: min(230, CGFloat(rows.count) * 58))
            .onChange(of: selection) { _, new in
              if rows.indices.contains(new) { proxy.scrollTo(rows[new].id) }
            }
            // Rows that arrive later go in above, which would leave the chosen row out of sight.
            .task(id: rows.map(\.id)) {
              await Task.yield()
              if rows.indices.contains(selection) { proxy.scrollTo(rows[selection].id) }
            }
        }
      }
      if commands { Button("New Snippet…") { edit(ChatSnippet()) } }
    }.padding(8).editrCard()
  }
}

extension ChatView {
  var trigger: String? {
    guard composing, !dismissedPicker, let parts = cursor.parts(room.draft) else { return nil }
    let tail = parts.before.lastWord
    guard tail.first == "/" || (tail.first == "@" && !council.on) else { return nil }
    return tail
  }

  var choices: [ChatPicker.Row] {
    guard let trigger else { return [] }
    let query = String(trigger.dropFirst())
    var rows: [ChatPicker.Row] = []
    if trigger.first == "@" {
      for name in room.mentionNames {
        let member = room.members.first { $0.name == name }
        let model: String
        if let member, case .command(let kind, let slug, _, _) = member.engine {
          model = WavRModels.name(kind, slug)
        } else { model = member.map { WavRRoom.Member.baseName($0.engine) } ?? "Connected" }
        let busy = room.typing.contains(name) ? "Busy" : "Ready"
        rows.append(.init(title: "@" + name, detail: model + " · " + busy, member: true))
      }
    } else {
      rows.append(.init(title: "/prompt", detail: "EditR · Write it for me"))
      for flow in workflows.saved where !council.on && room.computerUse == .off {
        rows.append(.init(title: "/workflow " + flow.name, detail: "Review steps on this Mac", commandID: flow.command))
      }
      for snippet in snippets.all {
        rows.append(.init(title: "/" + snippet.name, detail: snippet.source ?? "EditR · Snippet", snippet: snippet))
      }
      if !council.on {
        let prefix = String((cursor.parts(room.draft)?.before ?? room.draft).dropLast(trigger.count))
        let kinds = Set(room.targets(prefix).map { $0.engine.kind })
        let names = Dictionary(grouping: catalog.commands.filter {
          $0.ai == "EditR" || kinds.contains($0.ai)
        }, by: \.name)
        for name in names.keys.sorted() {
          guard let items = names[name], let first = items.first else { continue }
          let providers = items.map(\.ai).joined(separator: ", ")
          rows.append(.init(title: "/" + name, detail: providers + " · " + first.description))
        }
      }
    }
    return rows.filter { query.isEmpty || CommandMatch.matches($0.title, query)
      || CommandMatch.matches($0.detail, query) }
  }

  @ViewBuilder var skillNotice: some View {
    if !room.snippetDraft, let call = room.invocation(room.draft), !council.on {
      let kinds = Set(room.targets(call.prefix).map { $0.engine.kind })
      let matches = catalog.commands.filter { $0.name == call.name && kinds.contains($0.ai) }
      let tools = Set(matches.flatMap(\.tools)).sorted()
      if !tools.isEmpty {
        Text("This skill wants: " + tools.joined(separator: ", ")).editrFont(.caption)
        if !room.folders.isEmpty && !Set(tools).isDisjoint(with: ["Read", "Glob", "Grep"]) {
          Toggle("Read chat folders for this turn", isOn: $shareForCommand).toggleStyle(.switch)
        }
        Text("Other tools stay as set for this chat.").editrFont(.caption).foregroundStyle(.secondary)
      }
    }
  }

  @ViewBuilder var pickerPanel: some View {
    if let trigger {
      ChatPicker(rows: choices, selection: selection, pick: pick, edit: { editingSnippet = $0 },
        empty: trigger.first == "@" ? "No matching AI." : catalog.failure.isEmpty
          ? "No matching command for this chat." : catalog.failure,
        commands: trigger.first == "/")
    }
  }

  private func placeCursor(_ before: String, _ after: String) {
    let value = before + after
    let selection = NSRange(location: before.utf16.count, length: 0)
    cursor = ComposerCursor(value, range: selection)
    room.draft = value
    composing = true
    Task { @MainActor in
      await Task.yield()
      guard composing, room.draft == value, let editor = NSApp.keyWindow?.firstResponder as? NSTextView,
        editor.string == value, !editor.hasMarkedText() else { return }
      editor.setSelectedRange(selection)
    }
  }

  func openPicker(_ symbol: String) {
    room.prepareMembers()
    guard let (left,right) = cursor.parts(room.draft) else { return }
    let separator = left.isEmpty || left.last?.isWhitespace == true ? "" : " "
    placeCursor(left + separator + symbol,right)
  }

  private func pick(_ row: ChatPicker.Row) {
    guard let trigger, let (left, suffix) = cursor.parts(room.draft) else { return }
    let prefix = String(left.dropLast(trigger.count))
    if let key = row.commandID, let flow = workflows.saved.first(where: { $0.command == key }) {
      placeCursor(prefix, suffix)
      room.workflowOffer = flow
      dismissedPicker = true
    } else if row.title == "/prompt", row.snippet == nil {
      placeCursor(prefix, suffix)
      room.writingPrompt = true
    } else if let snippet = row.snippet {
      if snippet.variables.isEmpty { insertSnippet(prefix + snippet.text, suffix) }
      else { snippetSource = room.draft; snippetSuffix = suffix; snippetPrefix = prefix; fillingSnippet = snippet }
    } else {
      placeCursor(prefix + row.title + " ", suffix)
      if !row.member && ["model","effort","clear"].contains(String(row.title.dropFirst())) {
        control = String(row.title.dropFirst())
      }
    }
    composing = true
  }

  func pickerKey(_ event: NSEvent) -> Bool {
    guard composing, event.window?.isKeyWindow == true, event.modifierFlags.intersection([.command,.option,.control,.shift]).isEmpty,
      let editor = event.window?.firstResponder as? NSTextView, !editor.hasMarkedText(),
      editor.string == room.draft, editor.selectedRange().length == 0 else { return false }
    let position = ComposerCursor(editor.string, range: editor.selectedRange())
    if event.keyCode == 51, !council.on, let (before,after) = position.removingMention(room.mentionNames) {
      placeCursor(before, after)
      return true
    }
    guard trigger != nil else { return false }
    let rows = choices
    switch event.keyCode {
    case 53: dismissedPicker = true
    case 125, 126:
      if !rows.isEmpty { selection = (selection + (event.keyCode == 125 ? 1 : rows.count - 1)) % rows.count }
    case 36, 48, 76:
      guard rows.indices.contains(selection) else { return false }
      pick(rows[selection])
    default: return false
    }
    return true
  }

  @ViewBuilder var commandSheets: some View {
    Color.clear.frame(width: 0, height: 0)
      .sheet(item: $editingSnippet) { SnippetEditor(item: $0) }
      .sheet(item: $fillingSnippet) { item in
        FillSnippet(item: item) {
          guard room.draft == snippetSource, snippets.all.contains(item) else { room.issue = "This prompt has changed."; return }
          insertSnippet(snippetPrefix + $0, snippetSuffix)
          composing = true
        }
      }
      .sheet(isPresented: Binding(get: { control != nil }, set: { if !$0 { control = nil } })) {
        VStack(alignment: .leading, spacing: 12) {
          Text(control == "clear" ? "Start a new conversation" : "Model and effort").font(.headline)
          ForEach(room.targets(room.invocation(room.draft)?.prefix ?? "")) { member in
            Text(member.name)
            if control == "clear" {
              Button("Clear conversation with " + member.name) {
                room.clearConversation(member)
                room.draft = ""
                control = nil
              }.disabled(room.typing.contains(member.name))
            } else {
              WavRMemberControls(room: room, member: member, lmModels: controlModels)
            }
          }
          Button("Done") { room.draft = ""; control = nil }.keyboardShortcut(.cancelAction)
        }.padding().frame(width: 390).editrCanvas()
          .task { if control == "model" { controlModels = await LMStudio.models() } }
      }
  }

  private func insertSnippet(_ text: String, _ suffix: String = "") {
    placeCursor(text, suffix)
    room.snippetDraft = true
  }

  func handleCommand() -> Bool {
    guard !room.snippetDraft else { return false }
    guard let call = room.invocation(room.draft) else { return false }
    if call.name == "workflow" {
      guard call.prefix.isEmpty, !council.on, room.computerUse == .off,
        let flow = RecordedWorkflow.suggestion(room.draft, from: workflows.saved) else {
        room.issue = "Choose a saved workflow in Solo or Group with Computer Use off."
        return true
      }
      room.workflowOffer = flow
      room.draft = ""
      return true
    }
    if call.name == "prompt" {
      room.draft = call.prefix + call.args
      room.writingPrompt = true
      return true
    }
    if let snippet = snippets.all.first(where: { $0.name == call.name }), call.args.isEmpty {
      snippetSource = room.draft
      snippetSuffix = ""
      snippetPrefix = call.prefix
      if snippet.variables.isEmpty { insertSnippet(call.prefix + snippet.text) }
      else { fillingSnippet = snippet }
      return true
    }
    guard !council.on, room.computerUse == .off else {
      room.issue = "Use skills in Solo or Group with Computer Use off."
      return true
    }
    room.prepareMembers()
    if ["model", "effort", "clear"].contains(call.name) { control = call.name; return true }
    guard !preparing else { return true }
    preparing = true
    let message = room.draft, folders = room.folders, files = room.pendingFiles, code = room.code
    let targets = room.targets(call.prefix)
    let snapshot = catalog.commands
    let requested = snapshot.filter { cmd in
      cmd.name == call.name && targets.contains { $0.engine.kind == cmd.ai }
    }.flatMap(\.tools)
    let restrict = !Set(requested).isDisjoint(with: ["Read", "Glob", "Grep"])
    let shared = restrict && !shareForCommand ? [] : folders
    let agreed = shareForCommand
    Task {
      defer { preparing = false }
      await catalog.refresh()
      guard snapshot == catalog.commands else {
        room.issue = "Commands changed. Review the command and send again."
        return
      }
      var turns: [String: ChatCommand.Turn] = [:]
      var skipped: [String] = []
      do {
        for command in snapshot where command.name == call.name && command.kind != "built-in" {
          let matching = targets.filter { $0.engine.kind == command.ai }
          guard !matching.isEmpty else { continue }
          let turn = try await command.prepare(args: call.args, folders: shared)
          skipped += turn.skipped
          for member in matching { turns[member.id] = turn }
        }
        guard !turns.isEmpty else { room.issue = "No AI here has this command."; return }
        guard !Task.isCancelled, room.code == code, !council.on, room.draft == message,
          agreed == shareForCommand, room.pendingFiles == files, room.folders == folders, room.targets(call.prefix) == targets else { return }
        guard room.postCommand(message, turns: turns, files: files, shared: shared) else {
          room.issue = "Couldn’t send this command."; return
        }
        if !skipped.isEmpty { room.issue = "Skipped shell commands: " + skipped.joined(separator: ", ") }
        room.draft = ""
        room.pendingFiles = []
      } catch { room.issue = error.localizedDescription }
    }
    return true
  }
}

private extension String {
  var lastWord: String {
    guard let space = lastIndex(where: \.isWhitespace) else { return self }
    return String(self[index(after: space)...])
  }
}
