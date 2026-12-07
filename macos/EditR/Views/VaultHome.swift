import SwiftUI

struct VaultHome: View {
  @EnvironmentObject var brain: Brain
  @State private var selected: String?
  @AppStorage("appearance") private var appearance = "System"
  @State private var filter = ""
  @State private var inspector = true
  @State private var confirmApproveAll = false
  @AppStorage("settingsPane") private var settingsPane = SettingsPane.general.rawValue
  /// Whether a chat shows its AIs beside it; shared with ChatDetail.
  @AppStorage("chatShowsAIs") private var chatShowsAIs = true
  @Environment(\.openSettings) private var openSettings
  /// True when the detail pane shows a note, which is the only place the details panel exists.
  private var editingNote: Bool {
    ![.chat, .atlas, .review, .conflicts, .timeline].contains(brain.area)
      && brain.notes.contains { $0.path == brain.selection }
  }
  @State private var approvedSummary: String?
  @Environment(\.colorScheme) private var scheme
  @Environment(\.theme) private var theme
  /// Go to an area, clearing what was selected in the last one.
  private func go(_ area: Area) {
    guard brain.area != area else { return }
    brain.area = area
    selected = nil
    brain.selection = nil
  }
  /// Home, Atlas and Chat, at the top centre of the window.
  private var placeSwitch: some View {
    PlaceSwitch(selection: brain.area.place, choose: go)
  }
  var body: some View {
    Group {
      if let vault = brain.vault {
        NavigationSplitView {
          // One sidebar: the folder at the top, the list for where you are, and the status and
          // Settings at the bottom. Home, Atlas and Chat are switched in the toolbar.
          VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 2) {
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
              .menuStyle(.borderlessButton).fixedSize()
              Text(vault.is_cloud_synced ? "Cloud folder" : "Local folder").editrFont(.caption)
                .foregroundStyle(.secondary)
            }.padding(.horizontal, 12).padding(.vertical, 8)
            if brain.area.place == .home && brain.area != .home {
              Button {
                go(.home)
              } label: {
                Label("Home", systemImage: "chevron.backward")
              }
              .buttonStyle(.borderless).padding(.horizontal, 12).padding(.bottom, 4)
              .help("Back to Home")
            }
            // Here rather than in the toolbar, so the toolbar stays the same in every place.
            if brain.area == .review && brain.proposals.count > 1 {
              Button("Approve All", systemImage: "checkmark.circle") { confirmApproveAll = true }
                .buttonStyle(.borderless).padding(.horizontal, 12).padding(.bottom, 4)
                .help("Approve every change in the Review Queue")
            }
            areaList.frame(maxHeight: .infinity)
          }
          .scrollContentBackground(theme.isNative ? .automatic : .hidden)
          .background(theme.isNative ? .clear : theme.surface)
          .navigationSplitViewColumnWidth(
            min: 210, ideal: [.timeline, .review, .conflicts].contains(brain.area) ? 320 : 250, max: 420)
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
        } detail: {
          Group {
          if brain.area == .chat {
            ChatDetail(chat: brain.chat)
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
          } else if brain.area == .home {
            Overview()
          } else {
            placeholder
          }
          }.editrCanvas()
        }
        .navigationTitle(brain.area == .home ? vault.name : brain.area.rawValue)
        // The title still names the window (Window menu, Mission Control) but stays out of the
        // toolbar: its changing length pushed the Home, Atlas and Chat switch around.
        .toolbar(removing: .title)
        // AI apps' permission requests, on every screen.
        .safeAreaInset(edge: .top, spacing: 0) {
          PermissionCards(center: brain.permissions).padding(.horizontal, 16).padding(.vertical, 10)
            .frame(maxWidth: 820)
        }
        // The toolbar holds the same items in every place. Anything that belongs to one place goes
        // in the sidebar or shares the panel button. The place switch sits in the title bar instead.
        .toolbar {
          // An empty centre keeps the buttons at the trailing edge now the switch isn't in the
          // toolbar; the switch itself is drawn over this spot by TitlebarCentre.
          ToolbarItem(placement: .principal) { Color.clear.frame(width: 1, height: 1).accessibilityHidden(true) }
            .sharedBackgroundVisibility(.hidden)
          ToolbarItemGroup {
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
            // One panel button in every place: a chat's AIs in Chat, an open note's details
            // elsewhere, and disabled where there is no panel.
            if brain.area == .chat {
              Button {
                withAnimation { chatShowsAIs.toggle() }
              } label: {
                Label(chatShowsAIs ? "Hide AIs" : "Show AIs", systemImage: "sidebar.right")
              }.help(chatShowsAIs ? "Hide the chat's AIs" : "Show the chat's AIs: who's here, models, effort and the invite")
            } else {
              Button {
                inspector.toggle()
              } label: {
                Label("Note Details", systemImage: "sidebar.right")
              }.disabled(!editingNote)
                .help(!editingNote ? "Open a note to see its details" : inspector ? "Hide this note's details" : "Show this note's details: tags, links and earlier versions")
            }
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
    // In the title bar rather than the toolbar: a toolbar centres it within the main pane, so it
    // moved with the sidebar and the inspector. This keeps it on the window's centre.
    .background(TitlebarCentre(content: placeSwitch, key: brain.area.place, shown: brain.vault != nil))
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
      case .modelSetup: ModelSetup()
      }
      }.editrCanvas()
    }
    // Once: offer to set up Holo Fast and Mage Medium, unless they already have models.
    .task {
      guard !UserDefaults.standard.bool(forKey: ModelSetup.seenKey) else { return }
      let models = LocalModels.shared
      await models.refresh()
      let keys = models.models.map(\.key)
      if UsRDriver.Local.allCases.allSatisfy({ $0.pick(from: keys) != nil }) {
        UserDefaults.standard.set(true, forKey: ModelSetup.seenKey)
      } else if brain.sheet == nil {
        brain.sheet = .modelSetup
      }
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
  /// The sidebar's list for where you are: recent memories on Home, every memory in Atlas, the
  /// chats in Chat, and each area's own list when it is opened from Home.
  @ViewBuilder private var areaList: some View {
    switch brain.area {
    case .atlas:
      VStack(alignment: .leading, spacing: 8) {
        TextField("Find a memory", text: $filter).textFieldStyle(.roundedBorder).padding(.horizontal, 10)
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
      }
    case .chat:
      ChatList(chat: brain.chat)
    case .home:
      // Quick access to recent memories; Home itself uses the wide pane.
      List(selection: $selected) {
        Section("Recently updated") {
          ForEach(brain.notes.prefix(30)) { n in
            HStack(spacing: 8) {
              Circle().fill(MemoryKind.color(n.type)).frame(width: 8, height: 8)
              item(n.title, n.path, n.path)
            }.tag(n.path)
          }
        }
      }
    case .review where brain.proposals.isEmpty:
      ContentUnavailableView(
        "All caught up", systemImage: "checkmark.circle",
        description: Text("Changes that AIs propose appear here for your approval."))
    case .conflicts where brain.conflicts.isEmpty:
      ContentUnavailableView(
        "No conflicts", systemImage: "checkmark.circle",
        description: Text("Contradictions EditR cannot settle on its own appear here."))
    default:
      List(selection: $selected) {
        Section(brain.area.rawValue) {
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
        }
      }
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
/// Home: your memories at a glance, and the door to every other screen. Each card opens its
/// screen; the sidebar and toolbar bring you back.
struct Overview: View {
  @EnvironmentObject var brain: Brain
  private func stat(_ value: Int, _ label: String, _ symbol: String, _ area: Area?) -> some View {
    Button {
      if let area {
        brain.selection = nil
        brain.area = area
      }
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
          Text(brain.vault?.name ?? "Home").editrFont(.largeTitle, weight: .bold)
          if let vault = brain.vault {
            Button {
              NSWorkspace.shared.open(URL(fileURLWithPath: vault.path))
            } label: {
              Label(vault.path, systemImage: "folder")
            }.buttonStyle(.link).editrFont(.callout).help("Open your memory folder in Finder")
          }
        }
        GoLiveCard()
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 12)], spacing: 12) {
          stat(brain.proposals.count, "Review Queue", Area.review.symbol, .review)
          stat(brain.conflicts.count, "Conflicts", Area.conflicts.symbol, .conflicts)
          ForEach([Area.profile, .projects, .knowledge, .journal], id: \.self) { area in
            stat(brain.notes.filter { $0.type == area.kind }.count, area.rawValue, area.symbol, area)
          }
          stat(brain.revisions.count, "Timeline", Area.timeline.symbol, .timeline)
          stat(brain.notes.count, "All memories", "brain.head.profile", .atlas)
          if !brain.dumps.isEmpty {
            stat(brain.dumps.count, "Exports in the Inbox", "tray.and.arrow.down", nil)
          }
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
            Button("Start a Chat", systemImage: "bubble.left.and.bubble.right") { brain.area = .chat }
            Button("Check Memories", systemImage: "checklist") { brain.audit() }
            Button("Reorganize with AI", systemImage: "wand.and.sparkles") { brain.reorganize([]) }
            Button("Tidy Up Notes", systemImage: "sparkles.rectangle.stack") { Task { await brain.tidyUp() } }
              .help("File loose facts under categories and re-file anything filed under a date. You review every change.")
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

/// On Home: a dream waiting for review, or one in progress.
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

/// A hosting view in the title bar that keeps presses and drags for itself: by default a drag on
/// the title bar moves the window, which would stop the place switch from sliding.
private final class TitlebarHost: NSHostingView<AnyView> {
  override var mouseDownCanMoveWindow: Bool { false }
}

/// Shows a view at the centre of the window's title bar, which spans the toolbar. Toolbar items
/// are centred within their section of the toolbar, not on the window, so the place switch lives
/// here. The content is hosted in AppKit, so it carries its own theme.
private struct TitlebarCentre<Content: View, Key: Equatable>: NSViewRepresentable {
  let content: Content
  /// The content is handed over again only when this changes. The window updates often, and
  /// re-hosting the switch each time cost frames while it animated.
  let key: Key
  let shown: Bool
  func makeCoordinator() -> Coordinator { Coordinator() }
  func makeNSView(context: Context) -> NSView { NSView() }
  func updateNSView(_ view: NSView, context: Context) {
    let coordinator = context.coordinator
    if coordinator.key != key || coordinator.host.superview == nil {
      coordinator.key = key
      coordinator.host.rootView = AnyView(content)
    }
    coordinator.host.isHidden = !shown
    // The view joins its window after this update.
    Task { @MainActor in coordinator.install(in: view.window) }
  }
  static func dismantleNSView(_ view: NSView, coordinator: Coordinator) { coordinator.host.removeFromSuperview() }

  @MainActor final class Coordinator {
    var key: Key?
    let host = TitlebarHost(rootView: AnyView(EmptyView()))
    func install(in window: NSWindow?) {
      // The traffic lights sit in the title bar view; AppKit adds the toolbar to that view later,
      // on top of anything there. The switch goes in the container above it so it gets clicks,
      // and is put back on top if AppKit ever adds something after it.
      guard let container = window?.standardWindowButton(.closeButton)?.superview?.superview,
        container.subviews.last !== host
      else { return }
      host.removeFromSuperview()
      host.translatesAutoresizingMaskIntoConstraints = false
      container.addSubview(host)
      NSLayoutConstraint.activate([
        host.centerXAnchor.constraint(equalTo: container.centerXAnchor),
        host.centerYAnchor.constraint(equalTo: container.centerYAnchor),
      ])
    }
  }
}

/// The Home, Atlas and Chat switch, drawn to match a segmented control in the toolbar: plain
/// titles, a light pill behind the chosen place and a glass capsule around them. Outside a
/// toolbar a segmented picker takes the accent colour and a track, so it is drawn here instead.
/// Click a place, or press and slide across: the pill follows the pointer and the place under it
/// opens on release.
private struct PlaceSwitch: View {
  let selection: Area
  let choose: (Area) -> Void
  /// The place under the pointer while it is pressed on the switch.
  @State private var pressed: Area?
  /// When the pill last started moving, so a place opens only once it has arrived.
  @State private var movedAt = Date.distantPast
  /// A quick, settled slide, like the system's segmented controls.
  private static let slide = Animation.snappy(duration: 0.2)
  private static let segment: CGFloat = 57
  private static let inset: CGFloat = 2
  var body: some View {
    let shown = pressed ?? selection
    let index = CGFloat(Area.places.firstIndex(of: shown) ?? 0)
    ZStack(alignment: .leading) {
      Capsule().fill(Color.primary.opacity(0.1)).frame(width: 52, height: 25)
        .offset(x: index * Self.segment + (Self.segment - 52) / 2)
      HStack(spacing: 0) {
        ForEach(Area.places) { place in
          Text(place.placeName).font(.system(size: 13)).foregroundStyle(.primary)
            .frame(width: Self.segment, height: 35)
            .accessibilityElement().accessibilityLabel(place.placeName)
            .accessibilityAddTraits(place == selection ? [.isButton, .isSelected] : .isButton)
            .accessibilityAction { choose(place) }
        }
      }
    }
    .padding(.horizontal, Self.inset).frame(height: 35)
    .contentShape(Capsule())
    // A place chosen elsewhere, such as from Home's cards, slides the pill too.
    .animation(Self.slide, value: selection)
    .gesture(
      DragGesture(minimumDistance: 0)
        .onChanged {
          let place = place(at: $0.location.x)
          guard place != shown else { return }
          withAnimation(Self.slide) { pressed = place }
          movedAt = .now
        }
        .onEnded {
          let place = place(at: $0.location.x)
          // Opening a place rebuilds the window on the main thread, which would stall the
          // pill mid-slide, so the place opens just after the pill arrives.
          let wait = max(0, 0.2 - Date.now.timeIntervalSince(movedAt))
          Task { @MainActor in
            if wait > 0 { try? await Task.sleep(for: .seconds(wait)) }
            if place != selection { choose(place) }
            pressed = nil
          }
        })
    .glassEffect(.regular, in: .capsule)
    .accessibilityElement(children: .contain).accessibilityLabel("Place")
    .help("Home: your memories and everything you can do with them. Atlas: the map of your memories. Chat: work with your AIs. Click one, or press and slide across.")
  }
  /// The place under a point across the switch, holding at the ends when the pointer slides past.
  private func place(at x: CGFloat) -> Area {
    let index = Int(((x - Self.inset) / Self.segment).rounded(.down))
    return Area.places[min(max(index, 0), Area.places.count - 1)]
  }
}

/// On Home: hands-free Computer Use in one press. An AI uses the Mac while the owner talks, and the
/// bubble at the top of the screen shows what it does and asks.
private struct GoLiveCard: View {
  @ObservedObject private var handsFree = HandsFree.shared
  @ObservedObject private var voice = LiveVoice.shared
  @AppStorage(HandsFree.modeKey) private var modeName = UsRMode.direct.rawValue
  @AppStorage(HandsFree.backgroundKey) private var background = false
  var body: some View {
    HStack(alignment: .center, spacing: 14) {
      Image(systemName: handsFree.on ? "waveform.circle.fill" : "waveform.circle")
        .font(.system(size: 34)).foregroundStyle(.orange)
        .symbolEffect(.variableColor.iterative, isActive: handsFree.on)
      VStack(alignment: .leading, spacing: 3) {
        Text(handsFree.on ? "Live with Computer Use" : "Go Live, hands-free").editrFont(.headline)
        Text(detail).editrFont(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        if !handsFree.issue.isEmpty {
          Label(handsFree.issue, systemImage: "exclamationmark.triangle").editrFont(.caption).foregroundStyle(.orange)
        }
      }
      Spacer(minLength: 8)
      Button(handsFree.on ? "End" : "Go Live", systemImage: handsFree.on ? "stop.fill" : "mic.fill") { handsFree.toggle() }
        .editrButton(handsFree.on ? .secondary : .primary).controlSize(.large)
        .help(handsFree.on ? "End hands-free Computer Use and Live voice" : "Start Computer Use with Live voice; EditR steps aside so you can watch")
    }
    .editrCard(padding: 16, accented: true)
  }
  private var detail: String {
    if handsFree.on { return "Talk to tell it what to do. The bubble at the top of the screen shows what it's doing and asks you there." }
    let choice = HandsFree.choice
    _ = modeName  // Read, so the card follows Settings.
    let mode = choice.mode
    let who: String
    switch choice {
    case .local: who = "\(choice.name) uses your Mac"
    case .command where mode != .hybrid: who = "\(choice.name) uses your Mac in \(mode.title)"
    default: who = "\(choice.name) plans and \(UsRDriver.local.title), on this Mac, clicks"
    }
    return who + (background ? ", in the background," : ", on the full screen,") + " while you talk. "
      + "Approvals and choices show at the top of the screen; say “allow” or “deny”. Change it in Settings › Computer Use."
  }
}
