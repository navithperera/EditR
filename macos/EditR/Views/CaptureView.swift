import SwiftUI

struct ShortcutSettings: View {
  @AppStorage("talkToWriter") private var talkToWriter = false
  @AppStorage("speakChatReplies") private var speakReplies = false
  @ObservedObject private var access = QuickAccess.shared
  var body: some View {
    Section("Shortcuts") {
      ForEach(QuickAccess.Action.allCases, id: \.rawValue) { action in
        Picker(action.title, selection: Binding(
          get: { access.keys[action] ?? -1 }, set: { access.register(action, key: $0) })) {
          Text("Off").tag(-1)
          ForEach(QuickAccess.choices) { chord in Text("⌃⌥" + chord.name).tag(chord.key) }
        }
      }
      Toggle("Clean up what I say", isOn: $talkToWriter)
      Toggle("Speak replies in the selected chat", isOn: $speakReplies)
      Text("Hold Push to talk to dictate into the selected chat. Release to review the draft or press Escape to cancel.")
      Text("Push to Live opens Live or shrinks it to the side, and starts Go Live when it's off.")
      Text("Try ⌃⌥Space for Computer Use. ⌃⌥Esc stops a run.").foregroundStyle(.secondary)
      if !access.issue.isEmpty { Text(access.issue).foregroundStyle(.orange) }
    }
  }
}

struct CaptureView: View {
  let action: QuickAccess.Action
  let app: NSRunningApplication?
  @EnvironmentObject private var brain: Brain
  @StateObject private var speech = Dictation()
  @StateObject private var room = WavRRoom()
  @State private var text = ""
  @State private var before = ""
  @State private var issue = ""
  @State private var adopted = false
  @State private var files: [URL] = []
  @FocusState private var focused: Bool
  private var ready: Bool { !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !speech.listening }
  private var answer: String? { room.posts.last(where: { $0.kind != .owner })?.message }

  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      Text(action == .capture ? "Quick capture" : "Computer Use · " + (app?.localizedName ?? "Current app"))
        .font(.headline)
      if let answer {
        ScrollView { Text(answer).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading) }
          .frame(maxHeight: 240)
      } else {
        TextField("Type or dictate…", text: $text, axis: .vertical)
          .lineLimit(3...8).focused($focused).editrField()
          .dropDestination(for: String.self) { values, _ in
            guard action == .capture else { return false }
            text += values.joined(separator: "\n")
            return true
          }
        if !files.isEmpty { Text(files.map(\.lastPathComponent).joined(separator: ", ")).lineLimit(2) }
      }
      if !speech.issue.isEmpty { Text(speech.issue).foregroundStyle(.orange) }
      if !issue.isEmpty || !room.issue.isEmpty { Text(issue.isEmpty ? room.issue : issue).foregroundStyle(.orange) }
      HStack {
        Button("Cancel") { QuickAccess.shared.close() }.keyboardShortcut(.cancelAction)
        if answer == nil {
          Button(speech.listening ? "Stop" : "Dictate") {
            before = text
            speech.toggle()
          }.disabled(room.replying != nil)
        }
        Spacer()
        if action == .computer {
          Button("Start") { startComputer() }.disabled(!ready).editrButton(.primary)
        } else if answer != nil {
          Button("Open in EditR") { openChat() }.editrButton(.primary)
        } else if room.replying != nil { ProgressView().controlSize(.small) }
        else {
          Button("Save memory") { submit(save: true) }.disabled(!ready || brain.importing)
          Button("Ask Solo") { submit(save: false) }.disabled(!ready).editrButton(.primary)
        }
      }
    }.padding(18).frame(width: 490)
      .glassEffect(.regular, in: RoundedRectangle(cornerRadius: 18))
      .dropDestination(for: URL.self) { urls, _ in
        guard action == .capture, answer == nil else { return false }
        files = Array((files + urls).prefix(ChatFiles.maxPerMessage))
        return true
      }
      .onAppear { focused = true }
      .onChange(of: speech.text) { text = before + (before.isEmpty ? "" : " ") + speech.text }
      .onDisappear {
        if speech.listening { speech.stop() }
        if !adopted { room.stop() }
      }
  }
  private func submit(save: Bool) {
    guard ready else { return }
    issue = ""
    var request = text
    // Text drops stay in RAM, including when the owner closes the panel.
    for url in files {
      guard url.isFileURL, let info = try? url.resourceValues(forKeys: [.fileSizeKey,.isRegularFileKey]),
        info.isRegularFile == true, (info.fileSize ?? Int.max) <= 65536,
        let body = try? String(contentsOf: url, encoding: .utf8) else {
        issue = "Drop a small text file here. Open other files in EditR from Finder."
        return
      }
      request += "\nAttached text from " + url.lastPathComponent + ":\n" + body
    }
    if save {
      guard !brain.importing else { return }
      brain.organize(request)
      QuickAccess.shared.close()
    } else {
      guard request.utf8.count <= WavRRoom.messageLimit else { issue = "Use up to 4096 bytes including files."; return }
      room.start(onAir: false)
      room.setSolo(true)
      if !room.say(request) { issue = "Couldn’t start Solo." }
    }
  }

  private func openChat() {
    adopted = true
    brain.chat.adopt(room)
    brain.area = .chat
    QuickAccess.shared.close()
    QuickAccess.shared.showMain()
  }

  private func startComputer() {
    let session = UsRSession.shared
    guard !session.isBusy, session.mode == .off else { issue = "End the other Computer Use session first."; return }
    guard let app, let bundle = app.bundleIdentifier, !bundle.isEmpty, !UsRGuard.isNeverAllowed(bundle),
      app.processIdentifier == NSWorkspace.shared.frontmostApplication?.processIdentifier else {
      issue = "Check the front app. EditR can’t use it right now."
      return
    }
    let task = "In the front app (" + bundle + "): " + text
    QuickAccess.shared.close()
    UsRBanner.shared.watch()
    session.begin(.onDevice)
    _ = session.submit(task) { answer in
      if session.mode == .onDevice { session.begin(.off) }
      if let answer { Brain.shared.status = answer }
    }
  }
}
