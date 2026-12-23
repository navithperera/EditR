import SwiftUI

struct NameSheet: View {
  let rename: Bool
  @EnvironmentObject var brain: Brain
  @State private var path = ""
  @State private var title = ""
  @State private var folder = "projects"
  @State private var links = true
  /// Kinds of note a person can create: (folder, name, what goes there).
  static let kinds = [
    ("projects", "Project", "Something you are working on or have finished."),
    ("knowledge", "Topic", "Something you know about or are learning."),
    ("knowledge/people", "Person", "Someone in your life."),
    ("journal", "Journal entry", "What happened on a particular day."),
  ]
  var body: some View {
    VStack(spacing: 0) {
      Form {
        Section {
          if rename {
            TextField("Location", text: $path, prompt: Text("projects/garden-planner.md"))
            Toggle("Also update links to it in other notes", isOn: $links)
          } else {
            TextField("Name", text: $title, prompt: Text("What is this note about?"))
            Picker("Kind", selection: $folder) {
              ForEach(Self.kinds, id: \.0) { kind in
                VStack(alignment: .leading) {
                  Text(kind.1)
                  Text(kind.2).editrFont(.caption).foregroundStyle(.secondary)
                }.tag(kind.0)
              }
            }.pickerStyle(.radioGroup)
          }
        } header: {
          Text(rename ? "Rename or move this note" : "New note").editrFont(.title3, weight: .bold)
        } footer: {
          Text(
            rename
              ? "The note's file inside your memory folder. Change the folder part to move it, such as from projects/ to knowledge/."
              : path.isEmpty || title.isEmpty
                ? "Facts about you go in your profile instead; add them with Add Memory."
                : "Saved as \(path) in your memory folder.")
        }
      }
      .formStyle(.grouped)
      .scrollDisabled(true)
      .fixedSize(horizontal: false, vertical: true)
      HStack {
        Spacer()
        Button("Cancel") { brain.sheet = nil }.keyboardShortcut(.cancelAction)
        Button(rename ? "Rename" : "Create Note") {
          let p = path
          if rename, let old = brain.selection {
            brain.change(
              ["notes", "rename", "--from", old, "--to", p] + (links ? ["--update-wikilinks"] : [])
            ) { brain.openNote(p) }
          } else {
            brain.change(["notes", "create", "--path", p, "--title", title]) { brain.openNote(p) }
          }
        }
        .editrButton(.primary).keyboardShortcut(.defaultAction)
        .disabled(!path.hasSuffix(".md") || (!rename && title.trimmingCharacters(in: .whitespaces).isEmpty))
      }.padding([.horizontal, .bottom], 20)
    }
    .frame(width: 460)
    .onAppear {
      if rename {
        path = brain.selection ?? ""
      } else {
        folder = ["project": "projects", "journal": "journal", "knowledge": "knowledge"][brain.area.kind] ?? "projects"
      }
    }
    .onChange(of: title) { updatePath() }
    .onChange(of: folder) { updatePath() }
  }
  private func updatePath() {
    guard !rename else { return }
    let name = title.lowercased().components(separatedBy: CharacterSet.alphanumerics.inverted)
      .filter { !$0.isEmpty }.joined(separator: "-")
    path = name.isEmpty ? "" : "\(folder)/\(name).md"
  }
}
struct AuditFooter: View {
  let text: String
  var body: some View {
    if !text.isEmpty {
      Text(text).editrFont(.caption).foregroundStyle(.secondary).textSelection(.enabled)
    }
  }
}
struct BridgeView: View {
  static let exportPrompt = """
  Prepare a Markdown memory export for my EditR vault. Begin with one line naming yourself, for example "Memory export from ChatGPT". Then use the saved memories and conversation context you can access. Group it under Profile, Preferences & standing instructions, Projects, People, Knowledge, and Dated journal. Use one self-contained fact or instruction per bullet. Preserve my own wording for instructions and preferences. Name the person each fact concerns, especially when I work on someone else's behalf. Include the source and known date where available. Label inferences and uncertainties, keep dated changes in sequence, and flag conflicting versions. Omit guesses, passwords, tokens and duplicate entries. Briefly state which context you could access.
  """
  @EnvironmentObject var brain: Brain
  @State private var tab = "Export Briefing"
  @State private var source = "auto"
  @State private var raw = ""
  @State private var conversation = ""
  @State private var tokens = 1600.0
  @State private var folders: Set<String> = ["profile", "projects", "knowledge", "journal"]
  @State private var brief: Brief?
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      HStack {
        Text("Share Memories with Other AIs").editrFont(.title2)
        Spacer()
        Button("Done") { brain.sheet = nil }
      }
      Picker("Direction", selection: $tab) {
        Text("Give an AI your memories").tag("Export Briefing")
        Text("Bring in memories from an AI").tag("Import Memory Dump")
        Text("Ask connected AIs").tag("Ask")
      }.pickerStyle(.segmented)
      if tab == "Ask" {
        AskForMemories(room: brain.wavr)
      } else if tab == "Export Briefing" {
        Text("Copy a summary of your memories and paste it into a chat with any AI, such as ChatGPT on the web.").editrFont(.callout)
        HStack {
          Text("Include").foregroundStyle(.secondary)
          ForEach(["profile", "projects", "knowledge", "journal"], id: \.self) { f in
            Toggle(
              f.capitalized,
              isOn: Binding(
                get: { folders.contains(f) },
                set: { if $0 { folders.insert(f) } else { folders.remove(f) } })
            ).toggleStyle(.checkbox)
          }
        }
        HStack {
          StyledSlider(
            value: $tokens, range: 200...6000, step: 100, purpose: .amount, label: "Summary length",
            valueLabel: "about \(Int(tokens) * 3 / 4) words", low: .init(title: "Shorter"), high: .init(title: "Longer"))
          Text("about \(Int(tokens) * 3 / 4) words").monospacedDigit().frame(width: 110, alignment: .trailing)
        }
        ScrollView {
          Text(brief?.markdown ?? "").editrMono(.body).textSelection(
            .enabled
          ).frame(maxWidth: .infinity, alignment: .leading)
        }
        HStack {
          Button("Copy Summary", systemImage: "doc.on.doc") {
            if let brief {
              brain.copy(brief.markdown)
              brain.status = "Copied. Paste it at the start of a chat."
            }
          }
          Button("Copy Prompt for Connected AIs", systemImage: "doc.on.clipboard") {
            brain.copy(brain.prompt)
            brain.status = "Copied. Paste it into an AI app connected to EditR to have it compare and update your memories."
          }
        }
      } else {
        HStack {
          Text("1. Copy the prompt and send it to the other AI.  2. Paste its whole reply below.").editrFont(.callout)
          Spacer()
          Button("Copy Prompt", systemImage: "square.and.arrow.up.on.square") {
            brain.copy(Self.exportPrompt)
            brain.status = "Memory export prompt copied."
          }
        }
        TextEditor(text: $raw).editrMono(.body)
          .disabled(brain.importing)
        TextField("Conversation title or ID (optional)", text: $conversation)
          .disabled(brain.importing)
        HStack {
          Picker("From", selection: $source) {
            Text(
              "Detect automatically"
                + (MemoryOrganizerService.detectSource(raw).flatMap { id in
                  MemoryOrganizerService.sources.first { $0.id == id }.map { " (\($0.name))" }
                } ?? "")
            ).tag("auto")
            Divider()
            ForEach(MemoryOrganizerService.sources, id: \.id) { Text($0.name).tag($0.id) }
            Text("Another AI").tag("other-ai")
          }.fixedSize()
          Spacer()
          if brain.importing { ProgressView().controlSize(.small) }
          Button("Add to My Memories", systemImage: "apple.intelligence") {
            brain.organize(raw, source: source == "auto" ? nil : source, conversation: conversation) {
              raw = ""
              conversation = ""
            }
          }.editrButton(.primary)
            // Every statement records which AI it came from, so an unknown export needs a choice.
            .disabled(source == "auto" && MemoryOrganizerService.detectSource(raw) == nil)
            .help(
              source == "auto" && MemoryOrganizerService.detectSource(raw) == nil
                ? "Choose which AI this export came from." : "")
          Button("Save for Later", systemImage: "tray.and.arrow.down") {
            brain.change(["dump", "--content-stdin"], input: raw) {
              brain.status = "Saved in Inbox."
              raw = ""
            }
          }
        }.disabled(raw.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || brain.importing)
      }
      AuditFooter(text: brain.status)
    }.padding(24).frame(width: 620, height: 480).onAppear {
      if brain.bridgeImport {
        tab = "Import Memory Dump"
        brain.bridgeImport = false
      }
    }.task(
      id: folders.sorted().joined() + String(Int(tokens))
    ) {
      do {
        let result = try await brain.engine.run(
          [
            "briefing", "export", "--folders", folders.sorted().joined(separator: ","),
            "--max-tokens", String(Int(tokens)),
          ] + brain.guardArgs, as: Brief.self)
        if !Task.isCancelled { brief = result }
      } catch { if !Task.isCancelled { brain.error = error.localizedDescription } }
    }
  }
}
struct SearchPalette: View {
  @EnvironmentObject var brain: Brain
  @Environment(\.openSettings) var settings
  @State private var query = ""
  @State private var search = ViewResult<[EditrEngineClient.Hit]>()
  @FocusState private var focused: Bool
  @State private var failure = ""
  @State private var registry: [EditRCommand] = []
  @State private var selection = 0
  @State private var monitor: Any?
  private var changeMode: String {
    brain.mode == "direct" ? "Require approval for AI changes" : "Apply AI changes without approval"
  }
  private var commands: [EditRCommand] {
    let extras = ["Clean up message", "Tune message", "Import AI Memories", "Open Memory Folder…", "Open Settings", changeMode]
      .map { name in EditRCommand(id: name, title: name, shortcut: "") { perform(name) } }
    let hits = query.isEmpty ? [] : (search.result(for: query) ?? [])
    let notes = hits.map { h in
      EditRCommand(id: "note/" + h.id, title: h.title, shortcut: h.snippet) { brain.openNote(h.path) }
    }
    return notes + (registry + extras).filter { CommandMatch.matches($0.title, query) }
  }
  private func reload() { registry = EditRCommand.rows(brain, settings: settings) }
  private func handle(_ event: NSEvent) -> Bool {
    guard focused, event.modifierFlags.intersection([.command,.control,.option]).isEmpty,
      (event.window?.firstResponder as? NSTextView)?.hasMarkedText() != true else { return false }
    let rows = commands
    guard !rows.isEmpty else { return false }
    switch event.keyCode {
    case 125, 126: selection = (selection + (event.keyCode == 125 ? 1 : rows.count - 1)) % rows.count
    case 36, 76: if rows.indices.contains(selection) { rows[selection].perform() }
    default: return false
    }
    return true
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      HStack {
        Image(systemName: "magnifyingglass").foregroundStyle(.secondary)
        TextField("Search memories or commands", text: $query)
          .focused($focused).textFieldStyle(.plain)
        Button("Done") { brain.sheet = nil }.keyboardShortcut(.cancelAction)
      }.padding(10).editrField()
      if !failure.isEmpty {
        Label(failure, systemImage: "exclamationmark.triangle").textSelection(.enabled)
      } else if !query.isEmpty && search.result(for: query) == nil {
        ProgressView("Searching…").controlSize(.small)
      }
      let actions = commands
      ChatPicker(rows: actions.map { .init(title: $0.title, detail: $0.shortcut, commandID: $0.id) },
        selection: selection, pick: { row in actions.first(where: { $0.id == row.id })?.perform() },
        edit: { _ in }, empty: "No matching memories or commands.", commands: false)
    }.padding(16).frame(width: 500)
    .onAppear {
      focused = true
      reload()
      monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in handle(event) ? nil : event }
    }
    .onDisappear { if let monitor { NSEvent.removeMonitor(monitor) }; monitor = nil }
    .task {
      await CommandCatalog.shared.refresh()
      await brain.chats.reload()
      reload()
    }
    .task(id: query) {
      selection = 0
      failure = ""
      let term = query
      let token = search.begin(term)
      guard !term.isEmpty else { return }
      do {
        try await Task.sleep(for: .milliseconds(90))
        let result = try await brain.engine.run(
          ["search", "--query", term, "--limit", "12"] + brain.guardArgs,
          as: [EditrEngineClient.Hit].self)
        if !Task.isCancelled { search.finish(token, value: result) }
      } catch {
        if !Task.isCancelled && search.accepts(token) { failure = error.localizedDescription }
      }
    }
  }

  private func perform(_ command: String) {
    brain.sheet = nil
    Task { @MainActor in
      await Task.yield()
      switch command {
      case "Clean up message", "Tune message":
        brain.area = .chat
        let item = brain.chat.shown ?? brain.chat.open()
        brain.chat.selected = item.id
        if !item.room.live {
          item.room.newChat(members: [], saveHistory: true, onAir: WavRRoom.startsOnAir,
            solo: ChatMode.forNewChats == .solo && !item.council.on)
        }
        let target = item.room.tuneTarget(council: item.council.on)
        if command == "Clean up message" { item.room.rewrite(.clean, with: { try await DraftRewriter.clean($0) }) }
        else { item.room.rewrite(.tune, with: { try await TuneGuides.tune($0, target: target) }) }
      case "New Note": brain.sheet = .newNote
      case "Import AI Memories":
        brain.bridgeImport = true
        brain.sheet = .bridge
      case "Open Memory Folder…": brain.choose("open")
      case "Open Settings": settings()
      case "Require approval for AI changes": brain.setting("write_mode", "approval")
      case "Apply AI changes without approval": brain.setting("write_mode", "direct")
      default: break
      }
    }
  }
}
