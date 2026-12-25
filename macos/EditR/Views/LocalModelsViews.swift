import SwiftUI

/// Settings › Models: the models in LM Studio, which are loaded, loading and unloading them,
/// which load when EditR opens and deleting one, and Gemma, which EditR runs itself.
struct ModelsSettings: View {
  @ObservedObject private var models = LocalModels.shared
  @AppStorage(LocalModels.conserveKey) private var conserving = true
  @AppStorage("usrAutoGrounding") private var autoGrounding = false
  @State private var atStartup = Set(LocalModels.atStartup)
  @State private var deleting: LocalModels.Model?
  @State private var settingUp = false
  var body: some View {
    Form {
      Section {
        Toggle("Conserve memory with one model at a time", isOn: $conserving)
        if conserving {
          Text("EditR skips startup loads, checks available memory and runs one LM Studio request at a time. Unload the current model before switching. Other apps can still load models.")
            .font(.callout).foregroundStyle(.secondary)
        }
        Toggle(isOn: Binding(get: { !conserving && autoGrounding }, set: { autoGrounding = $0 })) {
          VStack(alignment: .leading, spacing: 2) {
            Text("Let Fast ask Medium")
            Text(conserving ? "Needs more than one model in memory, so turn off the setting above first."
              : "When Gemma can't find something by name, Holo looks for it on the screen. Both stay in memory, about 3.5 GB together.")
              .editrFont(.caption).foregroundStyle(.secondary)
          }
        }
        .disabled(conserving)
        Button("Set Up Models…", systemImage: "wand.and.stars") { settingUp = true }
      } footer: {
        Text("Fast uses Gemma, which EditR runs itself. Medium uses a model from LM Studio, chosen below: Holo 3.1 is recommended.")
      }
      Section {
        GemmaRow(detailed: false)
        LookerRow()
      } header: {
        Text("For Computer Use: Fast and Medium")
      }
      Section {
        if !models.running {
          LMStudioStatus()
        } else if models.models.isEmpty {
          Text("No models are downloaded in LM Studio.").foregroundStyle(.secondary)
        }
        ForEach(models.models) { model in
          ModelRow(
            model: model,
            atStartup: Binding(
              get: { atStartup.contains(model.key) },
              set: {
                if $0 { atStartup.insert(model.key) } else { atStartup.remove(model.key) }
                LocalModels.atStartup = Array(atStartup).sorted()
              }),
            delete: { deleting = model })
        }
        if !models.issue.isEmpty {
          Label(models.issue, systemImage: "exclamationmark.triangle").foregroundStyle(.orange).editrFont(.callout)
        }
      } header: {
        HStack {
          Text("Models in LM Studio")
          Spacer()
          Button("Refresh", systemImage: "arrow.clockwise") { Task { await models.refresh() } }
            .labelStyle(.iconOnly).buttonStyle(.borderless)
        }
      } footer: {
        Text("A loaded model answers at once; others load when first asked, which takes a few seconds. Loaded models use memory until unloaded.")
      }
    }
    .task { await models.refresh() }
    .sheet(isPresented: $settingUp) { ModelSetup() }
    .alert(
      "Delete \(deleting?.name ?? "this model")?", isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } })
    ) {
      Button("Move to Trash", role: .destructive) {
        if let model = deleting { Task { await models.delete(model.key) } }
      }
      Button("Cancel", role: .cancel) {}
    } message: {
      Text("Its \(deleting?.size ?? "") of files move to the Trash, where you can put them back until you empty it.")
    }
  }
}

/// One model in LM Studio: its size and kind, whether it's loaded, and what can be done with it.
private struct ModelRow: View {
  let model: LocalModels.Model
  @Binding var atStartup: Bool
  @AppStorage(LocalModels.conserveKey) private var conserving = true
  let delete: () -> Void
  @ObservedObject private var models = LocalModels.shared
  var body: some View {
    HStack(spacing: 10) {
      Circle().fill(model.isLoaded ? Color.green : Color.secondary.opacity(0.35)).frame(width: 8, height: 8)
        .help(model.isLoaded ? "Loaded" : "Not loaded")
      VStack(alignment: .leading, spacing: 2) {
        HStack(spacing: 6) {
          Text(model.name)
          if model.vision { Image(systemName: "eye").foregroundStyle(.secondary).help("Reads pictures") }
          if UsRDriver.Local.holo.pick(from: models.models.map(\.key)) == model.key {
            Text(UsRDriver.Local.holo.slot).editrFont(.caption).padding(.horizontal, 6).padding(.vertical, 1)
              .background(Capsule().fill(Color.orange.opacity(0.18)))
          }
        }
        Text(([model.isLoaded ? "Loaded" : "Not loaded", model.size, model.format, model.publisher].filter { !$0.isEmpty }).joined(separator: " · "))
          .editrFont(.caption).foregroundStyle(.secondary)
      }
      Spacer()
      if models.busy.contains(model.key) {
        ProgressView().controlSize(.small)
      } else if model.isLoaded {
        Button("Unload") { Task { await models.unload(model.key) } }
      } else {
        Button("Load") { Task { await models.load(model.key) } }
      }
      Menu {
        Toggle("Load When EditR Opens", isOn: $atStartup).disabled(conserving)
        Divider()
        Button("Move to Trash…", systemImage: "trash", role: .destructive, action: delete)
      } label: {
        Image(systemName: "ellipsis.circle")
      }
      .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
    }
    .help(atStartup && !conserving ? "Loads when EditR opens" : "")
  }
}

/// Gemma, the Fast executor: a way to download it, and whether it's in memory. EditR runs it, so
/// it isn't among LM Studio's models.
struct GemmaRow: View {
  /// With what it does, for setting up models.
  var detailed = true
  @ObservedObject private var gemma = Gemma.shared
  @AppStorage(Gemma.Loading.key) private var loading = Gemma.Loading.auto.rawValue
  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      HStack(spacing: 10) {
        if !detailed {
          Circle().fill(gemma.loaded ? Color.green : Color.secondary.opacity(0.35)).frame(width: 8, height: 8)
            .help(gemma.loaded ? "Loaded" : "Not loaded")
        }
        VStack(alignment: .leading, spacing: 2) {
          Text(detailed ? UsRDriver.Local.gemma.slot : Gemma.name)
          Text(detailed ? UsRDriver.Local.gemma.detail : status).editrFont(.caption).foregroundStyle(.secondary)
            .fixedSize(horizontal: false, vertical: true)
        }
        Spacer()
        if detailed, Gemma.ready { Text(Gemma.name).foregroundStyle(.secondary) }
        if Gemma.ready, !gemma.preparing {
          if gemma.loaded {
            Button("Unload") { gemma.unload() }
          } else if gemma.starting {
            ProgressView().controlSize(.small)
          } else {
            Button("Load") { Task { await gemma.loadNow() } }
          }
        }
      }
      if Gemma.ready {
        Picker(selection: $loading) {
          ForEach(Gemma.Loading.allCases, id: \.rawValue) { Text($0.title).tag($0.rawValue) }
        } label: {
          Text("Load Gemma")
          Text(loading == Gemma.Loading.manual.rawValue
            ? "Only when you choose Load. It stays until you unload it, or a model in LM Studio needs the room."
            : "When Fast first needs it, until it has been unused for five minutes.")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
        .onChange(of: loading) { gemma.loadingChanged() }
        if !detailed { copy }
      }
      GemmaDownloadButton()
      if !gemma.issue.isEmpty {
        Label(gemma.issue, systemImage: "exclamationmark.triangle").foregroundStyle(.orange).editrFont(.callout)
      }
    }
  }
  /// Whether macOS's converted copy is there, with Delete, or Convert when it's missing.
  private var copy: some View {
    HStack(spacing: 10) {
      VStack(alignment: .leading, spacing: 2) {
        Text("Converted copy")
        Group {
          if gemma.converting {
            Text("Converting for the Neural Engine, up to half a minute…")
          } else if let size = gemma.copySize {
            Text("On this Mac, \(size.formatted(.byteCount(style: .file))). It makes Gemma load in a second or two. Deleting it unloads Gemma.")
          } else if gemma.copyChecked {
            Text("Missing. Converting writes about 1.2 GB. Otherwise the next load does it.")
          } else {
            Text("Checking…")
          }
        }
        .editrFont(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
      }
      Spacer()
      if gemma.converting {
        ProgressView().controlSize(.small)
      } else if gemma.copySize != nil {
        Button("Delete") { Task { await gemma.deleteCopy() } }.disabled(gemma.starting || gemma.preparing)
      } else if gemma.copyChecked {
        Button("Convert") { Task { await gemma.convert() } }.disabled(gemma.starting || gemma.preparing)
      }
    }
    .task { await gemma.checkCopy() }
  }
  private var status: String {
    if !Gemma.supported { return "Needs macOS 27" }
    if !Gemma.installed { return "Not downloaded" }
    return (gemma.loaded ? "Loaded" : "Not loaded") + " · " + Gemma.downloadSize + " · Neural Engine"
  }
}

/// Downloads Gemma and gets it ready, or says why this Mac can't.
struct GemmaDownloadButton: View {
  @ObservedObject private var gemma = Gemma.shared
  var body: some View {
    if !Gemma.supported {
      Text("Gemma needs macOS 27. Medium works on this Mac.").editrFont(.caption).foregroundStyle(.secondary)
    } else if let done = gemma.progress {
      HStack(spacing: 8) {
        ProgressView(value: done).frame(maxWidth: 220)
        Text("Downloading \(Gemma.name)… \(Int(done * 100))%").editrFont(.caption).foregroundStyle(.secondary)
      }
    } else if gemma.preparing {
      HStack(spacing: 8) {
        ProgressView().controlSize(.small)
        Text("Getting it ready for the Neural Engine, up to half a minute…").editrFont(.caption).foregroundStyle(.secondary)
      }
    } else if !Gemma.installed {
      Button("Download \(Gemma.name) (\(Gemma.downloadSize))", systemImage: "arrow.down.circle") { Task { await gemma.download() } }
    }
  }
}

/// The Medium executor: the model it uses, chosen from LM Studio's vision models, and a way to get
/// the recommended one.
struct LookerRow: View {
  private let local = UsRDriver.Local.holo
  @ObservedObject private var models = LocalModels.shared
  @State private var chosen = ""
  @State private var reasonsChanged = false
  var body: some View {
    // Read so a new choice redraws the row.
    let _ = chosen
    let _ = reasonsChanged
    let keys = models.models.map(\.key)
    let current = local.pick(from: keys)
    VStack(alignment: .leading, spacing: 6) {
      Picker(selection: Binding(get: { current ?? "" }, set: { local.choose($0); chosen = $0 })) {
        if current == nil { Text("No model").tag("") }
        ForEach(models.models.filter { $0.vision || $0.key == current }) { model in
          Text(model.name + (local.matches(model.key) ? " (recommended)" : "")).tag(model.key)
        }
      } label: {
        VStack(alignment: .leading, spacing: 2) {
          Text(local.slot)
          Text(local.detail).editrFont(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
      }
      Toggle(isOn: Binding(get: { local.reasons }, set: { local.setReasons($0); reasonsChanged.toggle() })) {
        VStack(alignment: .leading, spacing: 2) {
          Text("This model reasons")
          Text("On, the model plans its own steps from a task, in the computer_use format Mage-VL-Cowork uses. Off, it is told each step and finds where to click, as Holo does.")
            .editrFont(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
      }
      if local.reasons, let current {
        EffortPicker(engine: UsREffort.lmStudio, model: current, title: "Effort", detail: "How long it thinks before each step, sent to LM Studio as reasoning effort.")
      }
      if !keys.contains(where: local.matches) {
        DownloadButton(recommended: UsRDriver.Local.recommended)
      }
    }
  }
}

/// Downloads a recommended model, with its progress.
struct DownloadButton: View {
  let recommended: LocalModels.Recommended
  @ObservedObject private var models = LocalModels.shared
  var body: some View {
    if let done = models.downloads[recommended.source] {
      HStack(spacing: 8) {
        ProgressView(value: done).frame(maxWidth: 220)
        Text("Downloading \(recommended.name)… \(Int(done * 100))%").editrFont(.caption).foregroundStyle(.secondary)
      }
    } else {
      Button("Download \(recommended.name) (\(recommended.size))", systemImage: "arrow.down.circle") {
        Task { await models.download(recommended.source, name: recommended.name, bytes: recommended.bytes) }
      }
      .disabled(!models.running)
    }
  }
}

/// The setup screen: checks for Gemma and Medium's model, and offers to download them or use
/// models already downloaded. It can be skipped.
struct ModelSetup: View {
  static let seenKey = "modelSetupSeen"
  @ObservedObject private var models = LocalModels.shared
  @Environment(\.dismiss) private var dismiss
  @State private var chosen = ""
  var body: some View {
    // Read so a new choice redraws the rows.
    let _ = chosen
    return VStack(alignment: .leading, spacing: 16) {
      Text("Set up Computer Use on this Mac").editrFont(.title2, weight: .semibold)
      Text("Get a model that finds things on the screen. You can also set this up later in Settings › Models.")
        .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
      GemmaRow().frame(maxWidth: .infinity, alignment: .leading).editrCard()
      if !models.running {
        LMStudioStatus()
      } else {
        setupRow(.holo)
      }
      if !models.issue.isEmpty {
        Label(models.issue, systemImage: "exclamationmark.triangle").foregroundStyle(.orange).editrFont(.callout)
      }
      HStack {
        Spacer()
        Button("Skip") { finish() }.keyboardShortcut(.cancelAction)
        Button("Done") { finish() }.keyboardShortcut(.defaultAction).editrButton(.primary)
      }
    }
    .padding(24).frame(width: 520).editrCanvas()
    .task { await models.refresh() }
  }

  private func setupRow(_ local: UsRDriver.Local) -> some View {
    let keys = models.models.map(\.key)
    let current = local.pick(from: keys)
    let vision = models.models.filter(\.vision)
    return VStack(alignment: .leading, spacing: 6) {
      HStack(spacing: 8) {
        Image(systemName: current == nil ? "circle.dashed" : "checkmark.circle.fill")
          .foregroundStyle(current == nil ? Color.secondary : Color.green)
        Text(local.slot).editrFont(.headline)
        if let current { Text(models.model(current)?.name ?? current).foregroundStyle(.secondary) }
      }
      Text(local.detail).editrFont(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
      HStack(spacing: 12) {
        if !keys.contains(where: local.matches) { DownloadButton(recommended: UsRDriver.Local.recommended) }
        if !vision.isEmpty {
          Menu("Use a Model You Have") {
            ForEach(vision) { model in
              Button(model.name) {
                local.choose(model.key)
                chosen = local.rawValue + model.key
              }
            }
          }
          .fixedSize()
        }
      }
    }
    .frame(maxWidth: .infinity, alignment: .leading).editrCard()
  }

  private func finish() {
    UserDefaults.standard.set(true, forKey: Self.seenKey)
    dismiss()
  }
}

/// Why LM Studio's models aren't listed, with what fixes it: Start for its server, a link to
/// install it, and Check Again.
struct LMStudioStatus: View {
  @ObservedObject private var models = LocalModels.shared
  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      Label(LocalModels.explanation(models.status), systemImage: "exclamationmark.triangle")
        .foregroundStyle(.orange).fixedSize(horizontal: false, vertical: true)
      HStack {
        switch models.status {
        case .notInstalled:
          Link("Get LM Studio", destination: URL(string: "https://lmstudio.ai")!)
        case .closed, .serverOff:
          Button(models.starting ? "Starting…" : "Start Server", systemImage: "play.fill") {
            Task { await models.startServer() }
          }
          .disabled(models.starting)
        case .running:
          EmptyView()
        }
        Button("Check Again", systemImage: "arrow.clockwise") { Task { await models.refresh() } }
      }
    }
  }
}
