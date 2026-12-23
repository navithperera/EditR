import SwiftUI
import UniformTypeIdentifiers

struct WriterSettings: View {
  @AppStorage("questionCards") private var enabled = true
  @AppStorage(DraftRewriter.automaticKey) private var automatic = ""
  @ObservedObject var mixr: MixRSession
  @State private var local: [String] = []
  @State private var loaded = false
  @State private var guide: TuneGuides.Family?

  var body: some View {
    Section("Messages") {
      RewriteModelPicker(edit: .clean, tools: mixr.tools, local: local, loaded: loaded)
      RewriteModelPicker(edit: .tune, tools: mixr.tools, local: local, loaded: loaded)
      Picker("When I send a message", selection: $automatic) {
        Text("Send it as I wrote it").tag("")
        Text("Clean it up first").tag(DraftRewriter.Edit.clean.rawValue)
        Text("Tune it first").tag(DraftRewriter.Edit.tune.rawValue)
      }
      Text("Clean up tidies rambling. Tune writes your message the way the AI answering likes to be asked. Apple Intelligence and LM Studio stay on this Mac; other AIs get the message through their own service and count toward your plan. Short replies and commands are sent as they are.")
        .editrFont(.caption).foregroundStyle(.secondary)
      LabeledContent("Tune guides") {
        Menu("Edit") {
          ForEach(TuneGuides.Family.allCases) { family in
            Button(family.name + (TuneGuides.custom(family) == nil ? "" : " · yours")) { guide = family }
          }
        }.fixedSize()
      }
      Toggle("Let AIs ask with cards", isOn: $enabled)
    }
    .sheet(item: $guide) { TuneGuideEditor(family: $0) }
    .task {
      local = await LMStudio.models()
      await mixr.load()
      loaded = true
    }
  }
}

private struct RewriteModelPicker: View {
  let edit: DraftRewriter.Edit
  let tools: [AICommand.Tool]
  let local: [String]
  let loaded: Bool
  @AppStorage private var model: String
  init(edit: DraftRewriter.Edit, tools: [AICommand.Tool], local: [String], loaded: Bool) {
    self.edit = edit
    self.tools = tools
    self.local = local
    self.loaded = loaded
    _model = AppStorage(wrappedValue: "", edit.key)
  }
  private struct Row: Identifiable { let id, name: String }
  private func rows(_ kind: AICommand.Kind) -> [Row] {
    WavRModels.list(kind).map {
      Row(id: DraftRewriter.Choice.command(kind, $0.slug).saved, name: kind.rawValue.capitalized + " · " + $0.name)
    }
  }
  private var known: Bool {
    model.isEmpty || local.contains(model) || tools.contains { rows($0.kind).contains { $0.id == model } }
  }
  private var savedName: String {
    switch DraftRewriter.Choice(model) {
    case .apple: "Apple Intelligence"
    case .local(let name): name
    case .command(let kind, let slug): kind.rawValue.capitalized + " · " + WavRModels.name(kind, slug)
    }
  }
  var body: some View {
    Picker(edit == .clean ? "Clean up with" : "Tune with", selection: $model) {
      Text("Apple Intelligence").tag("")
      if !local.isEmpty {
        Section("LM Studio") { ForEach(local, id: \.self) { Text($0).tag($0) } }
      }
      ForEach(tools, id: \.kind) { tool in
        Section(tool.name) { ForEach(rows(tool.kind)) { Text($0.name).tag($0.id) } }
      }
      if !known { Text(savedName + (loaded ? " · unavailable" : "")).tag(model) }
    }
  }
}

private struct TuneGuideEditor: View {
  let family: TuneGuides.Family
  @Environment(\.dismiss) private var dismiss
  @State private var text: String
  @State private var choosing = false
  @State private var issue = ""
  @State private var loading: Task<Void, Never>?
  init(family: TuneGuides.Family) {
    self.family = family
    _text = State(initialValue: TuneGuides.guide(family))
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text("Guide for \(family.name)").editrFont(.title3, weight: .bold)
      Text("Tune follows this when \(family.name) will answer. Write your own, or load a system card or prompting guide. A long file is shortened once by the Tune model, and the short version is kept here.")
        .editrFont(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
      TextEditor(text: $text).frame(height: 260).editrField().accessibilityLabel("Guide")
        .disabled(loading != nil)
      if loading != nil { ProgressView("Reading…").controlSize(.small) }
      if !issue.isEmpty { Text(issue).foregroundStyle(.orange).fixedSize(horizontal: false, vertical: true) }
      HStack {
        Button("Load File…") { choosing = true }.disabled(loading != nil)
        Button("Use Built-in") { text = TuneGuides.builtIn(family) }.disabled(loading != nil)
        Spacer()
        Text("\(text.count) / \(TuneGuides.limit)").editrFont(.caption)
          .foregroundStyle(text.count > TuneGuides.limit ? AnyShapeStyle(.orange) : AnyShapeStyle(.secondary))
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Button("Save") { TuneGuides.save(text, for: family); dismiss() }
          .keyboardShortcut(.defaultAction).disabled(loading != nil || text.count > TuneGuides.limit)
      }
    }
    .padding(20).frame(width: 560).editrCanvas()
    .fileImporter(isPresented: $choosing, allowedContentTypes: [.pdf, .plainText, UTType(filenameExtension: "md") ?? .text]) { result in
      guard case .success(let url) = result else { return }
      issue = ""
      loading = Task {
        defer { loading = nil }
        do {
          let guide = try await TuneGuides.read(url, for: family)
          if !Task.isCancelled { text = guide }
        } catch { if !Task.isCancelled { issue = error.localizedDescription } }
      }
    }
    .onDisappear { loading?.cancel() }
  }
}
