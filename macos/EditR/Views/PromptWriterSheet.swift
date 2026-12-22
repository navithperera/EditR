import SwiftUI

struct WriterSettings: View {
  @AppStorage("questionCards") private var enabled = true
  @AppStorage("promptWriter") private var model = ""
  @AppStorage("writerAutoSend") private var automatic = false
  @State private var models: [String] = []
  var body: some View {
    Section("Questions and prompts") {
      Toggle("Let AIs ask with cards", isOn: $enabled)
      Picker("Prompt writer", selection: $model) {
        Text("Apple Intelligence").tag("")
        ForEach(models, id: \.self) { Text($0).tag($0) }
        if !model.isEmpty && !models.contains(model) { Text(model + " · unavailable").tag(model) }
      }
      Toggle("Send without showing me", isOn: $automatic)
      Text("The writer uses your notes, recent messages and file names. Your original notes are saved with the prompt in chat history.")
        .editrFont(.caption).foregroundStyle(.secondary)
    }.task { models = await LMStudio.models() }
  }
}

struct PromptWriterSheet: View {
  @ObservedObject var room: WavRRoom
  @ObservedObject var council: MixRConversation
  @AppStorage("promptWriter") private var model = ""
  @AppStorage("writerAutoSend") private var automatic = false
  @StateObject private var speech = Dictation()
  @State private var before = ""
  @State private var notes = ""
  @State private var destination = ""
  @State private var draft = ""
  @State private var answers: [String] = []
  @State private var card: QuestionCard?
  @State private var issue = ""
  @State private var task: Task<Void, Never>?
  @State private var matches: [EditrEngineClient.Hit]?
  @State private var included = Set<String>()
  @State private var memoryVault: String?
  // A second window or connected device can change the room while a draft is open.
  private struct Snapshot: Equatable {
    let code, branch, draft: String
    let vault: String?
    let files: [ChatAttachment]
    let folders: [URL]
    let members: [WavRRoom.Member]
    let recipients: [String]
    let council, onAir, solo, automatic: Bool
    let level, lastPost: Int?
  }
  @State private var initial: Snapshot?
  private var snapshot: Snapshot {
    Snapshot(code: room.code, branch: room.branch, draft: room.draft, vault: Brain.shared.vault?.id,
      files: room.pendingFiles, folders: room.folders, members: room.members, recipients: room.mentionNames,
      council: council.on, onAir: room.onAir, solo: room.solo, automatic: room.automatic,
      level: room.soloLevel, lastPost: room.transcript.last?.id)
  }
  private var unchanged: Bool {
    room.live && !room.switching && room.computerUse == .off && !council.running
      && room.replying == nil && initial == snapshot
  }
  @FocusState private var editing: Bool
  @Environment(\.dismiss) private var dismiss
  private var target: String {
    if council.on { return "Council" }
    if !destination.isEmpty { return destination }
    return room.members.map(\.name).joined(separator: ", ")
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text("Write it for me").font(.headline)
      if !council.on {
        Picker("Send to", selection: $destination) {
          Text("Current chat").tag("")
          ForEach(room.mentionNames, id: \.self) { Text("@" + $0).tag($0) }
        }.disabled(task != nil || !draft.isEmpty || card != nil)
      }
      if task != nil { ProgressView("Writing…") }
      else if let card {
        QuestionForm(card: card) { answer in
          answers.append(answer)
          self.card = nil
          write(ask: answers.count < 2 && !answer.hasPrefix("Skipped all"))
        }.id(answers.count)
      } else if draft.isEmpty {
        Text("Type or dictate your notes.").foregroundStyle(.secondary)
        TextEditor(text: $notes).frame(height: 170).editrField().accessibilityLabel("Prompt notes")
        Button(speech.listening ? "Stop dictation" : "Dictate") {
          if !speech.listening { before = notes }
          speech.toggle()
        }
        if let matches {
          if matches.isEmpty { Text("No matching memories at normal access.").foregroundStyle(.secondary) }
          ForEach(matches) { hit in
            Toggle(isOn: Binding(get: { included.contains(hit.id) }, set: { selected in
              if selected { included.insert(hit.id) } else { included.remove(hit.id) }
            })) {
              Text(verbatim: String(hit.snippet.prefix(320))).editrFont(.caption)
            }.disabled(included.count >= 3 && !included.contains(hit.id))
          }
          Button("Clear memories") { clearMemories() }
        } else {
          Button("Find memories for this draft…") { lookup() }.disabled(notes.isEmpty || speech.listening)
        }
        if !speech.issue.isEmpty { Text(speech.issue).foregroundStyle(.orange) }
      } else {
        Text("Draft for " + target).foregroundStyle(.secondary)
        TextEditor(text: $draft).focused($editing).frame(height: 200).editrField().accessibilityLabel("Editable prompt")
        HStack {
          Button("Edit") { editing = true }
          Button("Ask me more") { write(ask: true) }.disabled(answers.count >= 2 || !QuestionCard.enabled)
          Button("Copy") {
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(draft, forType: .string)
          }
        }
      }
      if !issue.isEmpty { Text(issue).foregroundStyle(.orange) }
      HStack {
        Button("Cancel") { task?.cancel(); dismiss() }.keyboardShortcut(.cancelAction)
        Spacer()
        if task == nil && card == nil {
          if draft.isEmpty {
            Button(automatic ? "Write and send" : "Write prompt") { write(ask: true) }
              .keyboardShortcut(.return, modifiers: .command)
              .disabled(notes.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || speech.listening)
          } else {
            Button("Send") { send() }.keyboardShortcut(.return, modifiers: .command).editrButton(.primary)
          }
        }
      }
    }
    .padding().frame(width: 500).editrCanvas()
    .onChange(of: notes) { clearMemories() }
    .onAppear {
      guard initial == nil else { return }
      room.prepareMembers()
      initial = snapshot
      notes = room.draft
      if !council.on, let name = room.mentionNames.sorted(by: { $0.count > $1.count })
        .first(where: { notes.hasPrefix("@" + $0 + " ") }) {
        destination = name
        notes.removeFirst(name.count + 2)
      }
    }
    .onChange(of: speech.text) { notes = before.isEmpty ? speech.text : before + " " + speech.text }
    .onDisappear { task?.cancel(); if speech.listening { speech.stop() } }
  }
  private func clearMemories() {
    matches = nil
    included = []
    memoryVault = nil
  }

  private func lookup() {
    let brain = Brain.shared
    guard task == nil, let vault = brain.vault?.id else { return }
    let query = String(notes.unicodeScalars.prefix(480))
    issue = ""
    task = Task {
      defer { task = nil }
      do {
        let result = try await brain.engine.run(["writer","context","--content-stdin"] + brain.guardArgs,
          input: query, as: [EditrEngineClient.Hit].self)
        guard !Task.isCancelled, vault == brain.vault?.id, query == String(notes.unicodeScalars.prefix(480)) else { return }
        memoryVault = vault
        matches = result
      } catch { if !Task.isCancelled { issue = error.localizedDescription } }
    }
  }

  private func write(ask: Bool) {
    guard task == nil else { return }
    issue = ""
    guard included.isEmpty || memoryVault == Brain.shared.vault?.id else {
      clearMemories()
      issue = "The vault changed. Choose memories again."
      return
    }
    guard unchanged, let initial else {
      issue = "The chat changed or is busy. Check the chat and reopen the writer."
      return
    }
    let input = PromptWriter.Input(notes: notes, target: target,
      recent: room.posts.suffix(6).map { $0.sender + ": " + $0.message },
      fileNames: initial.files.map(\.name), answers: answers, draft: draft,
      memories: (matches ?? []).filter { included.contains($0.id) }.map(\.snippet))
    let auto = automatic
    task = Task {
      defer { task = nil }
      do {
        let result = try await PromptWriter.write(input, model: model, ask: ask)
        guard !Task.isCancelled else { return }
        if let question = result.question { card = question }
        else {
          draft = result.text
          if auto && automatic && notes == input.notes { send() }
        }
      } catch { if !Task.isCancelled { issue = error.localizedDescription } }
    }
  }

  private func send() {
    guard unchanged, let initial, included.isEmpty || memoryVault == Brain.shared.vault?.id,
      destination.isEmpty || room.mentionNames.contains(destination) else {
      issue = "The chat changed or is busy. Copy the draft and check the chat."
      return
    }
    guard council.on || !room.mentionNames.contains(where: { WavRRoom.mentions(draft, $0) }) else {
      issue = "Remove AI mentions from the draft. Choose the recipient above."
      return
    }
    let text = (destination.isEmpty ? "" : "@" + destination + " ") + draft
    guard !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
      text.utf8.count <= WavRRoom.messageLimit else { issue = "Use 1 to 4096 bytes for the prompt."; return }
    if council.on { council.ask(text, files: initial.files, original: notes) }
    else if !room.say(text, files: initial.files, original: notes) { issue = "Couldn’t send the draft."; return }
    room.draft = ""
    room.pendingFiles = []
    dismiss()
  }
}
