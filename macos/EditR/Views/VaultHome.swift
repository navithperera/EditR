import SwiftUI

struct VaultHome: View {
  @EnvironmentObject var brain: Brain
  @State private var sidebar: Area? = .overview
  @State private var selected: String?
  @AppStorage("appearance") private var appearance = "System"
  @State private var filter = ""
  @State private var inspector = true
  @State private var confirmApproveAll = false
  @AppStorage("settingsPane") private var settingsPane = SettingsPane.general.rawValue
  @Environment(\.openSettings) private var openSettings
  /// True when the detail pane shows a note, which is the only place the details panel exists.
  private var editingNote: Bool {
    ![.wavr, .mixr, .atlas, .review, .conflicts, .timeline].contains(brain.area)
      && brain.notes.contains { $0.path == brain.selection }
  }
  @State private var approvedSummary: String?
  @Environment(\.colorScheme) private var scheme
  @Environment(\.theme) private var theme
  /// Dusk's dark sidebar belongs to the Native style.
  private var dusk: Bool { appearance == "Dusk" && theme.isNative }
  var body: some View {
    Group {
      if let vault = brain.vault {
        NavigationSplitView {
          List(selection: $sidebar) {
            Menu {
              ForEach(brain.config?.vaults ?? []) { v in
                Button(v.name) { brain.change(["vault", "switch", "--id", v.id]) }
              }
              Divider()
              Button("Show Vault in Finder", systemImage: "folder") {
                NSWorkspace.shared.open(URL(fileURLWithPath: vault.path))
              }
              Button("Choose Folder…", systemImage: "folder.badge.plus") { brain.choose("open") }
            } label: {
              Label(vault.name, systemImage: "externaldrive")
            }
            Text(vault.is_cloud_synced ? "Cloud folder" : "Local folder").editrFont(.caption)
              .foregroundStyle(.secondary)
            ForEach(Area.allCases) { area in
              Label(area.rawValue, systemImage: area.symbol).badge(
                area == .review
                  ? brain.proposals.count : area == .conflicts ? brain.conflicts.count : 0
              ).tag(area)
            }
          }.scrollContentBackground(dusk || !theme.isNative ? .hidden : .automatic)
            .background(dusk ? Color(red: 0.12, green: 0.15, blue: 0.17) : theme.isNative ? .clear : theme.surface)
            .environment(\.colorScheme, dusk ? .dark : scheme)
            .navigationSplitViewColumnWidth(min: 170, ideal: 190)
            .safeAreaInset(edge: .bottom) {
              VStack(alignment: .leading, spacing: 6) {
                // How AI changes are applied, in words; the setting itself lives in Settings.
                Button {
                  settingsPane = SettingsPane.changes.rawValue
                  openSettings()
                } label: {
                  Label(
                    brain.mode == "direct" ? "AI changes apply at once" : "AI changes need your approval",
                    systemImage: brain.mode == "direct" ? "bolt" : "checkmark.shield"
                  ).editrFont(.caption)
                }.buttonStyle(.plain).foregroundStyle(.secondary)
                  .help("Choose how AI changes reach your memories")
                HStack {
                  if let synced = brain.synced {
                    Text("Up to date as of \(synced, style: .time)").editrFont(.caption2).foregroundStyle(.secondary)
                  }
                  Spacer()
                  Button {
                    settingsPane = SettingsPane.general.rawValue
                    openSettings()
                  } label: {
                    Image(systemName: "gearshape")
                  }.buttonStyle(.plain).help("Settings").accessibilityLabel("Settings")
                }
              }.padding(10)
            }
        } content: {
          Group {
          if brain.area == .atlas {
            VStack(alignment: .leading, spacing: 8) {
              TextField("Find a memory", text: $filter).textFieldStyle(.roundedBorder).padding(
                [.horizontal, .top], 10)
              .accessibilityLabel("Filter memories")
              List(selection: $selected) {
                ForEach(
                  brain.notes.filter {
                    filter.isEmpty || $0.title.localizedCaseInsensitiveContains(filter)
                      || $0.path.localizedCaseInsensitiveContains(filter)
                  }
                ) { note in
                  HStack(spacing: 8) {
                    Circle().fill(MemoryKind.color(note.type)).frame(width: 8, height: 8)
                    item(note.title, note.path, note.path)
                  }.tag(note.path)
                }
              }
            }.navigationTitle("Memories").navigationSplitViewColumnWidth(
              min: 140, ideal: 190, max: 260)
          } else if brain.area == .wavr {
            WavRParticipants(room: brain.wavr).navigationTitle("WavR")
              .navigationSplitViewColumnWidth(min: 200, ideal: 240, max: 320)
          } else if brain.area == .mixr {
            MixRMembers(session: brain.mixr)
              .navigationSplitViewColumnWidth(min: 230, ideal: 280, max: 360)
          } else if brain.area == .overview {
            // Quick access to recent memories; the dashboard itself uses the wide pane.
            List(selection: $selected) {
              Section("Recently updated") {
                ForEach(brain.notes.prefix(30)) { n in
                  HStack(spacing: 8) {
                    Circle().fill(MemoryKind.color(n.type)).frame(width: 8, height: 8)
                    item(n.title, n.path, n.path)
                  }.tag(n.path)
                }
              }
            }.navigationTitle("Overview")
              .navigationSplitViewColumnWidth(min: 180, ideal: 220, max: 300)
          } else if brain.area == .review && brain.proposals.isEmpty {
            ContentUnavailableView(
              "All caught up", systemImage: "checkmark.circle",
              description: Text("Changes that AIs propose appear here for your approval.")
            ).navigationTitle("Review Queue")
          } else if brain.area == .conflicts && brain.conflicts.isEmpty {
            ContentUnavailableView(
              "No conflicts", systemImage: "checkmark.circle",
              description: Text("Contradictions EditR cannot settle on its own appear here.")
            ).navigationTitle("Conflicts")
          } else {
            List(selection: $selected) {
              switch brain.area {
              case .review:
                ForEach(brain.proposals) { p in
                  item(p.title ?? p.target_path, p.title == nil ? p.reason : p.target_path, p.id)
                }
              case .conflicts:
                ForEach(brain.conflicts) { c in item(c.target_path, c.incoming, c.id) }
              case .timeline:
                ForEach(brain.revisions) { r in
                  item(r.title ?? r.message, Self.when(r.timestamp), r.id)
                }
              default:
                ForEach(brain.notes.filter { $0.type == brain.area.kind }) { n in
                  item(n.title, n.summary, n.id)
                }
              }
            }.navigationTitle(brain.area.rawValue)
              .toolbar {
                if brain.area == .review && brain.proposals.count > 1 {
                  Button("Approve All", systemImage: "checkmark.circle") { confirmApproveAll = true }
                    .help("Approve every change in the Review Queue")
                }
              }
              .confirmationDialog(
                "Approve all \(brain.proposals.count) changes?", isPresented: $confirmApproveAll
              ) {
                Button("Approve All") { brain.approveAll { approvedSummary = $0 } }
              } message: {
                Text(
                  "Each change is applied to its note, oldest first. A change whose note was edited after it was proposed stays in the queue. You can restore earlier versions from History."
                )
              }
              .alert(
                approvedSummary ?? "",
                isPresented: Binding(get: { approvedSummary != nil }, set: { if !$0 { approvedSummary = nil } })
              ) {
                Button("OK") { approvedSummary = nil }
              }
              // History and review entries are sentences; give them room to read on one line.
              .navigationSplitViewColumnWidth(
                min: 220, ideal: [.timeline, .review, .conflicts].contains(brain.area) ? 340 : 240,
                max: 460)
          }
          }.editrCanvas()
        } detail: {
          Group {
          if brain.area == .wavr { WavRView(room: brain.wavr) } else if brain.area == .mixr {
            MixRView(session: brain.mixr, room: brain.wavr)
          } else if brain.area == .atlas {
            MemoryAtlas().id(vault.id)
          } else if brain.area == .review,
            let p = brain.proposals.first(where: { $0.id == selected })
          {
            ReviewDetail(proposal: p).id(p.id)
          } else if brain.area == .conflicts,
            let c = brain.conflicts.first(where: { $0.id == selected })
          {
            ConflictDetail(conflict: c).id(c.id)
          } else if brain.area == .timeline,
            let r = brain.revisions.first(where: { $0.id == selected })
          {
            TimelineDetail(revision: r).id(r.id)
          } else if let n = brain.notes.first(where: { $0.path == brain.selection }) {
            NoteEditor(note: n, inspector: $inspector, doc: brain.drafts.values.first {
              $0.path == n.path && $0.scope == brain.guardArgs
            } ?? NoteDocument()).id(vault.id + n.path)
          } else if brain.area == .overview {
            Overview()
          } else {
            placeholder
          }
          }.editrCanvas()
        }
        // AI apps' permission requests, on every screen.
        .safeAreaInset(edge: .top, spacing: 0) {
          PermissionCards(center: brain.permissions).padding(.horizontal, 16).padding(.vertical, 10)
            .frame(maxWidth: 820)
        }
        .toolbar {
          Button {
            brain.sheet = .newNote
          } label: {
            Label("New Note", systemImage: "square.and.pencil")
          }.help("New note (⌘N)")
          Button {
            brain.sheet = .search
          } label: {
            Label("Search", systemImage: "magnifyingglass")
          }.help("Search your memories (⌘K)")
          Button {
            brain.sheet = .bridge
          } label: {
            Label("Share with Other AIs", systemImage: "arrow.left.arrow.right")
          }.help("Share with other AIs: copy a summary of your memories, or bring in what another AI knows about you (⇧⌘B)")
          // The details panel belongs to an open note; elsewhere the button would do nothing.
          if editingNote {
            Button {
              inspector.toggle()
            } label: {
              Label("Note Details", systemImage: "sidebar.right")
            }.help(inspector ? "Hide this note's details" : "Show this note's details: tags, links and earlier versions")
          }
        }
      } else if !brain.loaded {
        ProgressView().controlSize(.small).frame(maxWidth: .infinity, maxHeight: .infinity)
          .accessibilityLabel("Loading your memories")
      } else {
        VStack(alignment: .leading, spacing: 18) {
          Image(systemName: "books.vertical").editrFont(.largeTitle)
          Text("Your second brain").editrFont(.largeTitle)
          Text("Choose a folder for your Markdown notes.")
          Button("Create New Second Brain", systemImage: "brain") { brain.choose("init") }.editrButton(.primary)
          Button("Open Existing Folder / Obsidian Vault", systemImage: "folder") { brain.choose("open") }
          Button("Open Folder in Google Drive", systemImage: "externaldrive.badge.icloud") { brain.choose("open", cloud: true) }
        }.padding(40)
      }
    }
    .onChange(of: sidebar) { _, value in
      if let value, brain.area != value {
        brain.area = value
        selected = nil
        brain.selection = nil
      }
    }
    .onChange(of: brain.area) { _, value in sidebar = value }
    .onChange(of: brain.selection) { _, value in selected = value }
    .onChange(of: selected) { _, value in
      if let value, brain.notes.contains(where: { $0.path == value }) { brain.selection = value }
    }
    .onAppear {
      if NSApp.activationPolicy() != .regular { NSApp.setActivationPolicy(.regular) }
      brain.visible(true)
      Task { await brain.refresh() }
    }
    .toolbarBackgroundVisibility(theme.isNative ? .automatic : .hidden, for: .windowToolbar)
    .background(theme.isNative ? Color.clear : theme.canvas)
    .disabled(brain.changingVault)
    .onDisappear { brain.visible(false) }
    .sheet(item: $brain.sheet) { sheet in
      Group {
      switch sheet {
      case .bridge: BridgeView()
      case .search: SearchPalette()
      case .newNote, .rename: NameSheet(rename: sheet == .rename)
      case .audit: AuditView()
      case .reorganize: ReorganizeSheet(session: brain.reorganize)
      case .dream: DreamReviewSheet(dreamr: brain.dreamr)
      }
      }.editrCanvas()
    }
    .alert(
      "EditR",
      isPresented: Binding(get: { !brain.error.isEmpty }, set: { if !$0 { brain.error = "" } })
    ) {
      Button("OK") { brain.error = "" }
    } message: {
      Text(brain.error)
    }
  }
  /// "Today 14:05" style dates for history entries.
  static func when(_ iso: String) -> String {
    guard let date = try? Date(iso, strategy: .iso8601) else { return iso }
    return date.formatted(.relative(presentation: .named)) + " · "
      + date.formatted(date: .omitted, time: .shortened)
  }
  /// What the wide pane says when nothing is selected, specific to each area.
  @ViewBuilder private var placeholder: some View {
    switch brain.area {
    case .review:
      ContentUnavailableView(
        brain.proposals.isEmpty ? "Nothing to review" : "Select a change to review",
        systemImage: "tray",
        description: Text("See exactly what an AI wants to change before you approve it."))
    case .conflicts:
      ContentUnavailableView(
        "Select a conflict", systemImage: "arrow.triangle.branch",
        description: Text("Keep the existing memory, use the new one, or write your own."))
    case .timeline:
      ContentUnavailableView(
        "Select a change", systemImage: "clock.arrow.circlepath",
        description: Text("See what changed and restore an earlier version."))
    default:
      ContentUnavailableView(
        "Select a memory", systemImage: brain.area.symbol,
        description: Text("Choose a memory in the list to read and edit it."))
    }
  }
  func item(_ title: String, _ subtitle: String, _ id: String) -> some View {
    VStack(alignment: .leading) {
      Text(title)
      Text(subtitle).editrFont(.caption).foregroundStyle(.secondary).lineLimit(2)
    }.tag(id)
  }
}
struct Overview: View {
  @EnvironmentObject var brain: Brain
  private func stat(_ value: Int, _ label: String, _ symbol: String, _ area: Area?) -> some View {
    Button {
      if let area { brain.area = area }
    } label: {
      VStack(alignment: .leading, spacing: 6) {
        Image(systemName: symbol).editrFont(.title3).foregroundStyle(.tint)
        Text("\(value)").editrFont(.largeTitle, weight: .semibold).monospacedDigit()
        Text(label).editrFont(.callout).foregroundStyle(.secondary)
      }.frame(maxWidth: .infinity, alignment: .leading).editrCard(padding: 16)
    }.buttonStyle(.plain).disabled(area == nil)
  }
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 22) {
        VStack(alignment: .leading, spacing: 4) {
          Text(brain.vault?.name ?? "Overview").editrFont(.largeTitle, weight: .bold)
          if let vault = brain.vault {
            Button {
              NSWorkspace.shared.open(URL(fileURLWithPath: vault.path))
            } label: {
              Label(vault.path, systemImage: "folder")
            }.buttonStyle(.link).editrFont(.callout).help("Open your memory folder in Finder")
          }
        }
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 12)], spacing: 12) {
          stat(brain.notes.count, "Memories", "brain.head.profile", .atlas)
          stat(brain.proposals.count, "Waiting for review", "tray.full", .review)
          stat(brain.conflicts.count, "Conflicts", "arrow.triangle.branch", .conflicts)
          stat(brain.dumps.count, "Exports in the Inbox", "tray.and.arrow.down", nil)
        }
        if !brain.dumps.isEmpty {
          HStack(spacing: 12) {
            Label(
              "\(brain.dumps.count) memory \(brain.dumps.count == 1 ? "export is" : "exports are") waiting to be organized",
              systemImage: "tray.and.arrow.down.fill")
            Spacer()
            if brain.importing { ProgressView().controlSize(.small) }
            Button("Organize Inbox", systemImage: "apple.intelligence") { brain.organizeInbox() }
              .editrButton(.primary).disabled(brain.importing)
          }.editrCard(padding: 14, accented: true)
        }
        DreamReady(dreamr: brain.dreamr)
        VStack(alignment: .leading, spacing: 10) {
          Text("Do more").editrFont(.headline)
          LazyVGrid(columns: [GridItem(.adaptive(minimum: 210), spacing: 10)], alignment: .leading, spacing: 10) {
            Button("Explore Memory Atlas", systemImage: "globe.americas") { brain.area = .atlas }
            Button("Add Memories from an AI", systemImage: "square.and.arrow.down") {
              brain.bridgeImport = true
              brain.sheet = .bridge
            }
            Button("Copy AI Briefing", systemImage: "doc.on.doc") { brain.copyBrief() }
            Button("New Note", systemImage: "square.and.pencil") { brain.sheet = .newNote }
            Button("Start a WavR Room", systemImage: "antenna.radiowaves.left.and.right") {
              brain.area = .wavr
            }
            Button("Check Memories", systemImage: "checklist") { brain.audit() }
            Button("Reorganize with AI", systemImage: "wand.and.sparkles") { brain.reorganize([]) }
          }.editrButton().labelStyle(.titleAndIcon)
        }
        if !brain.status.isEmpty {
          Label(brain.status, systemImage: "info.circle").editrFont(.callout).foregroundStyle(.secondary)
            .textSelection(.enabled)
        }
      }.padding(28).frame(maxWidth: 900, alignment: .leading).frame(maxWidth: .infinity, alignment: .leading)
    }
  }
}
struct AuditView: View {
  @EnvironmentObject var brain: Brain
  var body: some View {
    VStack(alignment: .leading) {
      Text("Memory check").editrFont(.title)
      if brain.findings.isEmpty { Text("No problems found.") }
      ScrollView {
        VStack(alignment: .leading, spacing: 6) {
          ForEach(brain.findings) { f in
            Button {
              brain.openNote(f.path)
              brain.sheet = nil
            } label: {
              HStack(alignment: .firstTextBaseline) {
                Text(f.label).editrFont(.caption).editrChip()
                VStack(alignment: .leading) {
                  Text(f.path + (f.line.map { ":\($0)" } ?? "")).editrMono(.caption)
                  Text(f.message)
                }
                if f.fixable { Spacer(); Image(systemName: "wand.and.stars").help("Can be fixed automatically") }
              }
            }.buttonStyle(.plain)
          }
        }
      }.frame(maxHeight: 320)
      Text("Projects not updated in a month").editrFont(.headline)
      if brain.stale.isEmpty { Text("Every active project was updated recently.") }
      ForEach(brain.stale) { n in Button("\(n.title) · \(n.updated)") { brain.openNote(n.path) } }
      HStack {
        Button("Suggest Fixes", systemImage: "wand.and.stars") { brain.audit(stageFixes: true) }
          .disabled(!brain.findings.contains { $0.fixable })
        Spacer()
        Button("Done") { brain.sheet = nil }
      }
    }.padding(24).frame(width: 560)
  }
}

/// On Overview: a dream waiting for review, or one in progress.
private struct DreamReady: View {
  @EnvironmentObject var brain: Brain
  @ObservedObject var dreamr: DreamR
  var body: some View {
    if let dream = dreamr.dream {
      HStack(spacing: 12) {
        DreamMoon(active: false).frame(width: 30, height: 30)
        VStack(alignment: .leading, spacing: 2) {
          Text("A dream is ready to review").editrFont(.headline)
          Text("\(dream.ai) suggests \(dream.plan.changes.count) changes. Nothing changes until you apply them.")
            .editrFont(.callout).foregroundStyle(.secondary)
        }
        Spacer()
        Button("Review…") { brain.sheet = .dream }.editrButton(.primary)
      }.editrCard(padding: 14, accented: true)
    } else if dreamr.running {
      HStack(spacing: 12) {
        DreamMoon(active: true).frame(width: 30, height: 30)
        Text("DreamR is reorganizing your memories…").editrFont(.callout)
        Spacer()
        ProgressView().controlSize(.small)
      }.editrCard(padding: 14)
    }
  }
}
