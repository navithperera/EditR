import AVFoundation
import SwiftUI

/// The sections of Settings, in sidebar order.
enum SettingsPane: String, CaseIterable, Identifiable {
  case general, editor, folder, changes, search, dreamr, ais, chats, models, usage, history, voice, computerUse, shortcuts, phones, checkUp

  /// The sidebar's groups: the app, your memories, AIs, talking and using the Mac, and this Mac.
  static let groups: [(title: String, panes: [SettingsPane])] = [
    ("", [.general, .editor]),
    ("Memories", [.folder, .changes, .search, .dreamr]),
    ("AIs and Chats", [.ais, .chats, .models, .usage, .history]),
    ("Live and Computer Use", [.voice, .computerUse, .shortcuts]),
    ("This Mac", [.phones, .checkUp]),
  ]
  /// What each pane holds, by the names people look for, so the search box can find it.
  var contents: [String] {
    switch self {
    case .general: ["Style", "Theme", "Light and dark appearance", "Accent colour", "Home layout", "Fonts", "Menu bar"]
    case .editor: ["Open notes in", "Editor font", "Text size"]
    case .folder: ["Where memories are saved", "Move your memories", "Snapshots", "Backup", "Private files and folders"]
    case .changes: ["Ask me first", "Apply at once", "File imports with", "Undo history", "Protect note files", "Tidy up older notes"]
    case .search: ["Search by meaning", "Open Atlas in", "Folder lines", "Orbit", "Momentum"]
    case .dreamr: ["Dream Now", "Reorganize on a schedule", "Recent dreams"]
    case .ais: ["Connect Claude, Codex or Gemini", "What each AI may do", "Permissions for AIs", "Setup codes", "AIs on the web", "Other apps", "OpenAI-compatible API", "API key", "Let connected apps ask your AIs", "Questions from apps"]
    case .chats: ["New chats start in", "Solo, Group and Council", "Effort slider", "Check my memories", "Web search", "On air", "Clean up and Tune messages", "Snippets", "Plugins", "Code mode", "Folder access", "Jobs and projects", "Workflows"]
    case .models: ["Gemma", "Holo", "Fast and Medium", "LM Studio", "Download a model", "Load and unload", "Conserve memory"]
    case .usage: ["Plan limits", "Tokens"]
    case .history: ["Saved chats", "Go Live history", "Delete history"]
    case .voice: ["Go Live", "Push to talk", "Push to Live", "Microphone sensitivity", "Pause before sending", "Read replies aloud", "Reply voice", "Speech recognition", "Echo cancellation", "Dictation"]
    case .computerUse: ["Allow without asking", "Driver and executor", "Work in the background", "AI's pointer", "Notes on the screen", "Stop button", "Pace", "Crew", "Tidy what I say", "Diagnostics"]
    case .shortcuts: ["Push to Live shortcut", "Push to talk (dictate)", "Quick capture", "Computer Use shortcut"]
    case .phones: ["Pair a phone", "Other Macs"]
    case .checkUp: ["Fix problems", "Memory use"]
    }
  }
  /// The panes that match what's typed, each with the setting that matched, or "" for the pane itself.
  static func matches(_ text: String) -> [(pane: SettingsPane, setting: String)] {
    let words = text.split(whereSeparator: \.isWhitespace).map(String.init)
    guard !words.isEmpty else { return [] }
    func fits(_ name: String) -> Bool { words.allSatisfy { name.localizedStandardContains($0) } }
    return groups.flatMap(\.panes).flatMap { pane in
      (fits(pane.title) ? [(pane, "")] : []) + pane.contents.filter(fits).map { (pane, $0) }
    }
  }
  var id: String { rawValue }
  var title: String {
    switch self {
    case .general: "General"
    case .editor: "Editor"
    case .folder: "Memory Folder"
    case .changes: "AI Changes"
    case .search: "Search & Atlas"
    case .ais: "Connected AIs"
    case .usage: "Usage"
    case .chats: "Chats"
    case .history: "History"
    case .computerUse: "Computer Use"
    case .models: "Models"
    case .voice: "Live & Voice"
    case .shortcuts: "Shortcuts"
    case .phones: "Devices"
    case .dreamr: "Dream"
    case .checkUp: "Check Up"
    }
  }
  var symbol: String {
    switch self {
    case .general: "gearshape"
    case .editor: "pencil.line"
    case .folder: "folder"
    case .changes: "checkmark.shield"
    case .search: "magnifyingglass"
    case .ais: "point.3.connected.trianglepath.dotted"
    case .usage: "gauge.with.dots.needle.33percent"
    case .chats: "bubble.left.and.bubble.right"
    case .history: "clock.arrow.circlepath"
    case .computerUse: "cursorarrow.rays"
    case .models: "cpu"
    case .voice: "waveform"
    case .shortcuts: "command"
    case .phones: "laptopcomputer.and.iphone"
    case .dreamr: "moon.stars"
    case .checkUp: "stethoscope"
    }
  }
}

// The Settings scene defaults to a preferences toolbar, which reserves a second row
// even with a SwiftUI windowToolbarStyle. Apply the unified style after attachment.
private struct SettingsTitlebar: NSViewRepresentable {
  final class Attachment: NSView {
    override func viewDidMoveToWindow() {
      super.viewDidMoveToWindow()
      Task { @MainActor [weak self] in
        guard let window = self?.window else { return }
        window.toolbarStyle = .unified
        window.titleVisibility = .hidden
      }
    }
  }
  func makeNSView(context: Context) -> Attachment { Attachment() }
  func updateNSView(_ view: Attachment, context: Context) {}
}

/// Every setting in one place, each with a plain explanation of what it does.
struct Preferences: View {
  @EnvironmentObject var brain: Brain
  @Environment(\.theme) private var theme
  @AppStorage("settingsPane") private var pane = SettingsPane.general.rawValue
  @State private var notice = ""
  private var currentPane: SettingsPane {
    pane == "atlas" ? .search : SettingsPane(rawValue: pane) ?? .general
  }
  @State private var find = ""
  var body: some View {
    NavigationSplitView {
      List(selection: Binding(get: { currentPane }, set: { pane = $0.rawValue })) {
        if find.allSatisfy(\.isWhitespace) {
          ForEach(SettingsPane.groups, id: \.title) { group in
            let rows = ForEach(group.panes) { p in Label(p.title, systemImage: p.symbol).tag(p) }
            if group.title.isEmpty { rows } else { Section(group.title) { rows } }
          }
        } else {
          let found = SettingsPane.matches(find)
          if found.isEmpty { Text("No settings match").foregroundStyle(.secondary) }
          ForEach(found.map(Found.init)) { hit in
            Button { pane = hit.pane.rawValue } label: {
              Label {
                VStack(alignment: .leading, spacing: 1) {
                  Text(hit.setting.isEmpty ? hit.pane.title : hit.setting)
                  if !hit.setting.isEmpty { Text(hit.pane.title).editrFont(.caption).foregroundStyle(.secondary) }
                }
              } icon: { Image(systemName: hit.pane.symbol) }
              .frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
          }
        }
      }.navigationSplitViewColumnWidth(205)
        .searchable(text: $find, placement: .sidebar, prompt: "Find a setting")
        .scrollContentBackground(theme.isNative ? .automatic : .hidden)
        .background(theme.isNative ? Color.clear : theme.surface)
    } detail: {
      Group {
        switch currentPane {
        case .general: GeneralSettings()
        case .editor: EditorSettings()
        case .folder: FolderSettings(notice: $notice)
        case .changes: ChangeSettings(notice: $notice)
        case .search: SearchSettings()
        case .ais: AISettings(notice: $notice)
        case .usage: UsageSettings()
        case .chats: ChatsSettings()
        case .history: HistorySettings()
        case .computerUse: ComputerUseSettings()
        case .models: ModelsSettings()
        case .voice: VoiceSettings()
        case .shortcuts: Form { ShortcutSettings() }
        case .phones: PhoneSettings(server: brain.companion)
        case .dreamr: DreamSettings(dreamr: brain.dreamr, mixr: brain.mixr, reorganize: brain.reorganize)
        case .checkUp: CheckUpSettings()
        }
      }
      .formStyle(.grouped)
      .editrCanvas()
      .navigationTitle(currentPane.title)
      .safeAreaInset(edge: .bottom) {
        if !notice.isEmpty {
          Label(notice, systemImage: "info.circle").editrFont(.callout).foregroundStyle(.secondary)
            .frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 20).padding(.bottom, 12)
        }
      }
    }
    .frame(width: 800, height: 580)
    .background(SettingsTitlebar())
    .toolbarBackgroundVisibility(theme.isNative ? .automatic : .hidden, for: .windowToolbar)
    .background(theme.isNative ? Color.clear : theme.canvas)
    .onChange(of: pane) { notice = "" }
    .task { await brain.refresh() }
  }
}

private struct Found: Identifiable {
  let pane: SettingsPane, setting: String
  init(_ hit: (pane: SettingsPane, setting: String)) { (pane, setting) = hit }
  var id: String { pane.rawValue + "/" + setting }
}

/// A label with a one-line explanation under it, for toggles and pickers.
@MainActor private func titled(_ title: String, _ detail: String) -> some View {
  VStack(alignment: .leading, spacing: 2) {
    Text(title)
    Text(detail).editrFont(.caption).foregroundStyle(.secondary)
  }
}

private struct GeneralSettings: View {
  @AppStorage("homeTiles") private var tiles = false
  @EnvironmentObject var brain: Brain
  var body: some View {
    Form {
      Section {
        AppearanceControls()
      } header: {
        Text("Style")
      } footer: {
        Text("System follows your Mac's light or dark setting. Daylight is always light and Midnight always dark.")
      }
      Section {
        Picker("Home layout", selection: $tiles) {
          Label("List", systemImage: "list.bullet").tag(false)
          Label("Tiles", systemImage: "square.grid.2x2").tag(true)
        }.pickerStyle(.segmented)
      }
      FontSettings()
      Section("Menu bar") {
        Toggle(
          isOn: Binding(
            get: { brain.showMenu }, set: { brain.setting("enable_menu_bar_utility", String($0)) })
        ) {
          titled(
            "Keep EditR in the menu bar",
            "Review AI changes, jot down a thought or search from the menu bar. Closing the window keeps EditR running there.")
        }
      }
    }
  }
}

private struct EditorSettings: View {
  @AppStorage("editorMode") private var editorMode = "Edit"
  @AppStorage("editorFont") private var font = "Monospaced"
  @AppStorage("editorSize") private var size = 14.0
  var body: some View {
    Form {
      Section {
        Picker(selection: $editorMode) {
          Text("Edit").tag("Edit")
          Text("Edit and preview side by side").tag("Split")
          Text("Preview").tag("Preview")
        } label: {
          titled("Open notes in", "Preview shows the note as formatted text; Edit shows the Markdown you type.")
        }
        Picker("Font", selection: $font) {
          Text("Fixed width").tag("Monospaced")
          Text("System").tag("System")
        }
        Stepper("Text size: \(Int(size)) pt", value: $size, in: 10...30, step: 1)
      } footer: {
        Text("Notes are plain Markdown files, so any text editor can open them too.")
      }
    }
  }
}

/// Snapshots of the memories and their history in a folder on another disk.
private struct SnapshotsSection: View {
  @EnvironmentObject var brain: Brain
  @ObservedObject private var snapshots = Snapshots.shared
  var body: some View {
    Section {
      LabeledContent {
        Button(snapshots.folder == nil ? "Choose…" : "Change…") { snapshots.choose() }
      } label: {
        titled("Keep snapshots in", snapshots.folder.map(CheckUp.tidy) ?? "No folder chosen. Choose one on another disk, such as an external drive.")
      }
      Toggle(isOn: $snapshots.daily) {
        titled("Make a snapshot each day", "While EditR is open and the folder's drive is connected. The newest \(Snapshots.keep) are kept.")
      }
      .disabled(snapshots.folder == nil)
      HStack {
        Button(snapshots.working ? "Working\u{2026}" : "Make Snapshot Now", systemImage: "externaldrive.badge.plus") {
          Task { await snapshots.make(brain.engine) }
        }
        .disabled(snapshots.folder == nil || snapshots.working || brain.vault == nil)
        Spacer()
        Button("Restore from Snapshot\u{2026}") { Task { await snapshots.restore(brain) } }
          .disabled(snapshots.working)
      }
      if !snapshots.issue.isEmpty {
        Label(snapshots.issue, systemImage: "exclamationmark.triangle").foregroundStyle(.orange).editrFont(.callout)
      }
      ForEach(snapshots.entries.prefix(5)) { entry in
        LabeledContent(entry.date) {
          Button("Show") { NSWorkspace.shared.selectFile(entry.file, inFileViewerRootedAtPath: "") }.editrButton(.plain)
        }
        .editrFont(.caption)
        .help(entry.size)
      }
    } header: {
      Text("Snapshots")
    } footer: {
      Text("A snapshot holds your memory folder and its whole history in one file. History is otherwise kept only on this Mac's disk. Restoring unpacks one into a new folder; nothing you have now is changed.")
    }
    .task { await snapshots.load(brain.engine) }
  }
}

private struct FolderSettings: View {
  @EnvironmentObject var brain: Brain
  @Binding var notice: String
  @State private var ignore = ""
  struct Ignore: Decodable { let content: String }
  var body: some View {
    Form {
      Section {
        LabeledContent("Location") {
          Text(brain.vault?.path ?? "No folder chosen").textSelection(.enabled)
            .multilineTextAlignment(.trailing)
        }
        if brain.vault?.is_cloud_synced == true {
          Label("This folder syncs with a cloud service, so it is backed up and available on your other devices.", systemImage: "icloud")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
        HStack {
          Button("Show in Finder", systemImage: "folder") {
            if let p = brain.vault?.path { NSWorkspace.shared.selectFile(nil, inFileViewerRootedAtPath: p) }
          }.disabled(brain.vault == nil)
          Spacer()
        }
      } header: {
        Text("Where your memories are saved")
      } footer: {
        Text("Each memory is a Markdown file in this folder. EditR's search index and history are kept separately, in EditR's own data folder.")
      }
      Section {
        LabeledContent {
          Button("Open Another Folder…") { brain.choose("open") }
        } label: {
          titled("Use a different folder", "Switch to another folder of memories, such as an Obsidian vault. This folder stays as it is.")
        }
        LabeledContent {
          Button("Move…") { brain.choose("move") }.disabled(brain.vault == nil)
        } label: {
          titled("Move your memories", "Copy them to an empty folder you choose, such as one in iCloud Drive. EditR checks the copy, then uses it. The original stays as a backup.")
        }
      }
      SnapshotsSection()
      Section {
        TextEditor(text: $ignore).editrMono(.body).frame(height: 110)
        HStack {
          Spacer()
          Button("Save Private List") {
            brain.change(["ignore", "set", "--content-stdin"], input: ignore) { notice = "Private list saved." }
          }.disabled(brain.vault == nil)
        }
      } header: {
        Text("Private files and folders")
      } footer: {
        Text("EditR, its search and connected AIs skip anything listed here. Write one folder or file per line, such as health/ or journal/2025-*.md. Lines that start with # are notes to yourself.")
      }
    }
    .task(id: brain.vault?.id) {
      guard brain.vault != nil else { return }
      do {
        ignore = try await brain.engine.run(["ignore", "get"] + brain.guardArgs, as: Ignore.self).content
      } catch { notice = error.localizedDescription }
    }
  }
}

private struct ChangeSettings: View {
  @EnvironmentObject var brain: Brain
  @Binding var notice: String
  var body: some View {
    Form {
      Section {
        ModePicker(style: .full)
      } header: {
        Text("When an AI wants to change a memory")
      }
      Section("Imports") {
        ImporterPicker(mixr: brain.mixr)
      }
      Section("Safety") {
        Toggle(
          isOn: Binding(
            get: { brain.config?.shadow_git_enabled ?? true },
            set: { brain.setting("shadow_git_enabled", String($0)) })
        ) {
          titled("Keep a history of every change", "See what changed and undo it from History. Kept in EditR's own data folder, not with your notes.")
        }
        Toggle(
          isOn: Binding(
            get: { brain.config?.lock_memory_files ?? false },
            set: { brain.setting("lock_memory_files", String($0)) })
        ) {
          titled(
            "Protect note files from other apps",
            brain.vault?.is_cloud_synced == true
              ? "Not available for cloud folders, because the cloud service manages their files."
              : "Makes note files read-only, so other apps can't change them by accident. EditR can still edit them.")
        }.disabled(brain.vault?.is_cloud_synced == true)
      }
      Section {
        LabeledContent {
          Button("Tidy Up…") { Task { notice = await brain.tidyUp() } }
            .disabled(brain.vault == nil)
        } label: {
          titled("Tidy up older notes", "Puts loose profile facts under their categories, marks finished projects as completed, and re-files anything filed under a date (such as a journal day) into real categories, keeping each memory's date. Every change waits in the Review Queue for you.")
        }
      }
    }
  }
}

/// Which AI reads imports and files them: Apple Intelligence, or a connected AI from the
/// council's members.
private struct ImporterPicker: View {
  @ObservedObject var mixr: MixRSession
  @State private var chosen = ImportReaders.chosen?.id ?? ""
  private var choices: [MixRMember] { mixr.roster.filter { $0.engine != .apple && $0.copy == nil } }
  var body: some View {
    Picker(selection: $chosen) {
      Text("Apple Intelligence").tag("")
      ForEach(choices) { Text($0.name + ($0.model.isEmpty ? "" : " · " + $0.model)).tag($0.id) }
    } label: {
      titled(
        "File imports with",
        "The AI that reads what you import and files each memory. A connected AI sends the import to its own service and counts toward its plan. If it fails, Apple Intelligence takes over.")
    }
    .task { await mixr.load() }
    .onChange(of: chosen) { _, id in
      ImportReaders.chosen = choices.first { $0.id == id }
    }
  }
}

private struct SearchSettings: View {
  @EnvironmentObject var brain: Brain
  var body: some View {
    Form {
      Section {
        Toggle(
          isOn: Binding(
            get: { brain.config?.semantic_search ?? false },
            set: { brain.setting("semantic_search", String($0)) })
        ) {
          titled(
            "Search by meaning",
            "Also finds memories that use other words: searching \u{201C}laptop\u{201D} finds \u{201C}Uses a MacBook Pro\u{201D}. Uses Apple's language model on this Mac and about 80 MB of memory while searching.")
        }
      } footer: {
        Text("Without it, search matches the words you type. Both kinds of search are used by connected AIs too.")
      }
      AtlasSettings()
    }
  }
}

private struct AISettings: View {
  @EnvironmentObject var brain: Brain
  @Binding var notice: String
  @State private var client = "Claude Desktop"
  static let clients = [
    "Claude Desktop", "Claude Code", "ChatGPT & Codex", "Cursor", "Google Antigravity", "LM Studio",
  ]
  var body: some View {
    Form {
      AIConnectionsSection()
      AccessLevels()
      IntelligenceAPISection(notice: $notice)
      AskSettings(center: Brain.shared.asks)
      PermissionSettings(notice: $notice)
      Section {
        LabeledContent {
          Button("Copy Prompt") {
            brain.copy(brain.prompt)
            notice = "Prompt copied. Paste it into a chat with the AI."
          }
        } label: {
          titled("AIs on the web", "For chat websites that can't connect: copy a prompt that asks the AI to share what it knows about you, then paste its reply into Add Memories.")
        }
      }
      Section {
        Picker("AI app", selection: $client) {
          ForEach(Self.clients, id: \.self) { Text($0) }
        }
        Text(instructions).editrFont(.callout)
        Text(snippet).editrMono(.caption).textSelection(.enabled)
          .padding(8).frame(maxWidth: .infinity, alignment: .leading)
          .editrField()
        HStack {
          Button("Copy Setup Code", systemImage: "doc.on.doc") {
            brain.copy(snippet)
            notice = "Setup code copied. Paste it into \(client)'s settings, then restart \(client)."
          }
          Spacer()
        }
      } header: {
        Text("Set one up by hand")
      } footer: {
        Text("For any app that connects to MCP servers, or to set one up by hand. Connected AIs read and suggest changes to your memories through EditR, following the rules you set here and in AI Changes.")
      }
    }
  }
  var instructions: String {
    switch client {
    case "ChatGPT & Codex":
      "Add this to the file ~/.codex/config.toml, then restart ChatGPT."
    case "Google Antigravity":
      "Add this in Antigravity's MCP settings, then choose a Gemini model."
    case "Claude Code":
      "Add this to your project's .mcp.json, or run claude mcp add with the same command."
    default:
      "Paste this into \(client)'s MCP settings, then restart \(client)."
    }
  }
  var snippet: String {
    if client == "ChatGPT & Codex" {
      return "[mcp_servers.editr]\ncommand = \"\(brain.engine.executable.path)\"\nargs = [\"mcp\"]"
    }
    var server: [String: Any] = ["command": brain.engine.executable.path, "args": ["mcp"]]
    if client == "Claude Code" { server["type"] = "stdio" }
    let data =
      (try? JSONSerialization.data(
        withJSONObject: ["mcpServers": ["editr": server]],
        options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])) ?? Data()
    return String(decoding: data, as: UTF8.self)
  }
}

/// The API other apps on this Mac use to reach its models.
private struct IntelligenceAPISection: View {
  @EnvironmentObject var brain: Brain
  @ObservedObject private var api = IntelligenceAPI.shared
  @AppStorage(IntelligenceAPI.enabledKey) private var on = false
  @AppStorage(IntelligenceAPI.defaultModelKey) private var chosen = ""
  @State private var models: [String] = []
  @State private var renewing = false
  @Binding var notice: String
  var body: some View {
    Section {
      Toggle(isOn: Binding(get: { on }, set: { on = $0; if $0 { api.start() } else { api.stop() } })) {
        titled("Let other apps use this Mac's AI", "Any app that lets you enter an OpenAI-compatible server can use Apple Intelligence and your LM Studio models through EditR, while EditR is open.")
      }
      if on {
        LabeledContent {
          Button("Copy") { brain.copy(api.address); notice = "Address copied. Paste it where the app asks for a base URL." }
        } label: { titled("Address", api.address) }
        LabeledContent {
          HStack {
            Button("Copy") { brain.copy(api.key); notice = "Key copied. Paste it where the app asks for an API key." }
            Button("New Key…") { renewing = true }
          }.disabled(api.key.isEmpty)
        } label: { titled("Key", "Anyone with this key and access to this Mac can use its models. Give it only to apps you trust.") }
        Picker(selection: $chosen) {
          Text("The first available").tag("")
          ForEach(models, id: \.self) { Text($0 == IntelligenceAPI.appleModel ? "Apple Intelligence" : $0).tag($0) }
          if !chosen.isEmpty, !models.contains(chosen) { Text(chosen + " (not available)").tag(chosen) }
        } label: { titled("Model for “editr”", "Apps can name a model from the list EditR gives them, or use “editr” for this one.") }
        if let used = api.lastUsed {
          LabeledContent("Last used") { Text("\(Text(used, style: .relative)) ago") }
        }
        if !api.issue.isEmpty { Label(api.issue, systemImage: "exclamationmark.triangle").foregroundStyle(.orange) }
      }
    } header: {
      Text("Other apps")
    } footer: {
      Text("Only apps on this Mac can connect. EditR doesn't add your memories or keep what apps send. Claude, Codex and Gemini aren't offered here, because they run on your own plans.")
    }
    .task(id: on) { if on { models = await IntelligenceAPI.available() } }
    .alert("Make a new key?", isPresented: $renewing) {
      Button("New Key") { api.renewKey() }
      Button("Cancel", role: .cancel) {}
    } message: { Text("Apps using the current key stop working until you give them the new one.") }
  }
}

/// How new chats open, and the models on Solo's effort slider.
private struct ChatsSettings: View {
  @AppStorage("chatsStartOnAir") private var startsOnAir = false
  @AppStorage("aiWebSearchDefault") private var searchesByDefault = true
  @AppStorage(ChatMemories.key) private var checksMemories = true
  @AppStorage("chatDefaultMode") private var defaultMode = ChatMode.solo.rawValue
  @AppStorage("soloLimitFallback") private var limitFallback = true
  var body: some View {
    Form {
      Section {
        LabeledContent {
          SlideSwitch(label: "New chats start in", options: ChatMode.ordinary,
            selection: ChatMode(rawValue: defaultMode) ?? .solo, title: \.title) { defaultMode = $0.rawValue }
        } label: {
          titled("New chats start in", ChatMode(rawValue: defaultMode)?.summary ?? "")
        }
        Toggle(isOn: $checksMemories) {
          titled("Check my memories in chats", "In Solo, Group and Council, EditR looks for memories that match each message you send and gives them to the AIs answering. Claude and Codex can also look further themselves. What they read goes to that AI's service; models on this Mac keep it here. Turn it off for one chat in its ⋯ menu. Choose what chats may see beside “editr chats” in Settings › Connected AIs.")
        }
        Toggle(isOn: $searchesByDefault) {
          titled("Web search on for new AIs", "Claude Code, Codex and Gemini that EditR runs can search the web and link their sources, unless you turn it off for one of them. Your searches go to that AI's provider.")
        }
        Toggle(isOn: $startsOnAir) {
          titled("Start new chats on air", "On air, AI chats you already have can join a chat with its invite. Off, a new chat has only you and the AIs EditR runs until you turn On Air on.")
        }
      } header: {
        Text("New chats")
      } footer: {
        Text("Switch any chat between Solo, Group and Council at the top of the chat. Its messages stay.")
      }
      SoloLevelsSection()
      Section {
        Toggle(isOn: $limitFallback) {
          titled("Use another stop when an AI is at its limit", "When Solo's AI has used up its plan's 5-hour or weekly limit, the nearest stop with another AI answers instead, and the chat says so. Limits come from Settings › Usage and from the AI's own errors.")
        }
      }
      RoutingSettings()
      WriterSettings(mixr: Brain.shared.mixr)
      SnippetSettings()
      ChatAccessSettings()
      CodeSettings()
      PluginSettings()
      JobsSettings()
      WorkflowSettings()
    }
  }
}

/// How AIs use this Mac: the mode chats start in, the models, how they work, and what they may do
/// without asking.
private struct ComputerUseSettings: View {
  /// Only the Go Live section, for Live & Voice; it shares the driver and executor pickers.
  var goLiveOnly = false
  @AppStorage("usrAllowWithoutAsking") private var allowsComputer = false
  @AppStorage("usrAllowCommitting") private var allowsCommitting = false
  @AppStorage("settingsPane") private var pane = SettingsPane.general.rawValue
  @AppStorage(SpokenTidying.key) private var tidy = ""
  @AppStorage("usrDefaultMode") private var defaultMode = UsRMode.off.rawValue
  /// The executor's mode for new chats, kept while new chats are off.
  @AppStorage("usrExecutorMode") private var executorMode = UsRMode.direct.rawValue
  @AppStorage(UsRStopStyle.key) private var stopStyle = UsRStopStyle.both.rawValue
  @AppStorage(UsRPace.key) private var paceLevel = UsRPace.balanced.level
  @AppStorage("usrBorrowScreen") private var borrowsScreen = true
  @AppStorage(ScreenNotes.enabledKey) private var addsNotes = true
  @AppStorage(ScreenNotes.limitKey) private var notesLimit = 5
  @AppStorage(HandsFree.modeKey) private var handsFreeMode = UsRMode.direct.rawValue
  @AppStorage(HandsFree.backgroundKey) private var handsFreeBackground = false
  @State private var handsFreeChoice = HandsFree.choice
  @State private var localModels: [String] = []
  /// Bumped when an executor changes, so the pickers read it again.
  @State private var changed = 0
  @ObservedObject private var usr = UsRSession.shared
  @ObservedObject private var lmStudio = LocalModels.shared
  @State private var installed: Set<AICommand.Kind> = []

  // New chats: off, driven by the chat's AI, or the executor alone.
  private enum ChatDriver: String { case off, ai, none }
  private var chatDriver: ChatDriver {
    switch UsRMode(rawValue: defaultMode) ?? .off {
    case .off, .hands: .off
    case .onDevice: .none
    default: .ai
    }
  }
  private var chatExecutor: UsRExecutor {
    let mode = UsRMode(rawValue: defaultMode) ?? .off
    return UsRExecutor.of(mode == .off ? UsRMode(rawValue: executorMode) ?? .direct : mode) ?? .driver
  }
  private func setChat(driver: ChatDriver, executor: UsRExecutor) {
    executor.choose()
    let alone = driver == .none && executor.worksAlone
    executorMode = executor.mode(alone: false).rawValue
    defaultMode = driver == .off ? UsRMode.off.rawValue : executor.mode(alone: alone).rawValue
    changed += 1
  }

  // Go Live: its driver, or none with a model on this Mac alone, and its executor.
  private var goLiveExecutor: UsRExecutor {
    switch handsFreeChoice {
    case .local(let local): .local(local)
    case .lmStudio, .apple: .local(UsRDriver.local)
    case .command: UsRExecutor.of(UsRMode(rawValue: handsFreeMode) ?? .direct) ?? .driver
    }
  }
  private func setGoLive(driver: HandsFree.Choice, executor: UsRExecutor) {
    var driver = driver
    var executor = executor
    executor.choose()
    if case .local = driver {
      // No driver: only a model on this Mac works alone.
      if case .local(let local) = executor { driver = .local(local) } else { executor = .local(UsRDriver.local); driver = .local(UsRDriver.local) }
    } else if case .command = driver {
      handsFreeMode = executor.mode(alone: false).rawValue
    } else if !executor.worksAlone {
      // A planner on this Mac hands steps to a model on this Mac.
      executor = .local(UsRDriver.local)
    }
    HandsFree.choice = driver
    handsFreeChoice = driver
    changed += 1
  }
  private var goLiveDrivers: [HandsFree.Choice] {
    HandsFree.choices(installed: installed, local: localModels, apple: HandsFree.appleAvailable, current: handsFreeChoice).filter {
      if case .local = $0 { false } else { true }
    }
  }
  private func executors(for driver: HandsFree.Choice?) -> [UsRExecutor] {
    let all = UsRExecutor.choices(installed: installed)
    switch driver {
    case .command?, nil: return all
    default: return all.filter(\.worksAlone)
    }
  }
  private func available(_ executor: UsRExecutor) -> Bool {
    if case .local(let local) = executor { return local.pick(from: localModels) != nil }
    return true
  }
  /// The effort of a cloud executor; a model on this Mac sets its own under Executors on this Mac.
  @ViewBuilder private func executorEffort(_ executor: UsRExecutor) -> some View {
    if case .cloud(let hands) = executor {
      EffortPicker(engine: hands.kind.rawValue, model: hands.model, title: "Executor effort", detail: "How hard \(hands.name) thinks at each hand-off. Lower is quicker.")
    }
  }
  private func executorPicker(_ selection: Binding<UsRExecutor>, choices: [UsRExecutor]) -> some View {
    Picker(selection: selection) {
      ForEach(choices, id: \.self) { executor in
        Text(executor.title + (available(executor) ? "" : " (no model)")).tag(executor).selectionDisabled(!available(executor))
      }
    } label: {
      titled("Executor", selection.wrappedValue.detail)
    }
  }

  var body: some View {
    // Read so a new choice redraws the pickers. An .id on a Form section instead makes macOS draw
    // sections twice.
    let _ = changed
    return Group {
      if goLiveOnly { goLive } else { Form { computerUse } }
    }
    .task {
      installed = Set(await Task.detached { AICommand.installed() }.value.map(\.kind))
      // Codex's and Gemini's model lists, for Go Live's driver.
      if Brain.shared.mixr.tools.isEmpty { await Brain.shared.mixr.load() }
      localModels = await LMStudio.models()
      await LocalModels.shared.refresh()
      handsFreeChoice = HandsFree.choice
      changed += 1
    }
  }

  @ViewBuilder private var computerUse: some View {
      Section {
        ComputerUsePermissions()
        Toggle(isOn: $allowsComputer) {
          titled("Allow Computer Use without asking", "AIs see the screen and use apps as soon as Computer Use is on, without asking each time. EditR, password managers, Privacy and Security settings and password fields stay off limits, terminals stay look-only, and Stop still works.")
        }
        Toggle(isOn: $allowsCommitting) {
          titled("Also allow Send, Pay and Delete", "Off, buttons such as Send, Submit, Pay, Buy, Delete, Post or Confirm ask every time, with the screenshot.")
        }
      } header: {
        Text("Permissions")
      } footer: {
        Text("Grant both once and Computer Use is ready whenever you turn it on. macOS keeps them until you turn them off in System Settings › Privacy & Security.")
      }
      Section {
        Picker(selection: Binding(get: { chatDriver }, set: { setChat(driver: $0, executor: chatExecutor) })) {
          Text("Off: chats don't use your Mac until you turn it on").tag(ChatDriver.off)
          Text("The chat's AI").tag(ChatDriver.ai)
          Text("None: the executor works alone").tag(ChatDriver.none).selectionDisabled(!chatExecutor.worksAlone)
        } label: {
          titled("Driver", "The AI that plans and decides. In a chat, it's one of the chat's AIs: Claude, Codex or Gemini with any executor; Apple Intelligence or a model in LM Studio with an executor on this Mac. Set its effort beside it in the chat.")
        }
        executorPicker(
          Binding(get: { chatExecutor }, set: { setChat(driver: chatDriver == .none && !$0.worksAlone ? .ai : chatDriver, executor: $0) }),
          choices: UsRExecutor.choices(installed: installed))
        executorEffort(chatExecutor)
      } header: {
        Text("New chats")
      } footer: {
        Text("The driver plans; the executor looks at the screen and clicks. You can change both in any chat's Computer Use menu.")
      }
      Section {
        Toggle(isOn: $usr.background) {
          titled("Work in the background", "The AI uses only the app it opened, without your pointer or keyboard, so you can keep working.")
        }
        Toggle(isOn: $borrowsScreen) {
          titled("Borrow the screen when needed", "In the background, a step that needs the real pointer, such as a drag, takes the screen for a moment, then puts back your app and pointer. Off, those steps fail instead.")
        }
        .disabled(!usr.background)
      } header: {
        Text("While it works")
      }
      Section {
        Toggle(isOn: $usr.showPointer) {
          titled("Show the AI's pointer", "An orange pointer with the AI's name shows where it's about to click.")
        }
        Toggle(isOn: $addsNotes) {
          titled("Let AIs add notes to the screen", "Claude, Codex or Gemini can outline something and put a short note beside it, in Computer Use and Go Live. Clicks go through notes. They go when you clear them, switch apps or press ⌃⌥Esc, or when what they point at moves.")
        }
        LabeledContent {
          Stepper(value: $notesLimit, in: ScreenNotes.limits) { Text("\(notesLimit)").monospacedDigit() }.fixedSize()
        } label: {
          titled("Notes at once", "An AI has to remove a note before it adds another past this.")
        }
        .disabled(!addsNotes)
        Picker(selection: $stopStyle) {
          ForEach(UsRStopStyle.allCases, id: \.self) { Text($0.title).tag($0.rawValue) }
        } label: {
          titled("How to stop", "What the banner shows while an AI uses your Mac. ⌃⌥Esc stops Computer Use whichever you choose.")
        }
        UsRStopPreview(style: UsRStopStyle(rawValue: stopStyle) ?? .both)
      } header: {
        Text("What you see")
      }
      Section {
        VStack(alignment: .leading, spacing: 6) {
          HStack {
            titled("Pace", "How much the driver hands the executor at once. More is faster, and the executor makes more of the choices. At every pace it stops at the first surprise, and every action is checked the same way.")
            Spacer()
            Text(UsRPace(paceLevel).title).foregroundStyle(.secondary).monospacedDigit()
          }
          StyledSlider(
            value: Binding(get: { Double(paceLevel) }, set: { paceLevel = Int($0.rounded()) }), range: 0...4, step: 1,
            purpose: .rate, origin: Double(UsRPace.balanced.level), label: "Pace", valueLabel: UsRPace(paceLevel).title,
            low: .init(title: "Careful: one step at a time", symbol: "tortoise"),
            high: .init(title: "Fast: the whole task at once", symbol: "hare"))
          Text(UsRPace(paceLevel).detail).editrFont(.caption).foregroundStyle(.secondary)
        }
        LabeledContent {
          CrewEditor().frame(maxWidth: 360)
        } label: {
          titled("Crew", "The workers when the executor is a crew. They work at the same time in the background, each in its own app; EditR starts only as many as fit in free memory.")
        }
        Picker(selection: $tidy) {
          Text("Off").tag(SpokenTidying.off.rawValue)
          if HandsFree.appleAvailable || tidy == SpokenTidying.apple.rawValue { Text("Apple Intelligence").tag(SpokenTidying.apple.rawValue) }
          if Gemma.ready || tidy == SpokenTidying.gemma.rawValue { Text("Gemma").tag(SpokenTidying.gemma.rawValue) }
        } label: {
          titled("Tidy what I say", "In On-Device, takes out rambling and false starts before Fast or Medium starts. If you changed your mind partway, you see the steps before anything runs. Clear instructions run straight away.")
        }
      } header: {
        Text("How the driver and executor work together")
      }
      Section {
        LabeledContent {
          Button("Open Models") { pane = SettingsPane.models.rawValue }
        } label: {
          titled("Models on this Mac", lmStudio.running || !lmStudio.checked
            ? "Download, load and choose the Fast and Medium models." : "Medium needs LM Studio, which isn't answering. Fast runs without it.")
        }
        LabeledContent {
          Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting([UsRDiagnostics.write()]) }
        } label: {
          titled("Diagnostics", "Timings and event types only, never your words, pictures or what was clicked.")
        }
      }
  }

  @ViewBuilder private var goLive: some View {
      Section {
        Picker(selection: Binding(get: { handsFreeChoice.isLocal ? nil : handsFreeChoice }, set: { setGoLive(driver: $0 ?? .local(UsRDriver.local), executor: goLiveExecutor) })) {
          ForEach(goLiveDrivers, id: \.self) { Text($0.name).tag(Optional($0)) }
          Divider()
          Text("None: the executor works alone").tag(HandsFree.Choice?.none)
        } label: {
          titled("Driver", "The AI you talk to when you press Go Live on Home. Haiku is the quickest; Opus and Fable think hardest. With a model on this Mac or Apple Intelligence, nothing leaves your Mac.")
        }
        switch handsFreeChoice {
        case .command(let hands):
          EffortPicker(engine: hands.kind.rawValue, model: hands.model, title: "Driver effort", detail: "How hard \(hands.name) thinks before each reply. Higher is more careful and slower.")
        case .lmStudio(let model):
          EffortPicker(engine: UsREffort.lmStudio, model: model, title: "Driver effort", detail: "Sent to LM Studio as reasoning effort. Models that don't think ignore it.")
        case .local, .apple:
          EmptyView()
        }
        executorPicker(
          Binding(get: { goLiveExecutor }, set: { setGoLive(driver: handsFreeChoice, executor: $0) }),
          choices: executors(for: handsFreeChoice.isLocal ? .local(.holo) : handsFreeChoice))
        executorEffort(goLiveExecutor)
        Toggle(isOn: $handsFreeBackground) {
          titled("Go Live works in the background", "Off, it uses the full screen while you watch, with the bubble at the top of the screen. On, it works in one app's window and leaves your pointer alone.")
        }
      } header: {
        Text("Go Live, hands-free")
      } footer: {
        Text("Go Live starts Computer Use with Live voice and steps EditR aside. Approvals and choices show in the bubble at the top of the screen: click, or say “allow”, “deny” or the option.")
      }
  }
}

/// Speech recognition for Live voice and dictation, and how Live talks back.
private struct VoiceSettings: View {
  @AppStorage(SpeechEngine.key) private var engine = SpeechEngine.analyzer.rawValue
  @AppStorage(SpeechEngine.folderKey) private var folderPath = ""
  @AppStorage(LiveReplies.key) private var replies = LiveReplies.saved.rawValue
  @AppStorage(LiveBubble.key) private var showsBubble = true
  @AppStorage("liveInterrupts") private var interrupts = true
  @AppStorage(LiveVoice.nearVoiceKey) private var nearVoiceOnly = true
  @AppStorage(LiveTalkKey.key) private var talkKey = LiveTalkKey.handsFree.rawValue
  @AppStorage(LiveVoice.pushToLiveKey) private var pushToLive = false
  @AppStorage("talkToWriter") private var cleansDictation = false
  @AppStorage("speakChatReplies") private var speaksChat = false
  @AppStorage(VoiceActivity.Gate.sensitivityKey) private var sensitivity = 0.5
  @AppStorage(LiveVoice.pauseKey) private var pause = 1.1
  @AppStorage(LiveVoice.voiceProcessingKey) private var processesVoice = true
  @AppStorage(UsRListener.key) private var listener = UsRListener.driver.rawValue
  @State private var problem = ""
  var body: some View {
    let model = SpeechEngine.parakeetFolder
    Form {
      ComputerUseSettings(goLiveOnly: true)
      Section {
        Picker(selection: $talkKey) {
          ForEach(LiveTalkKey.allCases, id: \.self) { Text($0.title).tag($0.rawValue) }
        } label: {
          titled("Listen", "Hands-free, Live listens all the time and sends what you say when you pause. With push to talk, Live hears you only while it's down and sends what you said when you let go, so nobody else sets it off. Outside EditR, the key needs EditR allowed in Accessibility. You can also right-click the microphone in Live.")
        }
        Toggle(isOn: $pushToLive) {
          titled("Push to Live", "Keep Live ready without it listening. After \(Int(LiveVoice.restAfter)) seconds with nothing happening, it shrinks to a small button at the right of the screen and turns the microphone off. Press the button to talk again. You can also give it a shortcut in Shortcuts.")
        }
        Toggle(isOn: $nearVoiceOnly) {
          titled("Listen only to the voice nearest the Mac", "Hands-free, only speech clearly louder than the room starts Live, and a word or two on its own is dropped unless it's a command such as “stop” or “allow”. This keeps people talking nearby from setting Live off; speak at a normal level. Applies the next time Live starts.")
        }
        .disabled(talkKey != LiveTalkKey.handsFree.rawValue)
        // Each slider on its own line under its title, full width, so the tracks line up.
        VStack(alignment: .leading, spacing: 8) {
          titled("Microphone sensitivity", "More hears quieter speech; less needs a clearer, closer voice and ignores more of the room. Changes Live at once, and dictation the next time it starts.")
          sliderRow(sensitivityWord) {
            StyledSlider(
              value: $sensitivity, range: 0...1, step: 0.1, purpose: .rate, origin: 0.5, label: "Microphone sensitivity",
              valueLabel: sensitivityWord, low: .init(title: "Less"), high: .init(title: "More"))
          }
        }
        VStack(alignment: .leading, spacing: 8) {
          titled("Pause before sending", "Hands-free, how long you stay quiet before Live sends what you said. Longer gives you time to think mid-sentence. Applies the next time Live starts.")
          sliderRow(pauseWord) {
            StyledSlider(
              value: $pause, range: 0.5...3, step: 0.1, purpose: .amount, label: "Pause before sending",
              valueLabel: pauseWord, low: .init(title: "Less"), high: .init(title: "More"))
          }
        }
        .disabled(talkKey != LiveTalkKey.handsFree.rawValue)
        Toggle(isOn: $interrupts) {
          titled("Talking over a reply stops it", "Start speaking while EditR reads a reply and it stops, along with any AI still writing, and listens to you. Off, EditR ignores what it hears while it speaks.")
        }
        Picker(selection: $listener) {
          ForEach(UsRListener.allCases, id: \.self) { Text($0.title).tag($0.rawValue) }
        } label: {
          titled("While Computer Use works, talk to", "The driver holds the plan, so it can change course and tell the model clicking. Talking to the model clicking is quicker for small fixes, and the driver hears what you said in its report.")
        }
      } header: {
        Text("Listening")
      } footer: {
        Text("Start Live with the waveform button beside a chat's message box. Say “pause”, “continue” or “stop” to control Computer Use at once.")
      }
      Section {
        Picker(selection: $replies) {
          ForEach(LiveReplies.allCases, id: \.self) { Text($0.title).tag($0.rawValue) }
        } label: {
          titled("When an AI replies", "Read aloud, EditR says each reply's first few sentences; the rest stays in the chat. Silently, replies show in the bubble at the top of the screen, so EditR can stay behind your other windows.")
        }
        Toggle(isOn: $showsBubble) {
          titled("Show Live at the top of the screen when EditR is behind", "The bubble at the top of the screen shows what EditR hears, the latest reply and anything waiting for you, with buttons to mute or end Live. Computer Use shows there too.")
        }
        .disabled(replies == LiveReplies.bubble.rawValue)
      } header: {
        Text("Replies")
      }
      ReplyVoiceSection()
      Section {
        Picker(selection: $engine) {
          Text(SpeechEngine.analyzer.title).tag(SpeechEngine.analyzer.rawValue).selectionDisabled(!AppleTranscriber.isAvailable)
          Text(SpeechEngine.apple.title).tag(SpeechEngine.apple.rawValue)
          Text(model.map { Parakeet.displayName($0) + " (on this Mac)" } ?? SpeechEngine.parakeet.title)
            .tag(SpeechEngine.parakeet.rawValue)
            .selectionDisabled(model == nil)
        } label: {
          titled("Recognise speech with", "For Live voice and the microphone button. All run on this Mac. Apple’s transcriber writes the most natural text, with punctuation and capitals, and is quick. Parakeet can be better with names and technical words.")
        }
        LabeledContent {
          Button("Choose Folder…") { choose() }
        } label: {
          if let model {
            titled("Parakeet model", model.path.replacingOccurrences(of: NSHomeDirectory(), with: "~"))
          } else {
            titled("Parakeet model", "None found. EditR uses a Parakeet Core ML model another app already downloaded, such as FluidVoice; it doesn't download one itself.")
          }
        }
        Toggle(isOn: $processesVoice) {
          titled("Echo cancellation and noise suppression", "Apple's voice processing on the microphone: EditR doesn't hear its own replies, and background noise is turned down. Applies the next time Live starts.")
        }
        if !problem.isEmpty { Text(problem).editrFont(.caption).foregroundStyle(.orange) }
      } header: {
        Text("Microphone and speech recognition")
      } footer: {
        if engine == SpeechEngine.parakeet.rawValue, model != nil {
          Text("The first time after EditR opens, Parakeet takes a few seconds to load.")
        }
      }
      Section("Dictation") {
        Toggle(isOn: $cleansDictation) {
          titled("Clean up what I dictate", "After push to talk or the microphone button, tidies rambling before you review the draft.")
        }
        Toggle(isOn: $speaksChat) {
          titled("Speak replies in the selected chat", "Reads replies aloud even when Live is off.")
        }
      }
    }
  }

  private var sensitivityWord: String {
    sensitivity == 0.5 ? "Usual" : (sensitivity > 0.5 ? "+" : "−") + "\(Int((abs(sensitivity - 0.5) * 10).rounded()))"
  }
  /// A slider with its value at the right, in a fixed width so tracks line up.
  private func sliderRow(_ value: String, @ViewBuilder slider: () -> some View) -> some View {
    HStack(spacing: 10) {
      slider()
      Text(value).monospacedDigit().foregroundStyle(.secondary).frame(width: 48, alignment: .trailing)
    }
  }
  private var pauseWord: String { pause.formatted(.number.precision(.fractionLength(1))) + " s" }

  private func choose() {
    let panel = NSOpenPanel()
    panel.canChooseDirectories = true
    panel.canChooseFiles = false
    panel.directoryURL = Parakeet.modelsFolder
    panel.message = "Choose a Parakeet Core ML model folder (with Preprocessor, Encoder, Decoder and JointDecision)."
    guard panel.runModal() == .OK, let url = panel.url else { return }
    if Parakeet.isModel(url) {
      folderPath = url.path
      engine = SpeechEngine.parakeet.rawValue
      problem = ""
    } else {
      problem = "That folder isn't a Parakeet Core ML model."
    }
  }
}

/// The voice Live reads replies in: an Apple voice or a speech model on this Mac, with a sample.
private struct ReplyVoiceSection: View {
  @AppStorage(ReplyVoice.engineKey) private var engine = ReplyVoice.Engine.apple.rawValue
  @AppStorage(ReplyVoice.voiceKey) private var voiceID = ""
  @AppStorage(ReplyVoice.rateKey) private var rate = 1.0
  @AppStorage(ReplyVoice.serverKey) private var server = ReplyVoice.defaultServer
  @AppStorage(ReplyVoice.serverModelKey) private var serverModel = ReplyVoice.defaultServerModel
  @AppStorage(ReplyVoice.serverVoiceKey) private var serverVoice = ReplyVoice.defaultServerVoice
  @ObservedObject private var preview = VoicePreview.shared
  @State private var voices: [AVSpeechSynthesisVoice] = []
  var body: some View {
    Section {
      Picker(selection: $engine) {
        ForEach(ReplyVoice.Engine.allCases, id: \.self) { Text($0.title).tag($0.rawValue) }
      } label: {
        titled("Read replies with", "Apple voices are built in; Premium and Enhanced ones sound far more natural than the compact voices macOS starts with. The system voice is the one chosen in Spoken Content, which can be a Siri voice. A speech model such as Kokoro, served on this Mac, sounds most natural.")
      }
      if engine == ReplyVoice.Engine.system.rawValue {
        LabeledContent {
          Button("Choose in Spoken Content…") { ReplyVoice.openVoiceDownloads() }
        } label: {
          titled("System voice", "Apple keeps Siri voices for macOS itself, so EditR uses them through the system voice: choose a Siri voice as System Voice in Accessibility › Spoken Content.")
        }
      }
      if engine == ReplyVoice.Engine.apple.rawValue {
        Picker(selection: $voiceID) {
          Text("The most natural installed" + (voices.first.map { " (\($0.name))" } ?? "")).tag("")
          Divider()
          ForEach(voices, id: \.identifier) { Text(ReplyVoice.label($0)).tag($0.identifier) }
        } label: {
          titled("Voice", "Premium voices first, then Enhanced, then compact.")
        }
        if AVSpeechSynthesizer.personalVoiceAuthorizationStatus == .notDetermined {
          Button("Use My Personal Voice…", systemImage: "person.wave.2") {
            Task {
              await ReplyVoice.allowPersonalVoice()
              voices = ReplyVoice.voices()
            }
          }
        }
        if voices.allSatisfy({ ReplyVoice.rank($0) == 3 }) {
          LabeledContent {
            Button("Get Voices…") { ReplyVoice.openVoiceDownloads() }
          } label: {
            titled("Only compact voices are installed", "They sound robotic. In System Settings › Accessibility › Spoken Content › System Voice › Manage Voices, download a Premium voice such as Zoe or Ava, then come back.")
          }
        }
      } else {
        TextField("Address", text: $server, prompt: Text(ReplyVoice.defaultServer))
        TextField("Model", text: $serverModel, prompt: Text(ReplyVoice.defaultServerModel))
        TextField("Voice", text: $serverVoice, prompt: Text(ReplyVoice.defaultServerVoice))
        if !ReplyVoice.Server.saved.isLocal {
          Text("The address must be on this Mac (127.0.0.1 or localhost), so replies don’t leave it.").editrFont(.caption).foregroundStyle(.orange)
        }
      }
      VStack(alignment: .leading, spacing: 4) {
        HStack {
          Text("Speed")
          StyledSlider(
            value: $rate, range: 0.8...1.3, step: 0.05, purpose: .rate, origin: 1, label: "Speed",
            valueLabel: rate.formatted(.number.precision(.fractionLength(2))) + " times",
            low: .init(title: "Slower", symbol: "tortoise"), high: .init(title: "Faster", symbol: "hare"))
          Text(rate.formatted(.number.precision(.fractionLength(2))) + "×").monospacedDigit().foregroundStyle(.secondary)
        }
      }
      HStack {
        Button(preview.playing ? "Stop" : "Play a Sample", systemImage: preview.playing ? "stop.fill" : "play.fill") {
          if preview.playing { preview.stop() } else { preview.play() }
        }
        if !preview.issue.isEmpty { Text(preview.issue).editrFont(.caption).foregroundStyle(.orange).lineLimit(2) }
      }
    } header: {
      Text("Reply voice")
    } footer: {
      if engine == ReplyVoice.Engine.system.rawValue {
        Text("If the system voice can't speak, an Apple voice reads the reply.")
      } else if engine == ReplyVoice.Engine.server.rawValue {
        Text("Any server with an OpenAI-style /v1/audio/speech endpoint works, such as Kokoro-FastAPI or mlx-audio. If it doesn’t answer, an Apple voice reads the reply.")
      }
    }
    .task { voices = ReplyVoice.voices() }
    .onDisappear { preview.stop() }
  }
}

private struct AtlasSettings: View {
  @AppStorage("atlasLayout") private var layout = AtlasLayout.orbit
  @AppStorage("atlasShowsLayoutPicker") private var showsLayoutPicker = true
  @AppStorage("atlasFolderGuides") private var folderGuides = true
  @AppStorage("atlasMomentumOn") private var momentumOn = true
  @AppStorage("atlasMomentum") private var momentum = 0.5
  @AppStorage("atlasOrbitReversed") private var orbitReversed = false
  var body: some View {
    Section("Atlas") {
      LabeledContent("Open Atlas in") { AtlasLayoutPicker(layout: $layout, title: "Open Atlas in") }
      Text(layout.hint).editrFont(.caption).foregroundStyle(.secondary)
    }
    Section {
      Text("Sets the starting view each time you open Atlas. Switching views there won’t change this setting.").editrFont(.caption).foregroundStyle(.secondary)
      Toggle(isOn: $showsLayoutPicker) {
        titled("Show view buttons above the atlas", "Switch layouts without opening Settings.")
      }
      Toggle(isOn: $folderGuides) {
        titled("Show folder lines", "Dotted lines join memories saved in the same folder, in Orbit and Clusters.")
      }
    }
    Section {
      Picker(selection: $orbitReversed) {
        Text("Follows your finger").tag(false)
        Text("Moves the other way").tag(true)
      } label: {
        titled("Dragging Orbit", orbitReversed ? "Like scrolling a page." : "The globe turns the way you drag, as if you were holding it.")
      }
      Toggle(isOn: $momentumOn) {
        titled("Keep Orbit spinning after a drag", "Let go mid-drag and the globe carries on turning, slowing to a stop. Grab it or click a memory to stop it.")
      }
      LabeledContent("Momentum") {
        StyledSlider(
          value: $momentum, range: 0.1...1, purpose: .rate, origin: 0.5, label: "Momentum",
          valueLabel: momentum < 0.4 ? "Light" : momentum > 0.7 ? "Heavy" : "Medium",
          low: .init(title: "Light"), high: .init(title: "Heavy"))
      }
      .disabled(!momentumOn)
      .help("Light stops soon after you let go; Heavy glides on for longer.")
    } footer: {
      Text("Orbit never spins on its own when Reduce Motion is on in System Settings › Accessibility › Display.")
    }
  }
}

/// How AI changes reach memories: through the Review Queue, or straight into the notes.
struct ModePicker: View {
  enum Style { case compact, full }
  var style = Style.compact
  @EnvironmentObject var brain: Brain
  var body: some View {
    let mode = Binding(get: { brain.mode }, set: { brain.setting("write_mode", $0) })
    switch style {
    case .compact:
      Picker("AI changes", selection: mode) {
        Text("Ask me first").tag("approval")
        Text("Apply at once").tag("direct")
      }.pickerStyle(.segmented)
    case .full:
      Picker("AI changes", selection: mode) {
        titled("Ask me first", "Changes wait in the Review Queue until you approve them.").tag("approval")
        titled("Apply at once", "Changes are saved straight away. You can still undo them from History.").tag("direct")
      }.pickerStyle(.radioGroup).labelsHidden()
    }
  }
}
/// The menu bar panel: WavR status, a small Atlas, changes waiting for review, a quick
/// way to add a memory, and search.
struct MenuUtility: View {
  @EnvironmentObject var brain: Brain
  @Environment(\.openWindow) var openWindow
  @State private var capture = ""
  @State private var query = ""
  @State private var hits: [EditrEngineClient.Hit] = []
  @State private var preview = ViewResult<String>()
  @State private var expanded: String?
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 14) {
        HStack {
          Text(brain.vault?.name ?? "EditR").editrFont(.headline)
          Spacer()
          ChatHubStatus(chat: brain.chat)
        }
        PermissionCards(center: brain.permissions, compact: true)
        AskCards(center: brain.asks, compact: true)
        if brain.vault != nil {
          MiniAtlas { path in
            open()
            brain.area = .atlas
            brain.selection = path
          }
          review
          Divider()
          VStack(alignment: .leading, spacing: 6) {
            Text("Add a memory").editrFont(.subheadline, weight: .bold)
            TextField("A thought or fact to remember…", text: $capture, axis: .vertical).lineLimit(1...4)
            HStack {
              Button("Add", systemImage: "apple.intelligence") {
                brain.organize(capture, source: "user") { capture = "" }
              }.help("Apple Intelligence files it in the right note")
              Button("Save for Later", systemImage: "tray.and.arrow.down") {
                brain.change(["dump", "--content-stdin"], input: capture) {
                  capture = ""
                  brain.status = "Saved in the Inbox. Organize it later from the main window."
                }
              }
              Spacer()
            }.disabled(capture.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || brain.importing)
            Button("Add Memories from Clipboard", systemImage: "list.clipboard") {
              if let t = NSPasteboard.general.string(forType: .string) {
                brain.organize(t)
              } else {
                brain.status = "The clipboard has no text."
              }
            }.buttonStyle(.link).disabled(brain.importing)
              .help("Organize a memory export you copied from another AI")
          }
          Divider()
          TextField("Search memories", text: $query).textFieldStyle(.roundedBorder)
          ForEach(hits) { h in
            VStack(alignment: .leading, spacing: 2) {
              HStack {
                Button(h.title) {
                  open()
                  brain.openNote(h.path)
                }.buttonStyle(.link)
                Spacer()
                Button {
                  brain.copy(h.snippet)
                } label: {
                  Image(systemName: "doc.on.doc")
                }.buttonStyle(.plain).help("Copy this memory")
              }
              Text(h.snippet).lineLimit(2).editrFont(.caption).foregroundStyle(.secondary)
            }
          }
          AuditFooter(text: brain.error.isEmpty ? brain.status : brain.error)
        } else {
          Text("Choose a memory folder in the main window to get started.").foregroundStyle(.secondary)
        }
        Divider()
        HStack {
          Button("Open EditR", systemImage: "macwindow") { open() }
          Button("Copy Summary for an AI", systemImage: "doc.on.doc") { brain.copyBrief() }
            .help("Copy a short briefing of your memories to paste into any AI chat")
            .disabled(brain.vault == nil)
          Spacer()
          Button {
            NSApp.terminate(nil)
          } label: {
            Image(systemName: "power")
          }.help("Quit EditR")
        }
      }.padding()
    }
    .frame(width: 400).frame(maxHeight: 720)
    .task {
      brain.menuAtlas = true
      await brain.refresh()
    }
    .onDisappear { brain.menuAtlas = false }
    .task(id: query) {
      guard !query.isEmpty else {
        hits = []
        return
      }
      do {
        let x = try await brain.engine.run(
          ["search", "--query", query, "--limit", "5"] + brain.guardArgs,
          as: [EditrEngineClient.Hit].self)
        if !Task.isCancelled { hits = x }
      } catch { brain.error = error.localizedDescription }
    }
  }
  @ViewBuilder private var review: some View {
    VStack(alignment: .leading, spacing: 8) {
      HStack {
        Text("Waiting for your review").editrFont(.subheadline, weight: .bold)
        Spacer()
        Text(brain.mode == "direct" ? "AI changes apply at once" : "AI changes need approval")
          .editrFont(.caption).foregroundStyle(.secondary)
          .help("Change this in Settings › AI Changes")
      }
      if brain.proposals.isEmpty {
        Label("Nothing to review", systemImage: "checkmark.circle").foregroundStyle(.secondary)
      }
      ForEach(brain.proposals.prefix(3)) { p in
        VStack(alignment: .leading, spacing: 4) {
          Text("\(p.source_ai) · \(p.target_path)").editrFont(.caption).foregroundStyle(.secondary)
          Button(p.title ?? p.reason) {
            if expanded == p.id {
              _ = preview.begin(nil)
              expanded = nil
            } else {
              let token = preview.begin(p.id)
              expanded = p.id
              Task {
                do {
                  let d = try await brain.engine.run(
                    ["proposals", "diff", "--id", p.id] + brain.guardArgs, as: Difference.self)
                  preview.finish(
                    token,
                    value: d.hunks.filter { $0.kind != "equal" }.prefix(8)
                      .map { ($0.kind == "insert" ? "+ " : "− ") + $0.text }.joined())
                } catch { if preview.accepts(token) { brain.error = error.localizedDescription } }
              }
            }
          }.buttonStyle(.link).help("Show what this change does")
          if expanded == p.id, let text = preview.result(for: p.id) {
            Text(text).editrMono(.caption)
          }
          HStack {
            Button("Approve", systemImage: "checkmark.circle") { brain.change(["proposals", "approve", "--id", p.id]) }
              .disabled(preview.result(for: p.id) == nil).help("Look at the change first, then approve it")
            Button("Reject", systemImage: "xmark.circle") { brain.change(["proposals", "reject", "--id", p.id]) }
          }
        }
      }
      if brain.proposals.count > 3 {
        Button("See all \(brain.proposals.count) in the Review Queue") {
          open()
          brain.area = .review
        }.buttonStyle(.link)
      }
    }
  }
  func open() {
    NSApp.setActivationPolicy(.regular)
    openWindow(id: "main")
    NSApp.activate(ignoringOtherApps: true)
  }
}

/// A small Atlas for the menu bar panel, in any of its five views.
struct MiniAtlas: View {
  @EnvironmentObject var brain: Brain
  @AppStorage("menuAtlasLayout") private var layout = AtlasLayout.orbit
  @Environment(\.theme) private var theme
  @State private var graph = AtlasGeometry(notes: [], links: [], layout: .orbit)
  @State private var notes: [NoteRow] = []
  @State private var zoom = 1.0
  let open: (String) -> Void
  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      AtlasLayoutPicker(layout: $layout)
      ZStack {
        if brain.notes.isEmpty {
          Text("No memories yet").foregroundStyle(.secondary)
        } else if layout == .list {
          AtlasList(select: open, openSection: { path, _ in open(path) }, compact: true)
        } else if layout == .map {
          MemoryMapView(accent: theme.primary, zoom: $zoom) { path, _ in open(path) }
        } else {
          AtlasPlot(
            notes: notes, graph: graph, folderGuides: false, selection: nil,
            accent: theme.primary, select: { if let p = $0 { open(p) } },
            openSection: { path, _ in open(path) }, zoom: $zoom)
        }
      }
      .frame(height: 280)
      .background(.quaternary.opacity(0.4))
      .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
      Text("Click a memory to open it.").editrFont(.caption).foregroundStyle(.secondary)
    }
    .onAppear(perform: arrange)
    .onChange(of: layout) { arrange() }
    .onChange(of: brain.notes) { arrange() }
    .onChange(of: brain.atlasLinks) { arrange() }
    .onChange(of: brain.atlasSections) { arrange() }
  }
  private func arrange() {
    notes = brain.notes.sorted { $0.path < $1.path }
    graph = AtlasGeometry(notes: notes, links: brain.atlasLinks, layout: layout, sections: brain.atlasSections)
  }
}

/// The status of the WavR room other features use, following the Chat tab's chats.
struct ChatHubStatus: View {
  @ObservedObject var chat: ChatHub
  var body: some View { WavRStatus(room: chat.room).id(ObjectIdentifier(chat.room)) }
}

/// Whether WavR is on air, who is in the room, who is writing or listening, and Stay Tuned.
struct WavRStatus: View {
  @ObservedObject var room: WavRRoom
  var body: some View {
    TimelineView(.periodic(from: .now, by: 2)) { _ in
      if room.onAir {
        HStack(spacing: 6) {
          Image(systemName: "antenna.radiowaves.left.and.right").foregroundStyle(.green)
            .help("The chat is on air")
          ForEach(room.participants.filter { $0.name != WavRRoom.ownerName }) { p in
            // On-device members report writing; a connected AI counts as talking just after it posts.
            let talking =
              room.typing.contains(p.name) || (p.lastPost.map { Date().timeIntervalSince($0) < 15 } ?? false)
            WavRAvatar(name: p.name, onDevice: p.onDevice, size: 20)
              .overlay(alignment: .bottomTrailing) {
                if talking {
                  Image(systemName: "ellipsis.bubble.fill").font(.system(size: 9)).foregroundStyle(.blue)
                } else if p.listening {
                  Circle().fill(.green).frame(width: 7, height: 7)
                }
              }
              .help(talking ? "\(p.name) is talking" : p.listening ? "\(p.name) is listening" : "\(p.name) is in the room")
          }
          if room.stayTuned {
            Image(systemName: "ear").foregroundStyle(.secondary)
              .help("Stay Tuned is on: AIs keep listening for new messages")
          }
        }
      } else {
        Label("Chat off air", systemImage: "antenna.radiowaves.left.and.right.slash")
          .editrFont(.caption).foregroundStyle(.secondary)
          .help("Start a chat from the Chat tab. Chats stay on air while the EditR window is open.")
      }
    }
  }
}

/// What each connected AI may see, and how much detail it is given when it reads a note.
/// AIs appear here after they first connect.
struct AccessLevels: View {
  @EnvironmentObject var brain: Brain
  static let levels = [
    ("normal", "Everyday memories"), ("personal", "Everyday and personal"),
    ("private", "Everything, including private"),
  ]
  static let details = [
    ("brief", "Brief: statements only"), ("standard", "Standard: notes as saved"),
    ("full", "Full: notes and their sources"),
  ]
  var body: some View {
    Section {
      row("New AIs", key: "default", access: brain.config?.default_access, detail: brain.config?.default_detail)
      ForEach(clients, id: \.self) { client in
        row(client, key: client, access: brain.config?.clients?[client], detail: brain.config?.detail?[client])
      }
    } header: {
      Text("Each AI")
    } footer: {
      Text(
        "Can see: mark a memory personal or private by adding the word to its source, as in (chatgpt · personal), or set Sensitivity on a whole note. AIs name themselves, so this keeps well-behaved AIs away from private memories; it does not lock out other apps on your Mac.\n\nDetail: how much an AI is given when it reads a note. Brief uses the fewest tokens; Full adds the passage each memory came from and uses the most. Notes are always saved in full, so nothing is lost whichever you choose."
      )
    }
  }
  private var clients: [String] {
    Set((brain.config?.clients ?? [:]).keys).union((brain.config?.detail ?? [:]).keys).sorted()
  }
  private func row(_ title: String, key: String, access: String?, detail: String?) -> some View {
    VStack(alignment: .leading, spacing: 6) {
      Text(title).editrFont(.body, weight: .medium)
      Picker(
        "Can see",
        selection: Binding(
          get: { access ?? "normal" },
          set: { brain.change(["access", "set", "--client", key, "--level", $0]) { Task { await brain.refresh() } } })
      ) {
        ForEach(Self.levels, id: \.0) { Text($0.1).tag($0.0) }
      }
      Picker(
        "Detail",
        selection: Binding(
          get: { detail ?? "standard" },
          set: { brain.change(["detail", "set", "--client", key, "--level", $0]) { Task { await brain.refresh() } } })
      ) {
        ForEach(Self.details, id: \.0) { Text($0.1).tag($0.0) }
      }
    }.padding(.vertical, 2)
  }
}

/// A small picture of the banner's right end in the chosen stop style.
private struct UsRStopPreview: View {
  let style: UsRStopStyle
  @Environment(\.theme) private var theme
  var body: some View {
    HStack(spacing: 8) {
      Image(systemName: "cursorarrow.rays")
      Text("AI is using this Mac").bold()
      Spacer(minLength: 8)
      if style.showsHint {
        HStack(spacing: 6) {
          UsRStopKeys()
          Text("to stop")
          if style == .clickableHint { Image(systemName: "stop.circle.fill").font(.system(size: 13)) }
        }
        .padding(.horizontal, 8).padding(.vertical, 4)
        .background(theme.barInk.opacity(0.1), in: theme.barButtonShape)
      }
      if style.showsButton {
        UsRStopLabel().scaleEffect(0.85)
      }
    }
    .font(.system(size: 11)).foregroundStyle(theme.barInk)
    .padding(.horizontal, 12).frame(height: 36)
    .liveBar()
    .accessibilityHidden(true)
  }
}

/// The stops on Solo's effort slider: a model and effort for each, lowest first, and the stop new
/// chats start on.
private struct SoloLevelsSection: View {
  @ObservedObject private var levels = ChatLevels.shared
  @ObservedObject private var mixr = Brain.shared.mixr
  @Environment(\.theme) private var theme
  @Environment(\.accessibilityReduceMotion) private var reduced
  /// The stop being dragged, how far the pointer has moved it, and where it would land.
  @State private var dragFrom: Int?
  @State private var dragY: CGFloat = 0
  @State private var dragTo = 0
  private let rowHeight: CGFloat = 44
  var body: some View {
    let full = levels.stops.count >= ChatLevels.maxLevels
    Section {
      // One list drawn here rather than a row each, so a dragged stop follows the pointer and the
      // others slide aside to show where it will land.
      VStack(spacing: 0) {
        ForEach(Array(levels.stops.enumerated()), id: \.offset) { index, stop in
          row(index, stop)
            .frame(height: rowHeight)
            .background {
              if dragFrom == index {
                RoundedRectangle(cornerRadius: theme.controlRadius).fill(theme.surfaceHigh)
                  .overlay(RoundedRectangle(cornerRadius: theme.controlRadius).strokeBorder(theme.hairline, lineWidth: 1))
                  .padding(.horizontal, -6)
              }
            }
            .overlay(alignment: .bottom) {
              if index < levels.stops.count - 1 && dragFrom == nil { Divider() }
            }
            .offset(y: shift(index))
            .zIndex(dragFrom == index ? 1 : 0)
        }
      }
      HStack {
        Button("Add a Stop", systemImage: "plus") {
          update { $0.append($0.last ?? ChatLevels.fallback[0]) }
        }
        .disabled(full)
        // Greyed at the most stops the slider takes, and says why.
        .foregroundStyle(full ? AnyShapeStyle(.tertiary) : AnyShapeStyle(.primary))
        .help(full ? "The slider takes up to \(ChatLevels.maxLevels) stops" : "Add a stop at the top of the slider")
        Spacer()
        if levels.custom {
          Button("Use Defaults") { withAnimation(reduced ? nil : theme.animation) { levels.reset(tools: mixr.tools) } }
        }
      }.buttonStyle(.borderless)
      Picker("New chats start at", selection: Binding(get: { levels.startLevel }, set: { levels.start = $0 })) {
        ForEach(Array(levels.stops.enumerated()), id: \.offset) { index, stop in
          Text("\(ChatLevels.word(for: index, of: levels.stops.count)): \(stop.name)").tag(index)
        }
      }
    } header: {
      Text("Solo's effort slider")
    } footer: {
      Text("Lowest effort first. Moving the slider in a Solo chat hands the conversation to that stop's model, such as Claude Haiku for quick questions and Claude Opus at max effort for hard ones. Up to \(ChatLevels.maxLevels) stops.")
    }
    .task { await mixr.load() }
  }

  /// The models a stop can use: Claude, Codex and Gemini when installed, Apple Intelligence and
  /// LM Studio's models.
  private func modelMenu(_ index: Int, _ stop: MixRMember) -> some View {
    Menu(stop.name) {
      ForEach(mixr.tools, id: \.kind) { tool in
        Menu(tool.kind == .gemini ? "Gemini" : tool.kind == .codex ? "Codex" : "Claude") {
          ModelButtons(kind: tool.kind) { slug in
            let engine: MixRMember.Engine = tool.kind == .claude ? .claude : tool.kind == .codex ? .codex : .gemini
            set(index, MixRMember(engine: engine, model: slug, effort: stop.engine == engine ? stop.effort : ""))
          }
        }
      }
      Button("Apple Intelligence") { set(index, MixRMember(engine: .apple)) }
      if !mixr.lmModels.isEmpty {
        Menu("LM Studio") {
          ForEach(mixr.lmModels, id: \.self) { model in
            Button(model) { set(index, MixRMember(engine: .lmStudio, model: model)) }
          }
        }
      }
    }
    .fixedSize()
    .help("The model that answers at this stop")
  }
  /// One stop: its word, its model, its effort on a slider, and a handle to drag it to another
  /// place. Move Up and Move Down stay in the context menu and VoiceOver's actions.
  private func row(_ index: Int, _ stop: MixRMember) -> some View {
    let count = levels.stops.count
    return HStack(spacing: 10) {
      Image(systemName: "line.3.horizontal").foregroundStyle(dragFrom == index ? .secondary : .tertiary)
        .frame(width: 16, height: rowHeight)
        .contentShape(Rectangle())
        .pointerStyle(dragFrom == index ? .grabActive : .grabIdle)
        .gesture(
          DragGesture(minimumDistance: 1)
            .onChanged { drag in
              if dragFrom == nil {
                dragFrom = index
                dragTo = index
              }
              dragY = drag.translation.height
              let to = min(max(index + Int((dragY / rowHeight).rounded()), 0), count - 1)
              if to != dragTo {
                withAnimation(reduced ? nil : theme.animation) { dragTo = to }
                NSHapticFeedbackManager.defaultPerformer.perform(.alignment, performanceTime: .now)
              }
            }
            .onEnded { _ in
              let (from, to) = (index, dragTo)
              var still = Transaction()
              still.disablesAnimations = true
              withTransaction(still) {
                if from != to { update(animated: false) { stops in stops.insert(stops.remove(at: from), at: to) } }
                dragFrom = nil
                dragY = 0
              }
            }
        )
        .help("Drag to put this stop somewhere else")
        .accessibilityHidden(true)
      Text(ChatLevels.word(for: index, of: count))
        .editrFont(.caption).foregroundStyle(.secondary).frame(width: 36, alignment: .leading)
      modelMenu(index, stop)
        .frame(width: 170, alignment: .leading)
      effortSlider(index, stop)
      Spacer(minLength: 0)
      Button {
        update { $0.remove(at: index) }
      } label: {
        Image(systemName: "minus.circle")
      }
      .buttonStyle(.borderless).disabled(count == 1)
      .help("Remove this stop")
      .accessibilityLabel("Remove \(stop.name)")
    }
    .contentShape(Rectangle())
    .contextMenu {
      Button("Move Up") { move(index, by: -1) }.disabled(index == 0)
      Button("Move Down") { move(index, by: 1) }.disabled(index == count - 1)
    }
    .accessibilityAction(named: "Move up") { if index > 0 { move(index, by: -1) } }
    .accessibilityAction(named: "Move down") { if index < count - 1 { move(index, by: 1) } }
  }

  /// How far a row sits from its place during a drag: the dragged stop follows the pointer, and
  /// the stops it passes move a row the other way.
  private func shift(_ index: Int) -> CGFloat {
    guard let from = dragFrom else { return 0 }
    if index == from { return dragY }
    if from < dragTo, index > from, index <= dragTo { return -rowHeight }
    if from > dragTo, index >= dragTo, index < from { return rowHeight }
    return 0
  }

  /// The stop's effort on a slider of the efforts its model offers. A stop left at the model's
  /// default sits at medium until moved.
  @ViewBuilder private func effortSlider(_ index: Int, _ stop: MixRMember) -> some View {
    let efforts = MixRCatalog.efforts(for: stop)
    if efforts.count > 1 {
      let usual = efforts.firstIndex(of: "medium") ?? efforts.count / 2
      HStack(spacing: 8) {
        StyledSlider(
          value: Binding(
            get: { Double(efforts.firstIndex(of: stop.effort) ?? usual) },
            set: { value in
              let effort = efforts[min(max(Int(value.rounded()), 0), efforts.count - 1)]
              if effort != stop.effort { update(animated: false) { $0[index].effort = effort } }
            }),
          range: 0...Double(efforts.count - 1), step: 1, label: "Effort for \(stop.name)",
          valueLabel: stop.effort.isEmpty ? "Default" : stop.effort
        )
        .frame(width: 130)
        .help("How hard \(stop.name) thinks at this stop")
        Text(stop.effort.isEmpty ? "default" : stop.effort)
          .editrFont(.callout).foregroundStyle(.secondary)
          // Wide enough for "persistent"; larger text shrinks to fit instead of breaking a word.
          .lineLimit(1).minimumScaleFactor(0.7)
          .frame(width: 84, alignment: .leading)
      }
    } else {
      Text("No effort setting").editrFont(.caption).foregroundStyle(.tertiary)
        .frame(width: 222, alignment: .leading)
    }
  }
  private func set(_ index: Int, _ member: MixRMember) { update { $0[index] = member } }
  private func move(_ index: Int, by offset: Int) {
    update { $0.swapAt(index, index + offset) }
  }
  private func update(animated: Bool = true, _ edit: (inout [MixRMember]) -> Void) {
    var stops = levels.stops
    edit(&stops)
    withAnimation(reduced || !animated ? nil : theme.animation) { levels.set(stops) }
  }
}

/// Saved chats and Go Live sessions, each in its own list: open one to carry on, delete one, or
/// clear everything from the past hour, day, week or month, or all time.
private struct HistorySettings: View {
  enum Kind: String, CaseIterable, Identifiable {
    case chats, goLive
    var id: String { rawValue }
    var title: String { self == .chats ? "Chats" : "Go Live" }
  }
  enum Span: String, CaseIterable, Identifiable {
    case hour, day, week, month, all
    var id: String { rawValue }
    var title: String {
      switch self {
      case .hour: "Past hour"
      case .day: "Past 24 hours"
      case .week: "Past 7 days"
      case .month: "Past 4 weeks"
      case .all: "All time"
      }
    }
    /// The oldest change that counts, or nil for all time.
    var since: Date? {
      switch self {
      case .hour: Date.now.addingTimeInterval(-3600)
      case .day: Date.now.addingTimeInterval(-86_400)
      case .week: Date.now.addingTimeInterval(-7 * 86_400)
      case .month: Date.now.addingTimeInterval(-28 * 86_400)
      case .all: nil
      }
    }
  }
  enum Clear: String, CaseIterable, Identifiable {
    case both, chats, goLive
    var id: String { rawValue }
    var title: String {
      switch self {
      case .both: "Chats and Go Live"
      case .chats: "Chats only"
      case .goLive: "Go Live only"
      }
    }
  }
  @ObservedObject private var library = Brain.shared.chats
  @Environment(\.theme) private var theme
  @Environment(\.accessibilityReduceMotion) private var reduced
  @State private var kind = Kind.chats
  @State private var search = ""
  @State private var deleting: SavedChat?
  @State private var span = Span.day
  @State private var clear = Clear.both
  @State private var clearing = false

  var body: some View {
    Form {
      Section {
        Picker("Show", selection: $kind) {
          ForEach(Kind.allCases) { Text($0.title).tag($0) }
        }
        .pickerStyle(.segmented).labelsHidden()
        TextField("Search", text: $search, prompt: Text("Search by title or project"))
        if shown.isEmpty {
          Text(search.isEmpty ? (kind == .chats ? "Saved chats show here." : "Sessions you start with Go Live show here.") : "Nothing matches.")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
        ForEach(shown) { chat in row(chat) }
      } header: {
        Text(kind == .chats ? "Chat history" : "Go Live history")
      } footer: {
        Text(kind == .chats ? "Every saved chat, newest first. The chat list in Chat shows the same chats."
          : "Go Live sessions are saved here instead of in your chat list.")
      }
      Section {
        Picker("Delete from", selection: $span) {
          ForEach(Span.allCases) { Text($0.title).tag($0) }
        }
        Picker("Delete", selection: $clear) {
          ForEach(Clear.allCases) { Text($0.title).tag($0) }
        }
        HStack {
          Text(count == 1 ? "1 saved chat" : "\(count) saved chats").foregroundStyle(.secondary).monospacedDigit()
            .contentTransition(.numericText())
          Spacer()
          Button("Delete History…", role: .destructive) { clearing = true }
            .disabled(count == 0)
        }
      } header: {
        Text("Delete history")
      } footer: {
        Text("Deleted chats go to the Trash, where you can still recover them. Chats you haven't saved yet aren't touched.")
      }
    }
    .formStyle(.grouped)
    .animation(reduced ? nil : theme.animation, value: kind)
    .task { await library.reload() }
    .alert("Delete chat?", isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), presenting: deleting) { chat in
      Button("Cancel", role: .cancel) {}
      Button("Delete", role: .destructive) { Task { await library.delete([chat.id]) } }
    } message: { chat in
      Text("\u{201C}\(chat.title)\u{201D} will be moved to the Trash, where you can still recover it.")
    }
    .alert(count == 1 ? "Delete 1 chat?" : "Delete \(count) chats?", isPresented: $clearing) {
      Button("Cancel", role: .cancel) {}
      Button("Delete", role: .destructive) { Task { await library.delete(toClear.map(\.id)) } }
    } message: {
      Text("\(clear.title), \(span.title.lowercased()), will be moved to the Trash. Open chats among them close.")
    }
  }

  private func row(_ chat: SavedChat) -> some View {
    HStack(spacing: 10) {
      VStack(alignment: .leading, spacing: 1) {
        Text(chat.title).lineLimit(1)
        Text(([ChatDates.when(chat.updated)] + (chat.posts > 0 ? ["\(chat.posts) messages"] : [])
          + (kind == .chats && !chat.project.isEmpty ? [chat.project] : [])).joined(separator: " · "))
          .editrFont(.caption).foregroundStyle(.secondary).lineLimit(1)
      }
      Spacer()
      Button("Open") {
        Task {
          Brain.shared.area = .chat
          await library.open(chat.id, in: Brain.shared.chat)
          NSApp.activate()
        }
      }
      .help("Carry on with this chat in Chat")
      Button {
        deleting = chat
      } label: {
        Image(systemName: "trash")
      }
      .buttonStyle(.borderless)
      .accessibilityLabel("Delete \(chat.title)")
      .help("Delete this chat")
    }
  }

  private var shown: [SavedChat] {
    let list = (kind == .chats ? library.listed : library.goLiveHistory).sorted { $0.updated > $1.updated }
    let q = search.trimmingCharacters(in: .whitespaces)
    guard !q.isEmpty else { return list }
    return list.filter { $0.title.localizedCaseInsensitiveContains(q) || $0.project.localizedCaseInsensitiveContains(q) }
  }
  private var toClear: [SavedChat] {
    let pool: [SavedChat] = switch clear {
    case .both: library.chats
    case .chats: library.listed
    case .goLive: library.goLiveHistory
    }
    guard let since = span.since else { return pool }
    return pool.filter { chat in
      guard let date = try? Date(chat.updated, strategy: .iso8601) else { return false }
      return date >= since
    }
  }
  private var count: Int { toClear.count }
}

/// Screen Recording and Accessibility, the two macOS permissions Computer Use needs, with their
/// state and a way to grant each. macOS sends no notice when they change, so the rows look again
/// every second while Settings shows them.
struct ComputerUsePermissions: View {
  @State private var seesScreen = UsRScreen.canSeeScreen
  @State private var controls = UsRScreen.canControl

  var body: some View {
    row("Screen Recording", "Lets Computer Use see the screen.", granted: seesScreen, pane: "Privacy_ScreenCapture")
    row("Accessibility", "Lets Computer Use click, type and read the names of buttons.", granted: controls, pane: "Privacy_Accessibility")
    .task {
      while !Task.isCancelled {
        seesScreen = UsRScreen.canSeeScreen
        controls = UsRScreen.canControl
        try? await Task.sleep(for: .seconds(1))
      }
    }
  }

  private func row(_ title: String, _ detail: String, granted: Bool, pane: String) -> some View {
    LabeledContent {
      if granted {
        Label("On", systemImage: "checkmark.circle.fill").foregroundStyle(.green)
      } else {
        Button("Grant…") {
          UsRScreen.requestPermissions()
          // macOS asks only once; after that, the switch is in System Settings.
          UsRScreen.openPrivacySettings(pane)
        }
      }
    } label: {
      VStack(alignment: .leading, spacing: 2) {
        Text(title)
        Text(detail).editrFont(.caption).foregroundStyle(.secondary)
      }
    }
  }
}
