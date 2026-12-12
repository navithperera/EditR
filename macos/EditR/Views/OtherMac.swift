import SwiftUI

/// Settings › Devices: the other Macs this Mac is linked to, and connecting to a new one.
struct OtherMacsSection: View {
  @ObservedObject var links: MacLinks
  @Environment(\.openWindow) private var openWindow
  @State private var connecting = false
  @State private var forgetting: LinkedMac?
  var body: some View {
    Section {
      ForEach(links.links) { link in
        HStack(spacing: 10) {
          Image(systemName: "laptopcomputer").foregroundStyle(.secondary)
          VStack(alignment: .leading, spacing: 1) {
            Text(link.name)
            Text("\(links.online.contains(link.id) ? "Connected" : "Offline") · Linked \(link.paired.formatted(date: .abbreviated, time: .omitted))").editrFont(.caption).foregroundStyle(.secondary)
          }
          Spacer()
          Button("Open", systemImage: "macwindow") { openWindow(id: "otherMac", value: link.id) }
          Button("Forget", systemImage: "trash", role: .destructive) { forgetting = link }.labelStyle(.iconOnly)
            .help("Forget \(link.name)")
        }
      }
      Button("Connect to Another Mac…", systemImage: "laptopcomputer.and.arrow.down") { connecting = true }
    } header: {
      Text("Other Macs")
    } footer: {
      Text(
        "See another Mac's memories here as they are there, and bring some or all of them over. Nothing is copied to this Mac until you choose Add or Replace. On the other Mac, choose Pair a Phone or Mac to get a code."
      )
    }
    .sheet(isPresented: $connecting) { ConnectMacSheet(links: links) { connecting = false } }
    .confirmationDialog(
      "Forget \(forgetting?.name ?? "this Mac")?", isPresented: Binding(get: { forgetting != nil }, set: { if !$0 { forgetting = nil } })
    ) {
      Button("Forget Mac", role: .destructive) {
        if let link = forgetting { links.forget(link) }
        forgetting = nil
      }
    } message: {
      Text("To see its memories again, connect to it anew. Remove this Mac on the other one too, in Settings › Devices.")
    }
  }
}

/// Choose a Mac nearby (or type its address), enter its code, and compare the number.
private struct ConnectMacSheet: View {
  @ObservedObject var links: MacLinks
  let done: () -> Void
  @State private var chosen: String?
  @State private var address = ""
  @State private var code = ""
  @State private var number: String?
  @State private var working = false
  @State private var problem = ""
  var body: some View {
    VStack(alignment: .leading, spacing: 14) {
      Text("Connect to Another Mac").editrFont(.title2)
      if let number {
        Text("Check that the other Mac shows this number, then choose Pair there.").foregroundStyle(.secondary)
        Text(number.prefix(3) + " " + number.suffix(3)).font(.system(size: 36, weight: .semibold, design: .monospaced))
          .frame(maxWidth: .infinity)
        ProgressView().frame(maxWidth: .infinity)
      } else {
        Text("On the other Mac, open EditR › Settings › Devices and choose Pair a Phone or Mac. Then choose it here and type its eight-digit code.")
          .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        if links.nearby.isEmpty {
          Label("Looking for Macs with EditR on this network…", systemImage: "antenna.radiowaves.left.and.right")
            .foregroundStyle(.secondary)
        } else {
          Picker("Mac", selection: $chosen) {
            Text("Choose a Mac").tag(String?.none)
            ForEach(links.nearby.keys.sorted(), id: \.self) { Text($0).tag(Optional($0)) }
          }
        }
        TextField("Or its address, such as 192.168.1.20 or a Tailscale name", text: $address)
        TextField("Eight-digit code", text: $code).font(.system(.body, design: .monospaced))
      }
      if !problem.isEmpty { Label(problem, systemImage: "exclamationmark.triangle").foregroundStyle(.orange) }
      HStack {
        Spacer()
        Button("Cancel", role: .cancel, action: done).keyboardShortcut(.cancelAction)
        Button("Connect") {
          working = true
          problem = ""
          Task {
            do {
              try await links.pair(name: address.isEmpty ? chosen : nil, address: address.isEmpty ? nil : address, code: code) { number = $0 }
              done()
            } catch {
              problem = error.localizedDescription
              number = nil
            }
            working = false
          }
        }
        .keyboardShortcut(.defaultAction)
        .disabled(working || code.filter(\.isNumber).count != 8 || (chosen == nil && address.isEmpty))
      }
    }
    .padding(24).frame(width: 440).editrCanvas()
    .onAppear { links.browse() }
    .onDisappear { links.stopBrowsing() }
  }
}

/// Another Mac's memories, read live into memory and never written here, with Add and Replace.
struct OtherMacView: View {
  @Environment(\.theme) private var theme
  @State private var reading = false
  let linkID: String
  @ObservedObject var links = Brain.shared.macLinks
  @State private var notes: [NoteRow] = []
  @State private var level = "personal"
  @State private var selection: String?
  @State private var text = ""
  @State private var query = ""
  @State private var hits: [String]?
  @State private var problem = ""
  @State private var loading = true
  @State private var adding = false
  @State private var replacing = false
  @AppStorage("otherMacSharesWithAIs") private var shareWithAIs = true

  private var link: LinkedMac? { links.links.first { $0.id == linkID } }

  var body: some View {
    NavigationSplitView {
      List(selection: $selection) {
        ForEach(shown) { note in
          VStack(alignment: .leading, spacing: 2) {
            Text(note.title).lineLimit(1)
            Text(note.path).editrFont(.caption).foregroundStyle(.secondary).lineLimit(1)
          }.tag(note.path)
        }
      }
      .searchable(text: $query, prompt: "Search \(link?.name ?? "the other Mac")")
      .overlay {
        if loading {
          ProgressView("Loading memories…")
        } else if problem.isEmpty && shown.isEmpty {
          ContentUnavailableView(notes.isEmpty ? "No memories shared" : "No matches", systemImage: "tray")
        }
      }
      .scrollContentBackground(theme.isNative ? .automatic : .hidden)
      .background(theme.isNative ? .clear : theme.surface)
      .navigationSplitViewColumnWidth(min: 210, ideal: 250, max: 420)
    } detail: {
      Group {
        if reading {
          ProgressView("Opening memory…")
        } else if selection == nil {
          ContentUnavailableView("Select a memory", systemImage: "doc.text")
        } else {
          ScrollView {
            Text(text.isEmpty ? "No text to show" : text).editrMono(.body).textSelection(.enabled)
              .frame(maxWidth: 720, alignment: .leading).padding(20)
          }
        }
      }.frame(maxWidth: .infinity, maxHeight: .infinity).editrCanvas()
    }
    .navigationTitle(link.map { "\($0.name)'s memories" } ?? "Other Mac")
    .navigationSubtitle(subtitle)
    .toolbar {
      ToolbarItemGroup {
        Toggle(isOn: $shareWithAIs) { Label("Let AIs See These", systemImage: "sparkles") }
          .help("While this window is open, AIs connected to this Mac can search and read these memories, marked as \(link?.name ?? "the other Mac")'s, up to each AI's own access level.")
        Button("Add to This Mac…", systemImage: "square.and.arrow.down") { adding = true }
          .help("Bring over memories this Mac doesn't have. You see what would change first.")
        Button("Replace This Mac's Memories…", systemImage: "arrow.triangle.2.circlepath") { replacing = true }
          .help("Make this Mac's memories exactly the other Mac's, as when moving to a new Mac. A backup is kept for 30 days.")
      }
    }
    .overlay(alignment: .bottom) {
      if !problem.isEmpty {
        HStack {
          Label(problem, systemImage: "exclamationmark.triangle").textSelection(.enabled)
          Button("Try Again") {
            Task { await load(); if problem.isEmpty { await read() } }
          }.disabled(loading || reading || link == nil)
        }.padding(10).controlSurface().padding()
      }
    }
    .task(id: linkID) { await load() }
    .task(id: selection) { await read() }
    .task(id: query) { await search() }
    .onChange(of: shareWithAIs) { _, on in links.share(on ? linkID : nil) }
    .onAppear { if shareWithAIs { links.share(linkID) } }
    .onDisappear { links.share(nil, closing: linkID) }
    .sheet(isPresented: $adding) { if let link { TransferSheet(link: link, replace: false, level: level) { adding = false } } }
    .sheet(isPresented: $replacing) { if let link { TransferSheet(link: link, replace: true, level: level) { replacing = false } } }
    .frame(minWidth: 760, minHeight: 480)
  }

  private var shown: [NoteRow] {
    guard let hits else { return notes }
    return notes.filter { hits.contains($0.path) }
  }
  private var subtitle: String {
    guard let link else { return "" }
    let state = links.online.contains(link.id) ? "Connected" : "Not connected"
    let sees = level == "private" ? "everything" : level == "personal" ? "normal and personal memories" : "normal memories"
    return "\(state) · \(notes.count) memories · shares \(sees) with this Mac · nothing is saved here"
  }

  private func load() async {
    guard let link else { loading = false; problem = "This Mac is no longer linked."; return }
    loading = true
    do {
      let hello = try await links.call(link, "hello", ["name": JSON(Host.current().localizedName ?? "Mac")])
      level = hello["device"]?["level"]?.string ?? "personal"
      let list = try await links.call(link, "notes.list")
      notes = (list.array ?? []).compactMap { o in
        guard let path = o["path"]?.string else { return nil }
        return NoteRow(path: path, title: o["title"]?.string ?? path, type: o["type"]?.string ?? "", updated: o["updated"]?.string ?? "", summary: o["summary"]?.string ?? "", tags: o["tags"]?.string ?? "")
      }
      problem = ""
    } catch {
      problem = error.localizedDescription
    }
    loading = false
  }
  private func read() async {
    text = ""
    reading = false
    guard let link, let path = selection else { return }
    reading = true
    defer { if !Task.isCancelled && selection == path { reading = false } }
    do {
      let note = try await links.call(link, "notes.read", ["path": .string(path)])
      guard !Task.isCancelled, selection == path else { return }
      problem = ""
      text = note["raw"]?.string ?? note["text"]?.string ?? ""
    } catch {
      if !Task.isCancelled && selection == path { problem = error.localizedDescription }
    }
  }
  private func search() async {
    let q = query.trimmingCharacters(in: .whitespaces)
    guard let link, !q.isEmpty else { hits = nil; return }
    try? await Task.sleep(for: .milliseconds(300))
    guard !Task.isCancelled else { return }
    let found = try? await links.call(link, "search", ["query": .string(q)])
    guard !Task.isCancelled else { return }
    hits = (found?.array ?? []).compactMap { $0["path"]?.string }
  }
}

/// Add or Replace, always as: read the other Mac's notes into memory, show the preview, then
/// apply only what the owner confirms. Replacing also asks for the other Mac's name, typed.
private struct TransferSheet: View {
  let link: LinkedMac
  let replace: Bool
  let level: String
  let done: () -> Void
  @EnvironmentObject var brain: Brain
  @State private var notes: [(path: String, raw: String)] = []
  @State private var preview: JSON?
  @State private var progress = ""
  @State private var problem = ""
  @State private var review = true
  @State private var typed = ""
  @State private var understood = false
  @State private var result: String?
  @State private var backup: String?
  @State private var working = false

  private var payload: String {
    let notes = JSON.array(notes.map { ["path": .string($0.path), "raw": .string($0.raw)] })
    return String(decoding: JSON.object(["source": .string(link.name), "notes": notes]).data(), as: UTF8.self)
  }

  var body: some View {
    VStack(alignment: .leading, spacing: 14) {
      Text(replace ? "Replace This Mac's Memories" : "Add Memories from \(link.name)").editrFont(.title2)
      if let result {
        Label(result, systemImage: "checkmark.circle.fill").foregroundStyle(.green)
        HStack {
          if let backup {
            Button("Undo", systemImage: "arrow.uturn.backward") { Task { await undo(backup) } }.disabled(working)
          }
          Spacer()
          Button("Done", action: done).keyboardShortcut(.defaultAction)
        }
      } else if replace && level != "private" {
        Label(
          "\(link.name) doesn't share its private memories with this Mac, so replacing would lose them. On \(link.name), open Settings › Devices and set this Mac to Everything, including private. Then try again.",
          systemImage: "lock.fill"
        ).fixedSize(horizontal: false, vertical: true)
        HStack { Spacer(); Button("OK", action: done).keyboardShortcut(.defaultAction) }
      } else if let preview {
        summary(preview)
        if replace {
          Text("To make sure this is what you want, type “\(link.name)”:").editrFont(.callout)
          TextField(link.name, text: $typed)
          Toggle("I understand every memory on this Mac will be replaced. A backup is kept for 30 days, and Undo puts everything back.", isOn: $understood)
        } else {
          Picker("Apply", selection: $review) {
            Text("Send to the Review Queue (nothing changes until I approve)").tag(true)
            Text("Add now (Undo for 7 days)").tag(false)
          }.pickerStyle(.radioGroup)
          if !review {
            Toggle("I've checked what will be added, and want it on this Mac now", isOn: $understood)
          }
        }
        if !problem.isEmpty { Label(problem, systemImage: "exclamationmark.triangle").foregroundStyle(.orange) }
        HStack {
          Spacer()
          Button("Cancel", role: .cancel, action: done).keyboardShortcut(.cancelAction)
          Button(replace ? "Replace Memories" : review ? "Send for Review" : "Add Memories", role: replace ? .destructive : nil) {
            Task { await apply(preview) }
          }
          .disabled(working || (preview["changed"]?.int ?? 0) == 0 || (replace && (typed != link.name || !understood)) || (!replace && !review && !understood))
        }
      } else {
        ProgressView(progress.isEmpty ? "Reading \(link.name)'s memories…" : progress)
        if !problem.isEmpty {
          Label(problem, systemImage: "exclamationmark.triangle").foregroundStyle(.orange)
          HStack { Spacer(); Button("Close", action: done) }
        }
      }
    }
    .padding(24).frame(width: 520).editrCanvas()
    .onChange(of: review) { understood = false }
    .task { if !(replace && level != "private") { await load() } }
  }

  @ViewBuilder private func summary(_ p: JSON) -> some View {
    let new = p["new_notes"]?.array?.count ?? 0
    let merged = p["merged"]?.array ?? []
    let removed = p["removed"]?.array?.count ?? 0
    let changed = p["changed"]?.int ?? 0
    VStack(alignment: .leading, spacing: 6) {
      if changed == 0 {
        Label(replace ? "This Mac's memories already match." : "This Mac already has all of these memories.", systemImage: "checkmark.circle")
      } else if replace {
        Label("\(notes.count) memories come from \(link.name)", systemImage: "arrow.down.doc")
        Label("\(changed - removed - new) here change, \(new) are new", systemImage: "pencil")
        Label("\(removed) memories only on this Mac are removed", systemImage: "trash").foregroundStyle(removed > 0 ? .red : .secondary)
      } else {
        Label("\(new) new memories", systemImage: "plus.square")
        Label("\(p["statements"]?.int ?? 0) statements added to \(merged.count) memories you have", systemImage: "text.badge.plus")
        Text("Nothing here is removed or rewritten: only what this Mac lacks is added, with its sources.")
          .editrFont(.caption).foregroundStyle(.secondary)
      }
    }
  }

  private func load() async {
    do {
      notes = try await brain.macLinks.allNotes(link) { read, total in progress = "Reading \(read) of \(total) memories…" }
      preview = try await brain.engine.run(
        ["transfer", replace ? "preview-replace" : "preview-import", "--content-stdin"] + brain.guardArgs, input: payload, as: JSON.self)
    } catch {
      problem = error.localizedDescription
    }
  }
  private func apply(_ preview: JSON) async {
    guard let fingerprint = preview["fingerprint"]?.string else { return }
    working = true
    defer { working = false }
    do {
      var args = ["transfer", replace ? "replace" : "import", "--confirm", fingerprint, "--content-stdin"]
      if !replace && review { args += ["--review", "true"] }
      let r = try await brain.engine.run(args + brain.guardArgs, input: payload, as: JSON.self)
      backup = r["backup"]?["id"]?.string
      result = replace
        ? "This Mac now has \(link.name)'s memories. The old ones are backed up for 30 days."
        : review ? "\(r["proposals"]?.int ?? 0) changes wait in the Review Queue." : "Added. Undo works for 7 days."
      await brain.refresh()
    } catch {
      problem = error.localizedDescription
    }
  }
  private func undo(_ id: String) async {
    working = true
    defer { working = false }
    do {
      _ = try await brain.engine.run(["reorganize", "revert", "--id", id] + brain.guardArgs, as: JSON.self)
      result = "Undone: this Mac's memories are as they were."
      backup = nil
      await brain.refresh()
    } catch {
      problem = error.localizedDescription
    }
  }
}
