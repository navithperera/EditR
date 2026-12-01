import SwiftUI

/// Settings › DreamR: how often to dream, with which AI, and the dreams so far.
struct DreamSettings: View {
  @EnvironmentObject var brain: Brain
  @ObservedObject var dreamr: DreamR
  @ObservedObject var mixr: MixRSession
  @ObservedObject var reorganize: ReorganizeSession
  @Environment(\.openWindow) private var openWindow
  var body: some View {
    Form {
      Section {
        HStack(alignment: .top, spacing: 12) {
          DreamMoon(active: dreamr.running).frame(width: 44, height: 44)
          Text("While you're away, an AI audits all of your memories and reorganizes them so AIs read them quickly and accurately: one fact per line under clear headings, duplicates merged, and nothing lost. It also tidies how memories are grouped and connected in the Memory Atlas. Nothing changes until you review the dream and apply it.")
            .editrFont(.callout).foregroundStyle(.secondary)
        }
        Picker("Dream", selection: $dreamr.frequency) {
          ForEach(DreamR.Frequency.allCases) { Text($0.title).tag($0) }
        }
      } footer: {
        Text(dreamr.frequency == .onDemand
          ? "Use Dream Now below whenever you like."
          : "Dreams start once your Mac has been idle for 15 minutes, while EditR is open or in the menu bar. You get a notification when one is ready.")
          .editrFont(.caption)
      }
      Section("Who dreams") {
        AIChoiceRows(
          choice: Binding(get: { dreamr.choice ?? DreamR.defaultChoice(mixr.tools) }, set: { dreamr.choice = $0 }),
          mixr: mixr, recommended: DreamR.defaultChoice(mixr.tools),
          job: "it sees your memories except private ones, which dreams leave untouched")
      }
      Section {
        status
      } header: {
        Text("Dreams")
      }
      let dreams = reorganize.backups.filter { $0.kind == "dream" }
      if !dreams.isEmpty {
        Section("Recent dreams") {
          ForEach(dreams) { backup in
            HStack {
              VStack(alignment: .leading, spacing: 2) {
                Text("\(backup.paths.count) notes · \(backup.ai)")
                Text("Undo until " + (backup.expiryDate?.formatted(date: .abbreviated, time: .shortened) ?? "a week from then"))
                  .editrFont(.caption).foregroundStyle(.secondary)
              }
              Spacer()
              Button("Revert", systemImage: "arrow.uturn.backward") {
                Task { _ = await reorganize.revert(backup, force: true, brain) }
              }.help("Put every note this dream changed back as it was")
            }
          }
        }
      }
    }
    .task {
      if mixr.tools.isEmpty { await mixr.load() }
      await reorganize.loadBackups(brain)
    }
  }

  @ViewBuilder private var status: some View {
    switch dreamr.phase {
    case .dreaming(let step, let done, let total, let since):
      HStack(spacing: 10) {
        ProgressView(value: Double(done), total: Double(max(total, 1))).frame(width: 120)
        VStack(alignment: .leading, spacing: 2) {
          Text(step).lineLimit(1)
          TimelineView(.periodic(from: since, by: 1)) { context in
            let s = Int(context.date.timeIntervalSince(since))
            Text("\(done) of \(max(total, 1)) · \(s / 60):\(String(format: "%02d", s % 60))")
              .editrFont(.caption).foregroundStyle(.secondary).monospacedDigit()
          }
        }
        Spacer()
        Button("Stop") { dreamr.stop() }
      }
    case .idle:
      if let dream = dreamr.dream {
        HStack {
          Label("A dream is ready: \(dream.plan.changes.count) changes from \(dream.ai)", systemImage: "moon.stars.fill")
          Spacer()
          Button("Review…") { review() }.editrButton(.primary)
        }
      } else {
        HStack {
          VStack(alignment: .leading, spacing: 2) {
            Text(dreamr.last.map { "Last dream " + $0.formatted(.relative(presentation: .named)) } ?? "No dreams yet")
            if let next = dreamr.nextDue {
              Text(next <= .now ? "Next dream: the next time your Mac is idle" : "Next dream " + next.formatted(.relative(presentation: .named)))
                .editrFont(.caption).foregroundStyle(.secondary)
            }
          }
          Spacer()
          Button("Dream Now", systemImage: "moon.stars") { dreamr.start(brain) }
            .editrButton(.primary).disabled(brain.vault == nil)
            .help("Audit and reorganize all of your memories now. You review the result before anything changes.")
        }
      }
    }
    if !dreamr.issue.isEmpty {
      Label(dreamr.issue, systemImage: "exclamationmark.triangle").foregroundStyle(.orange).editrFont(.caption)
    }
  }
  private func review() {
    openWindow(id: "main")
    brain.sheet = .dream
  }
}

/// A finished dream: what it would change, chosen change by change, before anything is saved.
struct DreamReviewSheet: View {
  @EnvironmentObject private var brain: Brain
  @ObservedObject var dreamr: DreamR
  @State private var chosen = Set<String>()
  @State private var done: String?
  @State private var applying = false
  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      HStack(spacing: 12) {
        DreamMoon(active: false).frame(width: 40, height: 40)
        VStack(alignment: .leading, spacing: 2) {
          Text("Review Dream").editrFont(.title2, weight: .semibold)
          if let dream = dreamr.dream {
            Text("\(dream.ai) · \(dream.created.formatted(date: .abbreviated, time: .shortened)) · \(dream.notes) memories read")
              .editrFont(.callout).foregroundStyle(.secondary)
          }
        }
      }.padding(20)
      Divider()
      if let done {
        VStack(spacing: 12) {
          Image(systemName: "checkmark.circle.fill").font(.system(size: 44)).foregroundStyle(.green)
          Text(done).multilineTextAlignment(.center).frame(maxWidth: 480)
        }.frame(maxWidth: .infinity, maxHeight: .infinity)
      } else if let dream = dreamr.dream {
        ScrollView {
          VStack(alignment: .leading, spacing: 14) {
            if !dream.plan.summary.isEmpty {
              Label(dream.plan.summary, systemImage: "moon.stars").textSelection(.enabled).editrCard(accented: true)
            }
            stats(dream.plan)
            if dream.privateSkipped > 0 {
              Label("\(dream.privateSkipped) private \(dream.privateSkipped == 1 ? "note was" : "notes were") left out and stay as they are.", systemImage: "lock")
                .editrFont(.caption).foregroundStyle(.secondary)
            }
            if !dream.failed.isEmpty {
              Label("Part of the vault wasn't finished (starting at \(dream.failed.joined(separator: ", "))). Those notes are unchanged.", systemImage: "exclamationmark.triangle")
                .editrFont(.caption).foregroundStyle(.orange)
            }
            HStack {
              Text("Changes").editrFont(.headline)
              Spacer()
              Button(chosen.count == dream.plan.changes.count ? "Choose None" : "Choose All") {
                chosen = chosen.count == dream.plan.changes.count ? [] : Set(dream.plan.changes.map(\.id))
              }.buttonStyle(.link)
            }
            ForEach(dream.plan.changes) { change in
              HStack(alignment: .top, spacing: 8) {
                Toggle("", isOn: Binding(
                  get: { chosen.contains(change.id) },
                  set: { if $0 { chosen.insert(change.id) } else { chosen.remove(change.id) } })
                ).toggleStyle(.checkbox).labelsHidden().padding(.top, 2)
                ReorganizeChangeRow(change: change)
              }
            }
          }.padding(20)
        }
        .onAppear { chosen = Set(dream.plan.changes.map(\.id)) }
      } else {
        ContentUnavailableView("No dream to review", systemImage: "moon.zzz",
          description: Text("Start one in Settings › DreamR.")).frame(maxHeight: .infinity)
      }
      if !dreamr.issue.isEmpty {
        Label(dreamr.issue, systemImage: "exclamationmark.triangle").foregroundStyle(.orange)
          .editrFont(.callout).padding(.horizontal, 20).padding(.bottom, 8)
      }
      Divider()
      HStack {
        if done == nil && dreamr.dream != nil {
          Button("Discard Dream", role: .destructive) {
            dreamr.discard()
            brain.sheet = nil
          }.help("Throw this dream away. Your memories stay as they are.")
          Spacer()
          Button("Later") { brain.sheet = nil }.keyboardShortcut(.cancelAction)
            .help("Keep this dream to review another time")
          Button("Apply \(chosen.count) \(chosen.count == 1 ? "Change" : "Changes")", systemImage: "checkmark") {
            applying = true
            Task {
              done = await dreamr.apply(chosen, brain)
              applying = false
            }
          }
          .editrButton(.primary).keyboardShortcut(.defaultAction)
          .disabled(chosen.isEmpty || applying)
          .help("Save the chosen changes. A backup lets you revert this dream for 7 days in Settings › DreamR.")
        } else {
          Spacer()
          Button("Done") { brain.sheet = nil }.editrButton(.primary).keyboardShortcut(.defaultAction)
        }
      }.padding(16)
    }
    .frame(width: 760, height: 660)
  }

  private func stats(_ plan: ReorganizePlan) -> some View {
    let changed = plan.changes.filter { $0.kind == "Changed" }.count
    let new = plan.changes.filter { $0.kind == "New" }.count
    let deleted = plan.changes.filter { $0.kind == "Deleted" }.count
    let mapped = plan.changes.filter { c in
      DreamR.frontmatter(c.before ?? "")["branch"] != DreamR.frontmatter(c.after ?? "")["branch"] && c.after != nil
    }.count
    return HStack(spacing: 10) {
      stat(changed, "rewritten", "pencil.line")
      stat(new, "new", "plus.circle")
      stat(deleted, "merged away", "arrow.triangle.merge")
      stat(mapped, "moved on the map", "map")
    }
  }
  private func stat(_ n: Int, _ label: String, _ symbol: String) -> some View {
    VStack(alignment: .leading, spacing: 4) {
      Image(systemName: symbol).foregroundStyle(.tint)
      Text("\(n)").editrFont(.title2, weight: .semibold).monospacedDigit()
      Text(label).editrFont(.caption).foregroundStyle(.secondary)
    }.frame(maxWidth: .infinity, alignment: .leading).editrCard(padding: 12)
  }
}

/// DreamR's mark: a crescent moon whose stars twinkle while it dreams.
struct DreamMoon: View {
  let active: Bool
  @Environment(\.theme) private var theme
  @Environment(\.accessibilityReduceMotion) private var reduced
  var body: some View {
    ZStack {
      Image(systemName: "moon.fill").resizable().scaledToFit().foregroundStyle(theme.primary)
        .rotationEffect(.degrees(-18))
        .padding(4)
      Image(systemName: "sparkle").font(.system(size: 9)).foregroundStyle(theme.tertiary)
        .offset(x: 13, y: -12)
        .symbolEffect(.pulse, options: .repeating, isActive: active && !reduced)
      Image(systemName: "sparkle").font(.system(size: 6)).foregroundStyle(theme.tertiary)
        .offset(x: 16, y: 3)
        .symbolEffect(.pulse, options: .repeating.speed(0.7), isActive: active && !reduced)
    }
    .accessibilityHidden(true)
  }
}
