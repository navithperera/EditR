import SwiftUI

private enum AtlasAction: String, Identifiable {
  case create = "Add Memory"
  case child = "Add Branch"
  case edit = "Edit Memory"
  case link = "Edit Connections"
  case remove = "Remove Memory"
  var id: Self { self }
}

struct MemoryAtlas: View {
  @EnvironmentObject private var brain: Brain
  @Environment(\.colorScheme) private var scheme
  @Environment(\.theme) private var theme
  @Environment(\.openSettings) private var openSettings
  @AppStorage("settingsPane") private var settingsPane = SettingsPane.general.rawValue
  /// Local changes last for this visit. Settings owns the next visit's starting layout.
  @State private var layout = AtlasLayout(rawValue: UserDefaults.standard.string(forKey: "atlasLayout") ?? "") ?? .orbit
  @AppStorage("atlasShowsLayoutPicker") private var showsLayoutPicker = true
  @AppStorage("atlasFolderGuides") private var folderGuides = true
  private var links: [[String]] { brain.atlasLinks }
  @State private var graph = AtlasGeometry(notes: [], links: [], layout: .orbit)
  @State private var graphNotes: [NoteRow] = []
  @State private var zoom = 1.0
  @State private var camera = 0
  private struct OpenOutline: Identifiable { let note: NoteRow; let heading: String?; var id: String { note.path } }
  @State private var outline: OpenOutline?
  @State private var action: AtlasAction?
  @State private var message = ""
  @State private var queued = false
  private var tint: Color { theme.primary }
  private var current: NoteRow? { brain.notes.first { $0.path == brain.selection } }
  private func arrange() {
    graphNotes = brain.notes.sorted { $0.path < $1.path }
    graph = AtlasGeometry(notes: graphNotes, links: links, layout: layout, sections: brain.atlasSections)
  }
  private func openAtlasSettings() {
    settingsPane = SettingsPane.search.rawValue
    openSettings()
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      ViewThatFits(in: .horizontal) {
        HStack(spacing: 16) { title; controls.fixedSize(); Spacer(minLength: 0); addButton }
        VStack(alignment: .leading, spacing: 10) {
          HStack { title; Spacer(); addButton }
          controls
        }
      }
      canvas
        .help(layout.hint)
      if let n = current, let vault = brain.vault {
        inspector(n, vault: vault)
      }
      if !message.isEmpty {
        HStack(spacing: 8) {
          Image(systemName: queued ? "tray.and.arrow.down" : "checkmark.circle")
            .foregroundStyle(queued ? Color.secondary : tint)
          Text(message).editrFont(.caption).textSelection(.enabled)
          if queued { Button("Open Review Queue") { brain.area = .review }.buttonStyle(.link) }
          Spacer()
          Button {
            message = ""
          } label: {
            Image(systemName: "xmark")
          }.buttonStyle(.borderless).accessibilityLabel("Dismiss").help("Dismiss")
        }.editrFont(.caption).padding(.horizontal, 4)
      }
    }.padding(20).frame(minWidth: 360)
      .onAppear { arrange() }
      .onChange(of: brain.notes) { arrange() }
      .onChange(of: brain.atlasSections) { arrange() }
      .onChange(of: links) { arrange() }
      .onChange(of: layout) {
        camera += 1
        zoom = 1
        arrange()
      }
      .task { await brain.refresh() }
      .sheet(item: $outline) { item in MemoryOutline(note:item.note, initialSection:item.heading) }
      .sheet(item: $action) { operation in
        AtlasEditor(
          operation: operation, note: current, notes: brain.notes, links: links,
          scope: brain.guardArgs
        ) { staged, path in
          queued = staged
          message = staged ? "Change sent to the Review Queue." : "Saved to your vault."
          if !staged, let path, operation == .create || operation == .child {
            brain.selection = path
          }
        }
      }
  }

  private var title: some View {
    VStack(alignment: .leading, spacing: 2) {
      Text("Atlas").editrFont(.title, weight: .semibold)
      Text("\(brain.notes.count) \(brain.notes.count == 1 ? "memory" : "memories") · \(links.count) \(links.count == 1 ? "link" : "links")")
        .editrFont(.subheadline).foregroundStyle(.secondary).monospacedDigit()
    }.fixedSize()
  }

  private var addButton: some View {
    Button("Add Memory", systemImage: "plus") { action = .create }
      .editrButton(.primary).controlSize(.large).fixedSize()
      .keyboardShortcut("n", modifiers: [.command, .option])
      .help("Add a memory to Atlas (⌥⌘N)")
  }

  private var controls: some View {
    HStack(spacing: 10) {
      if showsLayoutPicker {
        AtlasLayoutPicker(layout: $layout).labelsHidden().frame(maxWidth: 400)
      } else {
        Button(action: openAtlasSettings) {
          Label(layout.rawValue, systemImage: layout.symbol)
        }.editrButton().help("Choose the starting view in Settings › Search & Atlas")
      }
      Spacer()
    }
  }

  private var canvas: some View {
    ZStack {
      // A flat surface: no gradients in any style.
      RoundedRectangle(cornerRadius: theme.cardRadius, style: .continuous).fill(
        theme.isNative ? Color(nsColor: .controlBackgroundColor) : theme.surface)
      if layout == .list {
        AtlasList(select: { brain.selection = $0 }) { path, heading in
          guard let n = brain.notes.first(where: { $0.path == path }) else { return }
          brain.selection = path
          outline = OpenOutline(note: n, heading: heading)
        }
      } else if layout == .map {
        MemoryMapView(accent: tint, zoom: $zoom) { path, heading in
          guard let n = brain.notes.first(where: { $0.path == path }) else { return }
          brain.selection = path
          outline = OpenOutline(note: n, heading: heading)
        }.id(camera)
      } else {
        AtlasPlot(
          notes: graphNotes, graph: graph, folderGuides: folderGuides, selection: brain.selection,
          accent: tint, select: { brain.selection = $0 }, openSection: { path, heading in
            guard let n = graphNotes.first(where: { $0.path == path }) else { return }
            brain.selection = path
            outline = OpenOutline(note:n,heading:heading)
          }, zoom: $zoom
        ).id(camera)
      }
      if brain.notes.isEmpty {
        ContentUnavailableView {
          Label("Your atlas is empty", systemImage: "globe")
        } description: {
          Text("Add a memory, or bring in what another AI knows about you with Share with Other AIs.")
        } actions: {
          Button("Add Memory", systemImage: "plus") { action = .create }.editrButton(.primary)
        }
      } else if links.isEmpty && layout != .list {
        Text("Select a memory, then choose Connect to link it to another.")
          .editrFont(.callout).foregroundStyle(.secondary)
          .padding(.horizontal, 14).padding(.vertical, 8)
          .controlSurface()
          .frame(maxHeight: .infinity, alignment: .top).padding(.top, 52)
          .allowsHitTesting(false)
      }
    }
    .overlay(alignment: .topLeading) { if layout != .list { legend.padding(12) } }
    .overlay(alignment: .bottomTrailing) { if layout != .list { zoomControls.padding(12) } }
    .clipShape(RoundedRectangle(cornerRadius: theme.cardRadius, style: .continuous))
    .overlay(
      RoundedRectangle(cornerRadius: theme.cardRadius, style: .continuous).strokeBorder(
        Color.primary.opacity(0.08))
    )
    .frame(minHeight: 220)
  }

  private var legend: some View {
    let present = Set(brain.notes.map(\.type))
    let kinds = MemoryKind.all.filter(present.contains)
    let link = HStack(spacing: 4) {
      Image(systemName: "arrow.right").foregroundStyle(tint).fontWeight(.semibold)
      Text("Link")
    }
    return ViewThatFits(in: .horizontal) {
      HStack(spacing: 12) {
        ForEach(kinds, id: \.self) { kind in
          HStack(spacing: 5) {
            Circle().fill(theme.kind(kind)).frame(width: 8, height: 8)
            Text(MemoryKind.name(kind))
          }
        }
        if !kinds.isEmpty { Divider().frame(height: 12) }
        link
        if layout == .canopy {
          HStack(spacing: 4) {
            Image(systemName: "ellipsis").foregroundStyle(.secondary)
            Text("From vault")
          }
        } else if folderGuides {
          HStack(spacing: 4) {
            Image(systemName: "ellipsis").foregroundStyle(.secondary)
            Text("Same folder")
          }
        }
      }
      HStack(spacing: 6) {
        ForEach(kinds, id: \.self) { kind in
          Circle().fill(theme.kind(kind)).frame(width: 8, height: 8)
            .help(MemoryKind.name(kind))
        }
        link
      }
    }
    .editrFont(.caption).padding(.horizontal, 12).padding(.vertical, 7)
    .controlSurface()
  }

  private var zoomControls: some View {
    HStack(spacing: 2) {
      Button {
        zoom = max(0.35, zoom / 1.35)
      } label: {
        Image(systemName: "minus.magnifyingglass").frame(width: 26, height: 22)
      }.help("Zoom out (⌘−)").keyboardShortcut("-", modifiers: .command)
      Button {
        camera += 1
        zoom = 1
      } label: {
        Image(systemName: "scope").frame(width: 26, height: 22)
      }.help("Back to the starting view (⌘0)").keyboardShortcut("0", modifiers: .command)
      Button {
        zoom = min(12, zoom * 1.35)
      } label: {
        Image(systemName: "plus.magnifyingglass").frame(width: 26, height: 22)
      }.help("Zoom in (⌘=)").keyboardShortcut("=", modifiers: .command)
    }.buttonStyle(.borderless).padding(5).controlSurface()
  }

  private func inspector(_ n: NoteRow, vault: EditrEngineClient.Vault) -> some View {
    let titles = Dictionary(brain.notes.map { ($0.path, $0) }, uniquingKeysWith: { a, _ in a })
    let outgoing = links.filter { $0.count == 2 && $0[0] == n.path }.map { $0[1] }
    let incoming = links.filter { $0.count == 2 && $0[1] == n.path }.map { $0[0] }
    let file = URL(fileURLWithPath: vault.path).appendingPathComponent(n.path)
    return VStack(alignment: .leading, spacing: 10) {
      HStack(alignment: .top, spacing: 10) {
        Circle().fill(theme.kind(n.type)).frame(width: 10, height: 10).padding(.top, 6)
        VStack(alignment: .leading, spacing: 3) {
          Text(n.title).editrFont(.headline).lineLimit(1)
          Button {
            NSWorkspace.shared.activateFileViewerSelecting([file])
          } label: {
            Label(n.path, systemImage: "folder").lineLimit(1).truncationMode(.middle)
          }.buttonStyle(.link).editrFont(.caption).help("Reveal \(file.path) in Finder")
        }
        Spacer(minLength: 8)
        HStack(spacing: 6) {
          Button {
            action = .link
          } label: {
            Label("Connect", systemImage: "link.badge.plus")
          }.help("Add, redirect or remove a link from this memory")
          Button {
            outline = OpenOutline(note:n,heading:nil)
          } label: {
            Label("Contents", systemImage:"list.bullet.indent")
          }.help("Read and edit the sections and statements inside this memory")
          Menu {
            Button("Edit Markdown…",systemImage:"pencil") { action = .edit }
            Button("Add Branch…", systemImage: "arrow.triangle.branch") { action = .child }
            Button("Edit Connections…", systemImage: "link") { action = .link }
            Button("Reveal in Finder", systemImage: "folder") {
              NSWorkspace.shared.activateFileViewerSelecting([file])
            }
            Divider()
            Button("Remove Memory…", systemImage: "trash", role: .destructive) { action = .remove }
          } label: {
            Label("More", systemImage: "ellipsis")
          }.menuIndicator(.hidden).fixedSize().help("More actions")
        }.editrButton().labelStyle(.titleAndIcon).controlSize(.regular)
      }
      if outgoing.isEmpty && incoming.isEmpty {
        Text("No links yet. Choose Connect to link this memory, or Add Branch to grow one from it.")
          .editrFont(.caption).foregroundStyle(.secondary)
      }
      linkRow("Links to", "arrow.up.right", outgoing, titles)
      linkRow("Linked from", "arrow.down.left", incoming, titles)
      OutlinePreview(note:n) { heading in outline = OpenOutline(note:n,heading:heading) }.id(n.path)
    }
    .editrCard(padding: 14)
  }

  @ViewBuilder private func linkRow(
    _ title: String, _ symbol: String, _ paths: [String], _ notes: [String: NoteRow]
  ) -> some View {
    if !paths.isEmpty {
      HStack(alignment: .center, spacing: 8) {
        Text(title).editrFont(.caption, weight: .semibold).foregroundStyle(.secondary)
          .frame(width: 74, alignment: .leading)
        ScrollView(.horizontal) {
          HStack(spacing: 6) {
            ForEach(paths, id: \.self) { path in
              let note = notes[path]
              Button {
                brain.selection = path
              } label: {
                HStack(spacing: 5) {
                  Image(systemName: symbol).foregroundStyle(tint)
                  Circle().fill(theme.kind(note?.type ?? "")).frame(width: 6, height: 6)
                  Text(note?.title ?? (path as NSString).lastPathComponent).lineLimit(1)
                }
              }.editrButton().controlSize(.small).help(path)
            }
          }
        }.scrollIndicators(.hidden)
      }
    }
  }
}

private struct AtlasEditor: View {
  @Environment(\.theme) private var theme
  let operation: AtlasAction, note: NoteRow?, notes: [NoteRow], links: [[String]], scope: [String]
  /// Reports whether the change was staged for review, and the new memory's path if any.
  let didSave: (Bool, String?) -> Void
  @EnvironmentObject var brain: Brain
  @Environment(\.dismiss) var dismiss
  @State private var folder = "knowledge"
  @State private var title = ""
  @State private var path = ""
  @State private var bodyText = ""
  @State private var base = ""
  @State private var old = ""
  /// The chosen destination. Empty removes the connection; nil means nothing chosen yet.
  @State private var target: String?
  @State private var query = ""
  @State private var error = ""
  @State private var busy = false
  @State private var loaded = false
  private var creating: Bool { operation == .create || operation == .child }
  private var approval: Bool { brain.mode != "direct" }
  private var symbol: String {
    switch operation {
    case .create: "plus.circle"
    case .child: "arrow.triangle.branch"
    case .edit: "pencil"
    case .link: "link"
    case .remove: "trash"
    }
  }
  private var suggested: String {
    let dir =
      operation == .child
      ? (note?.path as NSString?)?.deletingLastPathComponent ?? folder : folder
    let slug = title.lowercased().split { !$0.isLetter && !$0.isNumber }.joined(separator: "-")
    return (dir.isEmpty ? "" : dir + "/") + (slug.isEmpty ? "memory" : slug) + ".md"
  }
  private var outgoing: [String] {
    links.filter { $0.count == 2 && $0[0] == note?.path }.map { $0[1] }
  }
  private var valid: Bool {
    if creating { return !title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    if operation == .link {
      guard let target else { return false }
      return old.isEmpty ? !target.isEmpty : target != old
    }
    return loaded && (operation != .edit || bodyText.sha256 != base)
  }
  private var confirmTitle: String {
    if busy { return "Saving…" }
    if approval { return "Send for Review" }
    switch operation {
    case .remove: return "Move to Trash"
    case .link: return target == "" ? "Remove Link" : "Save Link"
    case .create, .child: return "Create"
    case .edit: return "Save"
    }
  }
  var body: some View {
    let connected = Set(outgoing)
    VStack(alignment: .leading, spacing: 14) {
      HStack(spacing: 10) {
        Image(systemName: symbol).editrFont(.title2).foregroundStyle(.tint)
        VStack(alignment: .leading, spacing: 1) {
          Text(operation.rawValue).editrFont(.title2, weight: .bold)
          if operation != .create, let note {
            Text(note.title).editrFont(.subheadline).foregroundStyle(.secondary).lineLimit(1)
          }
        }
      }
      if creating {
        Form {
          TextField("Title", text: $title, prompt: Text("What should this memory be called?"))
          if operation == .create {
            Picker("Folder", selection: $folder) {
              ForEach(MemoryKind.all, id: \.self) { kind in
                Label(MemoryKind.name(kind), systemImage: "circle.fill")
                  .foregroundStyle(theme.kind(kind))
                  .tag(kind == "project" ? "projects" : kind)
              }
            }.onChange(of: folder) { path = "" }
          } else if let note {
            LabeledContent("Branch of", value: note.title)
          }
          TextField("File", text: $path, prompt: Text(suggested))
            .editrMono(.body)
        }.formStyle(.grouped).scrollDisabled(true).frame(height: 148)
      }
      if creating || operation == .edit {
        Text(creating ? "Memory" : "Markdown and metadata").editrFont(.subheadline, weight: .medium)
          .foregroundStyle(.secondary)
        TextEditor(text: $bodyText).font(operation == .edit ? .body.monospaced() : .body)
          .scrollContentBackground(.hidden).padding(6)
          .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 8))
          .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(.secondary.opacity(0.25)))
          .disabled(!creating && !loaded).frame(minHeight: 160)
      } else if operation == .link {
        Picker("Link", selection: $old) {
          Text("Add a new link").tag("")
          ForEach(outgoing, id: \.self) { path in
            Text("Change link to " + (notes.first { $0.path == path }?.title ?? path)).tag(path)
          }
        }.onChange(of: old) { target = nil }
        TextField("Find destination memory", text: $query).textFieldStyle(.roundedBorder)
        List(selection: $target) {
          if !old.isEmpty {
            Label("Remove this link", systemImage: "link.badge.minus").foregroundStyle(.red)
              .tag("")
          }
          ForEach(
            notes.filter {
              $0.path != note?.path && !connected.contains($0.path)
                && (query.isEmpty || $0.title.localizedCaseInsensitiveContains(query)
                  || $0.path.localizedCaseInsensitiveContains(query))
            }
          ) { n in
            HStack(spacing: 8) {
              Circle().fill(theme.kind(n.type)).frame(width: 8, height: 8)
              VStack(alignment: .leading) {
                Text(n.title)
                Text(n.path).editrFont(.caption).foregroundStyle(.secondary)
              }
            }.tag(n.path)
          }
        }.frame(minHeight: 180).clipShape(RoundedRectangle(cornerRadius: 8))
      } else {
        Label {
          Text(
            approval
              ? "Propose removing this memory. Once approved, its file moves to the Mac’s Trash. Other notes keep their text and links."
              : "Move this memory’s file to the Mac’s Trash? You can recover it from there. Other notes keep their text and links."
          )
        } icon: {
          Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange)
        }
      }
      if !error.isEmpty {
        Label(error, systemImage: "exclamationmark.octagon").foregroundStyle(.red)
          .textSelection(.enabled)
      }
      HStack {
        Label(
          approval ? "Approval Queue" : "Direct Edits",
          systemImage: approval ? "tray" : "square.and.pencil"
        ).editrFont(.caption).foregroundStyle(.secondary)
          .help(
            approval
              ? "Changes wait in the Review Queue until you approve them."
              : "Changes are written to your vault immediately.")
        Spacer()
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction).disabled(busy)
        Button(confirmTitle) {
          Task { await save() }
        }.keyboardShortcut(.defaultAction).disabled(busy || !valid)
          .editrButton(.primary)
          .tint(operation == .remove || (operation == .link && target == "") ? .red : nil)
      }
    }.padding(22).frame(minWidth: 500, minHeight: 240).editrCanvas()
      .interactiveDismissDisabled(busy)
      .task {
        guard operation == .edit || operation == .remove, let note else { return }
        do {
          let result = try await brain.engine.run(
            ["notes", "read", "--path", note.path] + scope, as: EditrEngineClient.NoteText.self)
          bodyText = result.raw
          base = result.raw.sha256
          loaded = true
        } catch { self.error = error.localizedDescription }
      }
  }
  private func save() async {
    guard valid && !busy else { return }
    busy = true
    defer { busy = false }
    var args: [String]
    var input: String?
    var created: String?
    if creating {
      let file = path.trimmingCharacters(in: .whitespaces)
      created = file.isEmpty ? suggested : file
      args = ["atlas", "create", "--path", created!, "--title", title, "--content-stdin"]
      if operation == .child, let note { args += ["--parent", note.path] }
      input = bodyText
    } else {
      guard let note else { return }
      if operation == .link {
        args = ["atlas", "link", "--path", note.path]
        if !old.isEmpty { args += ["--old", old] }
        if let target, !target.isEmpty { args += ["--new", target] }
      } else {
        args = [
          operation == .edit ? "upsert" : "delete_memory", "--path", note.path,
          "--source-ai", "user", "--reason", operation.rawValue + " in Atlas", "--base-sha256",
          base,
        ]
        if operation == .edit {
          args.append("--content-stdin")
          input = bodyText
        }
      }
    }
    struct Result: Decodable { let proposal_id: String? }
    do {
      let result = try await brain.engine.run(args + scope, input: input, as: Result.self)
      await brain.refresh()
      didSave(result.proposal_id != nil, created)
      dismiss()
    } catch { self.error = error.localizedDescription }
  }
}
