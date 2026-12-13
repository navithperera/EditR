import SwiftUI

/// Reorganize chosen memories with an AI, following the owner's instruction. Nothing is written
/// until the owner applies the preview, and a backup undoes it for a day.
struct ReorganizeSheet: View {
  @Environment(\.accessibilityReduceMotion) private var reduced
  @EnvironmentObject private var brain: Brain
  @ObservedObject var session: ReorganizeSession
  @StateObject private var dictation = Dictation()
  @State private var filter = ""
  @State private var showMore = false
  @State private var beforeSpeech = ""
  @State private var confirmRevert: (backup: ReorganizeBackup, message: String)?

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      HStack(spacing: 10) {
        Image(systemName: "wand.and.sparkles").editrFont(.title2).foregroundStyle(.tint)
        VStack(alignment: .leading, spacing: 2) {
          Text("Reorganize with AI").editrFont(.title2, weight: .semibold)
          Text("Choose notes and describe the changes. You’ll review them before saving.")
            .editrFont(.callout).foregroundStyle(.secondary)
        }
      }.padding(20)
      Divider()
      Group {
        switch session.phase {
        case .choosing: choosing
        case .working(let since): working(since)
        case .preview(let plan): ReorganizePreview(plan: plan)
        case .applied(let backup): applied(backup)
        }
      }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
      if !session.issue.isEmpty {
        Label(session.issue, systemImage: "exclamationmark.triangle").foregroundStyle(.orange)
          .editrFont(.callout).textSelection(.enabled).padding(.horizontal, 20).padding(.bottom, 8)
      }
      Divider()
      footer.padding(16)
    }
    .frame(width: 720, height: 640)
    .task { await session.prepare(brain) }
    .onChange(of: dictation.text) {
      session.instruction = beforeSpeech.isEmpty ? dictation.text : beforeSpeech + " " + dictation.text
    }
    .alert(
      "Revert anyway?", isPresented: Binding(get: { confirmRevert != nil }, set: { if !$0 { confirmRevert = nil } }),
      presenting: confirmRevert
    ) { item in
      Button("Revert Anyway", role: .destructive) {
        Task { await session.revert(item.backup, force: true, brain) }
      }
      Button("Cancel", role: .cancel) {}
    } message: { item in
      Text(item.message)
    }
  }

  // MARK: Choosing notes and the instruction

  private var choosing: some View {
    HStack(alignment: .top, spacing: 0) {
      VStack(alignment: .leading, spacing: 8) {
        HStack {
          Text("Memories").editrFont(.headline)
          Spacer()
          Text("\(session.selected.count) chosen").editrFont(.caption).foregroundStyle(.secondary).monospacedDigit()
        }
        TextField("Filter", text: $filter).textFieldStyle(.roundedBorder)
        List {
          ForEach(kinds, id: \.self) { kind in
            let notes = visible.filter { $0.type == kind }
            if !notes.isEmpty {
              Section {
                ForEach(notes) { note in
                  Toggle(isOn: Binding(
                    get: { session.selected.contains(note.path) },
                    set: { if $0 { session.selected.insert(note.path) } else { session.selected.remove(note.path) } }
                  )) {
                    VStack(alignment: .leading, spacing: 1) {
                      Text(note.title).lineLimit(1)
                      Text(note.path).editrFont(.caption2).foregroundStyle(.secondary).lineLimit(1)
                    }
                  }.toggleStyle(.checkbox)
                }
              } header: {
                HStack {
                  Text(MemoryKind.name(kind))
                  Spacer()
                  Button(notes.allSatisfy { session.selected.contains($0.path) } ? "None" : "All") {
                    let all = notes.allSatisfy { session.selected.contains($0.path) }
                    for n in notes { if all { session.selected.remove(n.path) } else { session.selected.insert(n.path) } }
                  }.buttonStyle(.link).editrFont(.caption)
                }
              }
            }
          }
        }.listStyle(.inset)
      }.frame(width: 280).padding(16)
      Divider()
      VStack(alignment: .leading, spacing: 12) {
        Text("How should they be reorganized?").editrFont(.headline)
        ZStack(alignment: .topLeading) {
          TextEditor(text: $session.instruction).editrFont(.body).scrollContentBackground(.hidden)
            .padding(6)
          if session.instruction.isEmpty {
            Text("For example: Merge these into one note per person, with headings for work and family.")
              .foregroundStyle(.tertiary).padding(.horizontal, 11).padding(.vertical, 6).allowsHitTesting(false)
          }
        }
        .frame(minHeight: 110)
        .editrField()
        HStack {
          Button {
            if !dictation.listening { beforeSpeech = session.instruction }
            dictation.toggle()
          } label: {
            Label(dictation.listening ? "Stop Listening" : "Speak", systemImage: dictation.listening ? "mic.fill" : "mic")
          }
          .help(dictation.listening ? "Stop listening" : "Say how to reorganize. EditR listens until you press this again.")
          if !dictation.issue.isEmpty {
            Text(dictation.issue).editrFont(.caption).foregroundStyle(.orange)
          }
        }
        aiLine
        Text("The AI sees only the memories you choose. You'll see every change before anything is saved, and you can undo it for a day.")
          .editrFont(.caption).foregroundStyle(.secondary)
        if !session.backups.isEmpty { recent }
        Spacer(minLength: 0)
      }.padding(16)
    }
  }

  private var aiLine: some View {
    HStack(spacing: 8) {
      Text("Using").foregroundStyle(.secondary)
      if let choice = session.choice {
        WavRAvatar(name: choice.council ? "MixR" : choice.member.avatarName,
          onDevice: [.apple, .lmStudio].contains(choice.member.engine) && !choice.council, size: 20)
        Text(choice.name).fontWeight(.medium)
        if !choice.council && !choice.member.effort.isEmpty {
          Text("· \(choice.member.effort) effort").foregroundStyle(.secondary)
        }
      }
      Spacer()
      Button("More", systemImage: "slider.horizontal.3") { showMore.toggle() }
        .help("Choose which AI reorganizes, its model and effort, or the MixR council")
        .popover(isPresented: $showMore, arrowEdge: .bottom) {
          ReorganizeAIPicker(session: session, mixr: brain.mixr).frame(width: 340).editrCanvas()
        }
    }
  }

  private var recent: some View {
    VStack(alignment: .leading, spacing: 6) {
      Text("Recent reorganizations").editrFont(.subheadline, weight: .semibold)
      ForEach(session.backups) { backup in
        HStack(alignment: .firstTextBaseline) {
          VStack(alignment: .leading, spacing: 1) {
            Text(backup.prompt.isEmpty ? "\(backup.paths.count) notes" : backup.prompt).lineLimit(1)
            Text("\(backup.paths.count) notes · \(backup.ai) · \(Self.until(backup))")
              .editrFont(.caption).foregroundStyle(.secondary)
          }
          Spacer()
          revertButton(backup)
        }
      }
    }
  }
  private func revertButton(_ backup: ReorganizeBackup) -> some View {
    Button("Revert", systemImage: "arrow.uturn.backward") {
      Task {
        if let message = await session.revert(backup, brain) { confirmRevert = (backup, message) }
      }
    }.help("Put these notes back as they were before the AI reorganized them")
  }
  static func until(_ backup: ReorganizeBackup) -> String {
    guard let date = backup.expiryDate else { return "can be undone for a day" }
    return "undo until " + date.formatted(.relative(presentation: .named)).replacingOccurrences(of: "in ", with: "", options: .anchored)
      + " from now"
  }

  private var kinds: [String] { ["profile", "project", "knowledge", "journal"] + Set(brain.notes.map(\.type)).subtracting(["profile", "project", "knowledge", "journal"]).sorted() }
  private var visible: [NoteRow] {
    filter.isEmpty ? brain.notes : brain.notes.filter {
      $0.title.localizedCaseInsensitiveContains(filter) || $0.path.localizedCaseInsensitiveContains(filter)
    }
  }

  // MARK: Working, applied, footer

  private func working(_ since: Date) -> some View {
    VStack(spacing: 14) {
      MixRMark(active: true, reduced: reduced).frame(width: 36, height: 36)
      Text("\(session.choice?.name ?? "The AI") is reorganizing \(session.selected.count) \(session.selected.count == 1 ? "note" : "notes")…")
        .editrFont(.headline)
      TimelineView(.periodic(from: since, by: 1)) { context in
        let s = Int(context.date.timeIntervalSince(since))
        Text("\(s / 60):\(String(format: "%02d", s % 60))").monospacedDigit().foregroundStyle(.secondary)
      }
      if !session.progress.isEmpty {
        Text(session.progress).editrFont(.caption).foregroundStyle(.secondary).lineLimit(2)
      }
      Text("Nothing is changed yet. You'll see the result first.").editrFont(.caption).foregroundStyle(.secondary)
    }.frame(maxWidth: .infinity).padding(.top, 120)
  }

  private func applied(_ backup: ReorganizeBackup) -> some View {
    VStack(spacing: 12) {
      Image(systemName: "checkmark.circle.fill").font(.system(size: 44)).foregroundStyle(.green)
      Text("Reorganized \(backup.paths.count) \(backup.paths.count == 1 ? "note" : "notes")").editrFont(.title3, weight: .semibold)
      Text("Don't like it? Revert puts every note back as it was. You can \(Self.until(backup)); after that the backup is deleted, and earlier versions stay in History.")
        .multilineTextAlignment(.center).foregroundStyle(.secondary).frame(maxWidth: 460)
      revertButton(backup).editrButton()
    }.frame(maxWidth: .infinity).padding(.top, 110)
  }

  @ViewBuilder private var footer: some View {
    HStack {
      switch session.phase {
      case .choosing:
        Button("Close") { brain.sheet = nil }.keyboardShortcut(.cancelAction)
        Spacer()
        Button("Reorganize", systemImage: "wand.and.sparkles") {
          if dictation.listening { dictation.stop() }
          session.start(brain)
        }
        .editrButton(.primary).keyboardShortcut(.defaultAction)
        .disabled(session.selected.isEmpty || session.instruction.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
          || session.choice == nil)
        .help("Ask the AI for a reorganized version to check before saving")
      case .working:
        Button("Hide") { brain.sheet = nil }.help("Keep working in the background; open Reorganize again to see the result")
        Spacer()
        Button("Stop", role: .cancel) { session.cancel() }
      case .preview(let plan):
        Button("Discard") { session.phase = .choosing }.keyboardShortcut(.cancelAction)
          .help("Throw away the AI's version and change your instruction")
        Spacer()
        Button("Try Again") { session.start(brain) }.help("Ask the AI again with the same instruction")
        Button("Apply \(plan.changes.count) \(plan.changes.count == 1 ? "Change" : "Changes")", systemImage: "checkmark") {
          Task { await session.apply(plan, brain) }
        }
        .editrButton(.primary).keyboardShortcut(.defaultAction)
        .help("Save the reorganized notes. A backup lets you revert for a day.")
      case .applied(let backup):
        Button("Keep Changes") {
          Task { await session.keep(backup, brain) }
          session.phase = .choosing
          brain.sheet = nil
        }.help("Delete the backup now instead of in a day")
        Spacer()
        Button("Reorganize More") { session.phase = .choosing }
        Button("Done") {
          session.phase = .choosing
          brain.sheet = nil
        }.editrButton(.primary).keyboardShortcut(.defaultAction)
      }
    }
  }
}

/// The AI's proposed changes, each with what changes in it.
private struct ReorganizePreview: View {
  let plan: ReorganizePlan
  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 12) {
        if !plan.summary.isEmpty {
          Label(plan.summary, systemImage: "text.bubble").textSelection(.enabled)
        }
        if !plan.skipped.isEmpty {
          Label("Left alone because you didn't choose them: \(plan.skipped.joined(separator: ", "))", systemImage: "hand.raised")
            .editrFont(.caption).foregroundStyle(.orange)
        }
        ForEach(plan.changes) { change in ReorganizeChangeRow(change: change) }
      }.padding(20)
    }
  }
}

struct ReorganizeChangeRow: View {
  let change: ReorganizePlan.Change
  @State private var open = true
  var body: some View {
    DisclosureGroup(isExpanded: $open) {
      VStack(alignment: .leading, spacing: 0) {
        ForEach(Array(lines.enumerated()), id: \.offset) { _, line in
          Text(line.text.isEmpty ? " " : line.text)
            .editrMono(.caption)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 6)
            .background(line.kind == "+" ? Color.green.opacity(0.15) : line.kind == "-" ? Color.red.opacity(0.15) : .clear)
            .foregroundStyle(line.kind == " " ? .secondary : .primary)
        }
      }
      .textSelection(.enabled)
      .padding(.vertical, 6)
    } label: {
      HStack {
        Text(change.kind).editrFont(.caption, weight: .semibold)
          .padding(.horizontal, 6).padding(.vertical, 2)
          .background(color.opacity(0.18), in: Capsule()).foregroundStyle(color)
        Text(change.path).font(.callout.monospaced())
      }
    }
  }
  private var color: Color { change.kind == "New" ? .green : change.kind == "Deleted" ? .red : .blue }
  /// A line diff, with unchanged runs longer than six lines shortened.
  private var lines: [(kind: String, text: String)] {
    let old = (change.before ?? "").components(separatedBy: "\n")
    let new = (change.after ?? "").components(separatedBy: "\n")
    if change.before == nil { return new.map { ("+", $0) } }
    if change.after == nil { return old.map { ("-", $0) } }
    let diff = new.difference(from: old)
    var removed = Set<Int>(), inserted = Set<Int>()
    for c in diff {
      switch c {
      case .remove(let i, _, _): removed.insert(i)
      case .insert(let i, _, _): inserted.insert(i)
      }
    }
    var out: [(String, String)] = []
    var i = 0, j = 0
    while i < old.count || j < new.count {
      if i < old.count, removed.contains(i) {
        out.append(("-", old[i])); i += 1
      } else if j < new.count, inserted.contains(j) {
        out.append(("+", new[j])); j += 1
      } else {
        if j < new.count { out.append((" ", new[j])) }
        i += 1; j += 1
      }
    }
    // Shorten long unchanged runs.
    var result: [(kind: String, text: String)] = []
    var run: [(String, String)] = []
    func flush() {
      if run.count > 6 {
        result += run.prefix(2).map { ($0.0, $0.1) }
        result.append((" ", "  ⋯ \(run.count - 4) unchanged lines"))
        result += run.suffix(2).map { ($0.0, $0.1) }
      } else {
        result += run.map { ($0.0, $0.1) }
      }
      run = []
    }
    for line in out {
      if line.0 == " " { run.append(line) } else {
        flush()
        result.append((line.0, line.1))
      }
    }
    flush()
    return result
  }
}

/// Which AI reorganizes: one AI with its model and effort, or the MixR council.
/// Which AI does a job: one AI with its model and effort, or the MixR council. Shared by
/// Reorganize and DreamR; `recommended` is the job's default.
struct AIChoiceRows: View {
  @Binding var choice: ReorganizeChoice?
  @ObservedObject var mixr: MixRSession
  var recommended: ReorganizeChoice
  var job = "it sees only the memories you choose"
  var body: some View {
      Section {
        Picker("AI", selection: Binding(
          get: { choice?.council == true ? "council" : choice?.member.id ?? "" },
          set: { id in
            if id == "council" {
              choice = ReorganizeChoice(member: choice?.member ?? MixRMember(engine: .apple), council: true)
            } else if let m = options.first(where: { $0.id == id }) {
              choice = ReorganizeChoice(member: m)
            }
          }
        )) {
          ForEach(options) { m in Text(Self.label(m)).tag(m.id) }
          Divider()
          Text("MixR council").tag("council")
        }
        if let choice = choice, !choice.council {
          let member = choice.member
          if member.engine == .claude {
            Picker("Model", selection: binding(\.model)) {
              ForEach(MixRCatalog.claudeModels, id: \.0) { Text($0.1).tag($0.0) }
              Section("More Models") {
                ForEach(MixRCatalog.claudeOlderModels, id: \.0) { Text($0.1).tag($0.0) }
              }
            }
          } else if member.engine == .gemini {
            Picker("Model", selection: binding(\.model)) {
              Text("Default").tag("")
              ForEach(MixRCatalog.geminiModels, id: \.slug) { Text($0.name).tag($0.slug) }
            }
          } else if member.engine == .codex {
            Picker("Model", selection: binding(\.model)) {
              Text("Default").tag("")
              ForEach(MixRCatalog.codexModels, id: \.slug) { Text($0.name).tag($0.slug) }
              if !MixRCatalog.codexOlderModels.isEmpty {
                Section("More Models") {
                  ForEach(MixRCatalog.codexOlderModels, id: \.slug) { Text($0.name).tag($0.slug) }
                }
              }
              if !member.model.isEmpty && !(MixRCatalog.codexModels + MixRCatalog.codexOlderModels).contains(where: { $0.slug == member.model }) {
                Text(member.model).tag(member.model)
              }
            }
          }
          let efforts = MixRCatalog.efforts(for: member)
          if !efforts.isEmpty {
            Picker("Effort", selection: binding(\.effort)) {
              Text("Default").tag("")
              ForEach(efforts, id: \.self) { Text($0).tag($0) }
            }
          }
        }
      } footer: {
        Text(footer).editrFont(.caption)
      }
      Section {
        Button("Use the Recommended AI") { choice = recommended }
          .help("Use \(recommended.name)\(recommended.member.effort.isEmpty ? "" : " at \(recommended.member.effort) effort")")
      }
  }
  private var options: [MixRMember] {
    var list: [MixRMember] = []
    if mixr.tools.contains(where: { $0.kind == .claude }) {
      list.append(choice?.member.engine == .claude ? choice!.member : MixRMember(engine: .claude, model: "sonnet", effort: "medium"))
    }
    if mixr.tools.contains(where: { $0.kind == .codex }) {
      list.append(choice?.member.engine == .codex ? choice!.member
        : MixRMember(engine: .codex, model: MixRCatalog.codexDefaultModel(), effort: "medium"))
    }
    if mixr.tools.contains(where: { $0.kind == .gemini }) {
      list.append(choice?.member.engine == .gemini ? choice!.member
        : MixRMember(engine: .gemini, model: MixRCatalog.geminiModels.first?.slug ?? "", effort: "medium"))
    }
    list.append(MixRMember(engine: .apple))
    list += mixr.lmModels.map { MixRMember(engine: .lmStudio, model: $0) }
    return list
  }
  private static func label(_ m: MixRMember) -> String {
    switch m.engine {
    case .claude: "Claude"
    case .codex: "Codex (ChatGPT)"
    case .gemini: "Gemini (Antigravity)"
    case .apple: "Apple Intelligence (on this Mac)"
    case .lmStudio: "\(m.name) (LM Studio)"
    }
  }
  private var footer: String {
    if choice?.council == true {
      return "The members that are on in MixR work on it together, within MixR's effort budget. It takes longer and uses more."
    }
    switch choice?.member.engine {
    case .apple: return "Runs on this Mac and keeps your memories here. Its short memory suits small jobs."
    case .lmStudio: return "Runs in LM Studio on this Mac."
    default: return "EditR runs it with no tools and no access to your files; \(job)."
    }
  }
  private func binding(_ key: WritableKeyPath<MixRMember, String>) -> Binding<String> {
    Binding(
      get: { choice?.member[keyPath: key] ?? "" },
      set: { choice?.member[keyPath: key] = $0 })
  }
}

private struct ReorganizeAIPicker: View {
  @ObservedObject var session: ReorganizeSession
  @ObservedObject var mixr: MixRSession
  var body: some View {
    Form {
      AIChoiceRows(choice: $session.choice, mixr: mixr, recommended: ReorganizeSession.defaultChoice(mixr.tools))
    }
    .formStyle(.grouped)
    .fixedSize(horizontal: false, vertical: true)
  }
}
