import AppKit
import SwiftUI

struct Meta: Decodable {
  var title = "", status = "", confidence = "", tags: [String] = [], sources: [String] = []
  enum CodingKeys: String, CodingKey { case title, status, confidence, tags, sources }
  init() {}
  init(from decoder: Decoder) throws {
    let c = try decoder.container(keyedBy: CodingKeys.self)
    title = (try? c.decode(String.self, forKey: .title)) ?? ""
    status = (try? c.decode(String.self, forKey: .status)) ?? ""
    confidence = (try? c.decode(String.self, forKey: .confidence)) ?? ""
    tags = (try? c.decode([String].self, forKey: .tags)) ?? []
    sources = (try? c.decode([String].self, forKey: .sources)) ?? []
  }
}
private struct ReadNote: Decodable {
  let raw: String
  let frontmatter: Meta
  let backlinks: [NoteRow]
}
@MainActor final class NoteDocument: ObservableObject {
  @Published var text = ""
  @Published var meta = Meta()
  @Published var backlinks: [NoteRow] = []
  @Published var history: [Revision] = []
  @Published var loaded = false
  @Published var dirty = false
  @Published var saving = false
  @Published var rejection = ""
  var base: String { missing ? "absent" : saved.sha256 }
  var missing = false
  var saved = "", path = "", scope: [String] = []
  var timer: Task<Void, Never>?
  func load(_ note: NoteRow, _ brain: Brain) async {
    do {
      path = note.path
      scope = brain.guardArgs
      let result = try await brain.engine.run(
        ["notes", "read", "--path", path] + scope, as: ReadNote.self)
      if !dirty {
        saved = result.raw
        text = result.raw
        meta = result.frontmatter
        backlinks = result.backlinks
        loaded = true
      }
      history = try await brain.engine.run(
        ["timeline", "list", "--path", path] + scope, as: [Revision].self)
    } catch { brain.error = error.localizedDescription }
  }
  func edit(_ new: String, _ brain: Brain) {
    guard loaded, text != new else { return }
    text = new
    dirty = true
    if brain.drafts[ObjectIdentifier(self)] == nil { brain.drafts[ObjectIdentifier(self)] = self }
    guard rejection.isEmpty else { return }
    timer?.cancel()
    timer = Task {
      try? await Task.sleep(for: .milliseconds(680))
      if !Task.isCancelled { await save(brain) }
    }
  }
  func save(_ brain: Brain) async {
    guard loaded, dirty, !saving, rejection.isEmpty else { return }
    saving = true
    defer { saving = false }
    do {
      while text != saved || missing {
        let next = text
        try await brain.engine.execute(
          ["notes", "write", "--path", path, "--base-sha256", base, "--content-stdin"]
            + scope, input: next)
        saved = next
        missing = false
      }
      dirty = false
      brain.drafts.removeValue(forKey: ObjectIdentifier(self))
      await brain.refresh()
    } catch {
      if Task.isCancelled { return }
      rejection = error.localizedDescription
      brain.error = "\(path) has an unsaved draft. Open Memory › Recover Unsaved Draft to resolve it.\n\(rejection)"
    }
  }
  func flush(_ brain: Brain) async {
    timer?.cancel()
    while saving { try? await Task.sleep(for: .milliseconds(25)) }
    await save(brain)
  }
  func recover(_ brain: Brain) async {
    guard dirty, !saving else { return }
    let alert = NSAlert()
    alert.messageText = "Unsaved draft for \(path)"
    alert.informativeText = rejection
    for label in ["Keep Editing", "Copy Draft", "Reload and Merge…", "Discard Draft"] {
      alert.addButton(withTitle: label)
    }
    switch alert.runModal() {
    case .alertSecondButtonReturn: brain.copy(text)
    case .alertThirdButtonReturn:
      do {
        struct Snapshot: Decodable { let raw: String? }
        let disk = try await brain.engine.run(["note", "snapshot", "--path", path] + scope, as: Snapshot.self).raw
        let merge = NSAlert()
        merge.messageText = "Merge changes to \(path)"
        merge.informativeText = "The current file is above. Edit the draft below, then save the merged text."
        func pane(_ raw: String, editable: Bool) -> NSScrollView {
          let scroll = NSTextView.scrollableTextView()
          scroll.translatesAutoresizingMaskIntoConstraints = false
          scroll.widthAnchor.constraint(equalToConstant: 480).isActive = true
          scroll.heightAnchor.constraint(equalToConstant: 140).isActive = true
          let view = scroll.documentView as! NSTextView
          view.isRichText = false
          view.string = raw
          view.isEditable = editable
          return scroll
        }
        let draft = pane(text, editable: true)
        let stack = NSStackView(views: [pane(disk ?? "(File deleted)", editable: false), draft])
        stack.orientation = .vertical
        stack.frame.size = stack.fittingSize
        merge.accessoryView = stack
        merge.addButton(withTitle: "Save Merge")
        merge.addButton(withTitle: "Cancel")
        if merge.runModal() == .alertFirstButtonReturn {
          rebase(on: disk, merged: (draft.documentView as! NSTextView).string)
          await save(brain)
        }
      } catch { brain.error = error.localizedDescription }
    case NSApplication.ModalResponse(rawValue: 1003):
      struct Snapshot: Decodable { let raw: String? }
      if let result = try? await brain.engine.run(["note", "snapshot", "--path", path] + scope, as: Snapshot.self) {
        missing = result.raw == nil
        saved = result.raw ?? ""
      }
      discard(brain)
    default: break
    }
  }
  func rebase(on disk: String?, merged: String) {
    missing = disk == nil
    saved = disk ?? ""
    text = merged
    rejection = ""
  }
  func discard(_ brain: Brain) {
    timer?.cancel()
    dirty = false
    text = saved
    rejection = ""
    brain.drafts.removeValue(forKey: ObjectIdentifier(self))
  }
}
struct NoteEditor: View {
  let note: NoteRow
  @Binding var inspector: Bool
  @EnvironmentObject var brain: Brain
  @StateObject var doc: NoteDocument
  @State private var mode = "Edit"
  @State private var delete = false
  @State private var expanded = false
  @AppStorage("editorMode") private var preferredMode = "Edit"
  @AppStorage("editorSize") private var size = 14.0
  @AppStorage("editorFont") private var editorFont = "Monospaced"
  @Environment(\.theme) private var theme
  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      HStack {
        Text(note.title).editrFont(.title2, weight: .semibold).lineLimit(2).help(note.title)
        Spacer()
        Menu {
          Button("Rename…", systemImage: "pencil") { brain.sheet = .rename }
          Button("Reorganize with AI…", systemImage: "wand.and.sparkles") { brain.reorganize([note.path]) }
          Button("Move to Trash…", systemImage: "trash", role: .destructive) { delete = true }
        } label: {
          Image(systemName: "ellipsis.circle")
        }.accessibilityLabel("Note actions").help("Rename, reorganize or delete this note")
      }
      if !inspector {
        let details = ([doc.meta.status, doc.meta.confidence] + doc.meta.tags + doc.meta.sources).filter { !$0.isEmpty }
        if !details.isEmpty {
          DisclosureGroup("Details", isExpanded: $expanded) {
            Text(details.joined(separator: " · ")).editrFont(.callout).textSelection(.enabled)
          }
        }
      }
      HStack {
        Picker("View", selection: $mode) {
          ForEach(["Edit", "Split", "Preview"], id: \.self) { Text($0) }
        }.pickerStyle(.segmented).labelsHidden().frame(maxWidth: 240)
        Spacer()
        Button(doc.saving ? "Saving…" : "Save") { Task { await doc.save(brain) } }.disabled(
          !doc.dirty)
      }
      if !doc.rejection.isEmpty {
        Button("Recover Unsaved Draft…") { Task { await doc.recover(brain); if !doc.dirty { await doc.load(note, brain) } } }
      }
      HSplitView {
        if mode != "Preview" {
          MarkdownInput(
            value: Binding(get: { doc.text }, set: { doc.edit($0, brain) }), size: size,
            monospaced: editorFont == "Monospaced"
          ).disabled(!doc.loaded)
            .frame(minWidth: 240, maxWidth: .infinity)
        }
        if mode != "Edit" {
          MarkdownPreview(raw: doc.text)
            .frame(minWidth: 240, maxWidth: .infinity)
        }
      }
    }.padding(16)
      .inspector(isPresented: $inspector) {
        ScrollView {
          VStack(alignment: .leading, spacing: 12) {
            Text("About this note").editrFont(.headline)
            if let root = brain.vault?.path {
              Button("Show File in Finder", systemImage: "folder") {
                NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: root).appendingPathComponent(note.path)])
              }
            }
            Text(note.path).editrFont(.caption).textSelection(.enabled)
            MetaForm(initial: doc.meta) { fields in
              Task {
                do {
                  let data = try JSONSerialization.data(withJSONObject: fields)
                  let rawBefore = doc.text
                  let res = try await brain.engine.run(
                    [
                      "notes", "format", "--metadata-json", String(decoding: data, as: UTF8.self),
                      "--content-stdin",
                    ] + doc.scope, input: rawBefore, as: EditrEngineClient.NoteText.self)
                  guard rawBefore == doc.text else {
                    throw EngineFailure(message: "Note changed. Apply metadata again.")
                  }
                  doc.edit(res.raw, brain)
                  await doc.save(brain)
                  await doc.load(note, brain)
                } catch { brain.error = error.localizedDescription }
              }
            }.id(doc.loaded)
            Divider()
            if !doc.backlinks.isEmpty { Text("Linked from").editrFont(.headline) }
            ForEach(doc.backlinks) { n in Button(n.title) { brain.openNote(n.path) } }
            if !doc.history.isEmpty { Text("Earlier versions").editrFont(.headline) }
            ForEach(doc.history) { r in
              Menu(r.message) {
                Text(r.timestamp)
                Button("Restore This Version", systemImage: "clock.arrow.circlepath") {
                  brain.change(["timeline", "revert", "--commit", r.commit, "--path", note.path, "--base-sha256", doc.base]) {
                    Task { await doc.load(note, brain) }
                  }
                }
              }
            }
          }.padding()
        }
      }.task {
        mode = preferredMode
        await doc.load(note, brain)
      }
      .onDisappear {
        Task { await doc.flush(brain) }
      }
      .confirmationDialog("Move this note to Trash?", isPresented: $delete) {
        Button("Move to Trash", role: .destructive) {
          brain.change(["notes", "delete", "--path", note.path, "--base-sha256", doc.base]) { brain.selection = nil }
        }
      }
  }
}
private struct MetaForm: View {
  let initial: Meta
  let apply: ([String: Any]) -> Void
  @State private var title = ""
  @State private var status = ""
  @State private var confidence = ""
  @State private var tags = ""
  @State private var sources = ""
  var body: some View {
    VStack(alignment: .leading) {
      TextField("Title", text: $title)
      TextField("Status", text: $status, prompt: Text("active, completed or archived"))
      TextField("How sure", text: $confidence, prompt: Text("verified or inferred"))
      TextField("Tags", text: $tags, prompt: Text("Separate with commas"))
      TextField("Came from", text: $sources, prompt: Text("user, chatgpt, claude…"))
      Button("Save Details", systemImage: "checkmark") {
        let list: (String) -> [String] = {
          $0.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }
        }
        apply([
          "title": title, "status": status, "confidence": confidence, "tags": list(tags),
          "sources": list(sources),
        ])
      }
    }
    .onAppear {
      title = initial.title
      status = initial.status
      confidence = initial.confidence
      tags = initial.tags.joined(separator: ", ")
      sources = initial.sources.joined(separator: ", ")
    }
  }
}
struct MarkdownInput: NSViewRepresentable {
  @Binding var value: String
  let size: Double
  let monospaced: Bool
  final class Coordinator: NSObject, NSTextViewDelegate {
    var parent: MarkdownInput
    var theme = Theme()
    var styled = false
    init(_ p: MarkdownInput) { parent = p }
    func textDidChange(_ n: Notification) {
      guard let t = n.object as? NSTextView else { return }
      parent.value = t.string
      parent.style(t, theme)
    }
  }
  func makeCoordinator() -> Coordinator { Coordinator(self) }
  func makeNSView(context: Context) -> NSScrollView {
    let scroll = NSTextView.scrollableTextView()
    let t = scroll.documentView as! NSTextView
    t.isRichText = false
    t.isAutomaticQuoteSubstitutionEnabled = false
    t.isAutomaticDashSubstitutionEnabled = false
    t.allowsUndo = true
    t.textContainerInset = NSSize(width: 12, height: 12)
    t.setAccessibilityLabel("Markdown note")
    t.delegate = context.coordinator
    return scroll
  }
  func updateNSView(_ scroll: NSScrollView, context: Context) {
    let coordinator = context.coordinator
    let theme = context.environment.theme
    let restyle = !coordinator.styled || coordinator.theme != theme
      || coordinator.parent.size != size || coordinator.parent.monospaced != monospaced
    coordinator.parent = self
    guard let t = scroll.documentView as? NSTextView else { return }
    let changed = t.string != value
    guard changed || restyle else { return }
    if changed { t.string = value }
    coordinator.theme = theme
    coordinator.styled = true
    // Folio and Bloom draw the page in their own paper and ink.
    t.drawsBackground = true
    t.backgroundColor = theme.isNative ? .textBackgroundColor : NSColor(theme.paper)
    t.insertionPointColor = theme.isNative ? .textColor : NSColor(theme.primary)
    scroll.drawsBackground = false
    style(t, theme)
  }
  func style(_ t: NSTextView, _ theme: Theme) {
    guard let store = t.textStorage else { return }
    let range = NSRange(location: 0, length: store.length)
    // The user's editor preference owns line metrics, including while switching style.
    let font: NSFont = monospaced ? .monospacedSystemFont(ofSize: size, weight: .regular) : .systemFont(ofSize: size)
    let ink: NSColor = theme.isNative ? .textColor : NSColor(theme.text)
    if store.length == 0 { t.typingAttributes = [.font: font, .foregroundColor: ink] }
    store.beginEditing()
    store.addAttributes([.font: font, .foregroundColor: ink], range: range)
    for (pattern, color) in [
      ("(?m)^#{1,6} .+$", theme.isNative ? NSColor.systemBlue : NSColor(theme.primary)),
      ("\\[\\[[^\\]]+\\]\\]", theme.isNative ? NSColor.systemPurple : NSColor(theme.tertiary)),
      ("(?m)^[a-z_]+:(?= )", theme.isNative ? NSColor.secondaryLabelColor : NSColor(theme.secondaryText)),
    ] {
      for match in (try? NSRegularExpression(pattern: pattern))?.matches(in: t.string, range: range)
        ?? []
      { store.addAttribute(.foregroundColor, value: color, range: match.range) }
    }
    store.endEditing()
  }
}
private struct MarkdownPreview: View {
  let raw: String
  @EnvironmentObject var brain: Brain
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 7) {
        ForEach(Array(lines.enumerated()), id: \.offset) { _, line in
          let isTitle = line.hasPrefix("#")
          let clean =
            isTitle
            ? String(line.drop(while: { $0 == "#" })).trimmingCharacters(in: .whitespaces) : line
          Text((try? AttributedString(markdown: linked(clean))) ?? AttributedString(clean)).editrFont(isTitle ? .title3 : .body).textSelection(.enabled)
        }
      }.frame(maxWidth: .infinity, alignment: .leading).padding()
    }.environment(
      \.openURL,
      OpenURLAction { url in
        guard url.scheme == "editr" else { return .systemAction }
        let p =
          URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
        if let n = brain.notes.first(where: {
          $0.path == p || $0.path == p + ".md" || $0.title == p
            || ($0.path as NSString).lastPathComponent == p + ".md"
        }) {
          brain.openNote(n.path)
        }
        return .handled
      })
  }
  var lines: [String] {
    var l = raw.components(separatedBy: .newlines)
    if l.first == "---", let end = l.dropFirst().firstIndex(of: "---") { l.removeFirst(end + 1) }
    return l
  }
  func linked(_ text: String) -> String {
    var value = text
    guard let regex = try? NSRegularExpression(pattern: "\\[\\[([^\\]]+)\\]\\]") else {
      return text
    }
    for hit in regex.matches(in: text, range: NSRange(text.startIndex..., in: text)).reversed() {
      let key = (text as NSString).substring(with: hit.range(at: 1)).components(separatedBy: "|")
      var url = URLComponents()
      url.scheme = "editr"
      url.host = "note"
      url.queryItems = [URLQueryItem(name: "path", value: key[0])]
      if let range = Range(hit.range, in: value), let link = url.url {
        value.replaceSubrange(range, with: "[\(key.last ?? key[0])](\(link.absoluteString))")
      }
    }
    return value
  }
}
