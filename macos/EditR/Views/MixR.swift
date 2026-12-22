import SwiftUI

/// MixR's mark: overlapping circles, one per voice, that drift together while the council works.
struct MixRMark: View {
  let active: Bool
  let reduced: Bool
  @Environment(\.theme) private var theme
  var body: some View {
    TimelineView(.animation(minimumInterval: 1 / 30, paused: !active || reduced)) { context in
      let t = context.date.timeIntervalSinceReferenceDate
      Canvas { ctx, size in
        let r = size.width * 0.27
        let colors: [Color] = [theme.primary, theme.tertiary, theme.positive]
        for (i, color) in colors.enumerated() {
          let angle = Double(i) * 2 * .pi / 3 + (active && !reduced ? t * 0.9 : 0)
          let spread = size.width * (active && !reduced ? 0.12 + 0.04 * sin(t * 2) : 0.14)
          let center = CGPoint(x: size.width / 2 + cos(angle) * spread, y: size.height / 2 + sin(angle) * spread)
          ctx.blendMode = .plusLighter
          ctx.fill(Path(ellipseIn: CGRect(x: center.x - r, y: center.y - r, width: r * 2, height: r * 2)), with: .color(color.opacity(0.75)))
        }
      }
    }
    .accessibilityHidden(true)
  }
}

/// How the council reached one of its answers in a chat: who led, how long it took, and every
/// step, folded away until asked for.
struct CouncilWork: View {
  let outcome: MixROutcome
  @State private var showWork = false
  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      Text(Self.summary(outcome)).editrFont(.caption).foregroundStyle(.secondary)
      DisclosureGroup("How the council worked", isExpanded: $showWork) {
        VStack(alignment: .leading, spacing: 10) {
          ForEach(outcome.events) { event in MixREventRow(event: event) }
        }.padding(.top, 6)
      }.editrFont(.caption)
    }
  }
  static func summary(_ o: MixROutcome) -> String {
    let leads = o.leaders.count > 1 ? "Led by " + o.leaders.joined(separator: " → ") : "Led by \(o.leaders.first ?? "MixR")"
    let why = ["consensus": "everyone agreed", "rounds": "round limit", "time": "time limit", "usage": "usage limit",
      "one member": "one member"][o.stoppedBy] ?? o.stoppedBy
    return "\(leads) · \(o.rounds) \(o.rounds == 1 ? "round" : "rounds") · finished: \(why) · about \(max(1, o.tokens / 1000))k tokens"
  }
}

struct MixREventRow: View {
  let event: MixREvent
  @State private var expanded = false
  var body: some View {
    VStack(alignment: .leading, spacing: 3) {
      HStack(spacing: 6) {
        if event.role == .leader { Image(systemName: "crown.fill").foregroundStyle(.yellow) }
        Text(event.role == .system ? "Council" : event.speaker).fontWeight(.semibold)
        Text("round \(event.round)").foregroundStyle(.secondary)
      }
      Text(event.text).lineLimit(expanded ? nil : 4).foregroundStyle(event.role == .system ? .secondary : .primary)
        .textSelection(.enabled)
        .onTapGesture { expanded.toggle() }
    }.editrFont(.caption)
  }
}

/// The council at work on the current question.
struct MixRWorking: View {
  @Environment(\.accessibilityReduceMotion) private var reduced
  @ObservedObject var conversation: MixRConversation
  var body: some View {
    HStack(alignment: .top, spacing: 10) {
      MixRMark(active: true, reduced: reduced).frame(width: 28, height: 28)
      VStack(alignment: .leading, spacing: 8) {
        TimelineView(.periodic(from: .now, by: 1)) { context in
          let seconds = Int(context.date.timeIntervalSince(conversation.started ?? context.date))
          Text("Working it out · \(seconds / 60):\(String(format: "%02d", seconds % 60)) · \(conversation.setup.budget.summary)")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
        ForEach(conversation.live.suffix(3)) { event in MixREventRow(event: event) }
      }
      Spacer()
    }
    .editrCard(padding: 12)
  }
}

/// Keep the continuous budget and band feedback, with native keyboard and VoiceOver controls.
struct EffortSlider: View {
  @Binding var budget: MixRBudget
  /// The council is working, so Retro's meter pulses.
  var working = false
  var body: some View {
    VStack(alignment: .leading, spacing: 3) {
      HStack {
        Text(budget.mode == .simple ? budget.levelName : "Custom · \(budget.mode.title)")
          .editrFont(.callout, weight: .medium)
        Spacer()
        Text(budget.summary).editrFont(.caption).foregroundStyle(.secondary).monospacedDigit()
      }
      HStack(spacing: 8) {
        // Drawn in the window's style, as Solo's slider is.
        StyledSlider(
          value: Binding(get: { budget.level }, set: {
            budget.mode = .simple
            budget.level = $0
          }), range: 0...1, label: "Council effort", valueLabel: "\(budget.levelName), \(budget.summary)",
          low: .init(title: "Quick"), high: .init(title: "Thorough"), active: working)
      }
      .help("More effort allows more rounds, time and usage")
      .onChange(of: budget.levelName) {
        NSHapticFeedbackManager.defaultPerformer.perform(.alignment, performanceTime: .now)
      }
    }
  }
}

/// More budget and leadership choices.
struct MixRMore: View {
  @Binding var budget: MixRBudget
  @Binding var leadership: MixRLeadership
  @ObservedObject var conversation: MixRConversation
  @ObservedObject var room: WavRRoom
  var body: some View {
    Form {
      Section {
        Toggle("Debate", isOn: $conversation.debating)
        if conversation.debating {
          Picker("Rounds", selection: $conversation.debateRounds) {
            Text("2").tag(2)
            Text("3").tag(3)
          }.pickerStyle(.segmented)
          Picker("Judge", selection: $conversation.judge) {
            Text("First available AI").tag("")
            ForEach(room.members) { member in Text(member.name).tag(member.name) }
          }
          Text("Each AI answers independently first. The judge explains where they disagree. Budget limits still apply.")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
      }.disabled(conversation.running)
      Section {
        Picker("Budget by", selection: $budget.mode) {
          ForEach(MixRBudget.Mode.allCases, id: \.self) { Text($0.title).tag($0) }
        }.pickerStyle(.segmented)
        switch budget.mode {
        case .simple:
          Text("The slider sets rounds, time and usage together.").editrFont(.caption).foregroundStyle(.secondary)
        case .rounds:
          Stepper("\(budget.rounds) \(budget.rounds == 1 ? "round" : "rounds") of discussion", value: $budget.rounds, in: 1...12)
          Text("Each round: the lead drafts, then every member checks it.").editrFont(.caption).foregroundStyle(.secondary)
        case .time:
          StyledSlider(
            value: $budget.minutes, range: 1...30, step: 1, purpose: .amount, label: "Time limit",
            valueLabel: "\(Int(budget.minutes)) minutes")
          Text("Up to \(Int(budget.minutes)) minutes, then the lead wraps up.").editrFont(.caption).foregroundStyle(.secondary)
        case .usage:
          StyledSlider(
            value: Binding(get: { log10(Double(budget.tokens)) }, set: { budget.tokens = Int(pow(10, $0) / 1000) * 1000 }),
            range: 4...6.3, purpose: .amount, label: "Usage", valueLabel: "About \(budget.tokens / 1000)k tokens")
          Text("About \(budget.tokens / 1000)k tokens across all members, estimated from the text sent and received. AI apps don't report exact usage.")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
      } header: {
        Text("Effort budget")
      }
      Section {
        Stepper("Cooldown: \(leadership.cooldown) \(leadership.cooldown == 1 ? "round" : "rounds")", value: $leadership.cooldown, in: 0...6)
        Text("Rounds that must pass after a change of lead before the next. Lower settles faster and costs less, but a weak lead may linger or a good one may be swapped too soon.")
          .editrFont(.caption).foregroundStyle(.secondary)
        Stepper("Inertia: \(leadership.inertia) \(leadership.inertia == 1 ? "review" : "reviews") in a row", value: $leadership.inertia, in: 1...4)
        Text("How many reviews in a row most members must call for a new lead before it changes.")
          .editrFont(.caption).foregroundStyle(.secondary)
      } header: {
        Text("Leadership")
      }
    }
    .formStyle(.grouped)
    .fixedSize(horizontal: false, vertical: true)
  }
}

/// The AIs EditR runs, in leader order, with each one's model, effort, web search and seats.
struct MixRMembers: View {
  @ObservedObject var session: MixRSession
  var body: some View {
    List {
      Section {
        ForEach($session.roster) { $member in
          MixRMemberRow(member: $member, leads: session.roster.first(where: \.enabled)?.id == member.id,
            lmModels: session.lmModels,
            seats: Binding(get: { session.seatCount(member) }, set: { session.setSeats(member, $0) }),
            duplicate: { session.duplicate(member) },
            remove: member.copy == nil ? nil : { session.remove(member) })
        }
        .onMove { session.roster.move(fromOffsets: $0, toOffset: $1) }
        let missing = session.lmModels.filter { m in !session.roster.contains { $0.engine == .lmStudio && $0.model == m } }
        if !missing.isEmpty {
          Menu("Add an LM Studio model", systemImage: "plus.circle") {
            ForEach(missing, id: \.self) { model in
              Button(model) { session.roster.append(MixRMember(engine: .lmStudio, model: model)) }
            }
          }
        }
      } header: {
        Text("Your AIs")
      } footer: {
        Text(
          "New chats start with the AIs that are on, in this order: in Council mode the first leads. Dream and Reorganize's council use this list too. Drag to reorder, strongest first; EditR starts from a general ranking. Seats sets how many copies of an AI take part, each with its own model and effort. EditR runs each AI itself, with no access to your files"
            + (session.tools.isEmpty ? ". Install Claude Code, Codex or Antigravity to add them." : ".")
        ).editrFont(.caption)
      }
    }
  }
}

private struct MixRMemberRow: View {
  @Binding var member: MixRMember
  let leads: Bool
  let lmModels: [String]
  /// How many seats this AI has, copies included.
  @Binding var seats: Int
  let duplicate: () -> Void
  /// nil for an AI's first seat, which can be turned off but not removed.
  let remove: (() -> Void)?
  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      HStack(spacing: 8) {
        Toggle("", isOn: $member.enabled).labelsHidden().toggleStyle(.switch).controlSize(.mini)
          .help(member.enabled ? "Take \(member.name) out of the council" : "Add \(member.name) to the council")
        WavRAvatar(name: member.avatarName, onDevice: member.engine == .apple || member.engine == .lmStudio, size: 22)
        Text(member.name).editrFont(.headline).lineLimit(1).truncationMode(.middle)
        if member.engine == .claude || member.engine == .codex || member.engine == .gemini {
          PermissionBadge(center: Brain.shared.permissions, name: member.engine == .codex ? "Codex" : member.engine == .gemini ? "Gemini" : member.baseName)
        }
        if leads {
          Image(systemName: "crown.fill").foregroundStyle(.yellow).help("Leads first")
        }
        Spacer(minLength: 0)
        if let remove {
          Button("Remove", systemImage: "minus.circle", action: remove)
            .labelStyle(.iconOnly).buttonStyle(.borderless)
            .help("Remove \(member.name) from the council")
        }
      }
      .contextMenu {
        Button("Add Another", action: duplicate)
        if let remove { Button("Remove", role: .destructive, action: remove) }
      }
      // One control per line, so they fit beside a chat.
      VStack(alignment: .leading, spacing: 2) {
        if member.engine != .apple { modelMenu }
        SeatControls(name: member.name, effort: $member.effort, efforts: MixRCatalog.efforts(for: member),
          search: member.canSearch ? Binding(get: { member.searches }, set: { member.search = $0 }) : nil)
        if member.copy == nil {
          HStack(spacing: 6) {
            Text("Seats").foregroundStyle(.secondary)
            CountControl(title: member.baseName, value: $seats, range: 1...MixRSession.maxSeats)
          }
          .editrFont(.caption)
          .help("How many copies of \(member.baseName) take part. Each copy has its own model and effort.")
        }
      }.padding(.leading, 34)
    }
    .opacity(member.enabled ? 1 : 0.55)
    .padding(.vertical, 3)
  }
  @ViewBuilder private var modelMenu: some View {
    switch member.engine {
    case .claude:
      Menu("Model: " + WavRModels.name(.claude, member.model)) {
        ModelButtons(kind: .claude) { member.model = $0 }
      }.menuStyle(.borderlessButton).fixedSize().editrFont(.caption).help("Which Claude model takes part")
    case .codex:
      Menu("Model: " + (member.model.isEmpty ? "Default" : MixRCatalog.codexName(member.model))) {
        ModelButtons(kind: .codex) { member.model = $0 }
      }.menuStyle(.borderlessButton).fixedSize().editrFont(.caption).help("Which ChatGPT model Codex uses")
    case .gemini:
      Menu("Model: " + (member.model.isEmpty ? "Default" : MixRCatalog.geminiName(member.model))) {
        Button("Default") { member.model = "" }
        ForEach(MixRCatalog.geminiModels, id: \.slug) { m in Button(m.name) { member.model = m.slug } }
      }.menuStyle(.borderlessButton).fixedSize().editrFont(.caption).help("Which Gemini model Antigravity uses")
    case .lmStudio:
      Menu("Model: " + member.name) {
        ForEach(lmModels, id: \.self) { m in Button(m) { member.model = m } }
      }.menuStyle(.borderlessButton).fixedSize().editrFont(.caption)
    case .apple:
      EmptyView()
    }
  }
}

/// An AI's effort and web search, shared by MixR's members and the AIs EditR runs in a WavR chat.
/// Side by side when they fit, else one under the other.
struct SeatControls: View {
  let name: String
  @Binding var effort: String
  /// The AI's effort levels, lowest first; empty when it has none to choose.
  let efforts: [String]
  /// nil when the AI can't search the web.
  let search: Binding<Bool>?
  var body: some View {
    ViewThatFits(in: .horizontal) {
      HStack(spacing: 8) { effortMenu; searchToggle }
      VStack(alignment: .leading, spacing: 2) { effortMenu; searchToggle }
    }
  }
  @ViewBuilder private var effortMenu: some View {
    if !efforts.isEmpty {
      Menu("Effort: " + (effort.isEmpty ? "default" : effort)) {
        Picker("Effort", selection: $effort) {
          Text("Default").tag("")
          ForEach(efforts, id: \.self) { Text($0).tag($0) }
        }.pickerStyle(.inline).labelsHidden()
      }
      .menuStyle(.borderlessButton).fixedSize().editrFont(.caption)
      .help("How hard \(name) thinks. Higher is slower and uses more of your plan.")
    }
  }
  @ViewBuilder private var searchToggle: some View {
    if let search {
      Toggle(isOn: search) {
        Label("Web search", systemImage: "globe")
      }
      .toggleStyle(.button).buttonStyle(.borderless).controlSize(.small).editrFont(.caption)
      .help(search.wrappedValue
        ? "\(name) can search the web and link its sources. Your searches go to its provider."
        : "Let \(name) search the web and link its sources")
    }
  }
}

/// A count with − before it and + after it, such as how many of an AI take part.
struct CountControl: View {
  let title: String
  @Binding var value: Int
  let range: ClosedRange<Int>
  var body: some View {
    HStack(spacing: 6) {
      Button("Fewer \(title)", systemImage: "minus.circle") { value = max(range.lowerBound, value - 1) }
        .labelStyle(.iconOnly).buttonStyle(.borderless)
        .disabled(value <= range.lowerBound)
      Text("\(value)").monospacedDigit().frame(minWidth: 16)
      Button("More \(title)", systemImage: "plus.circle") { value = min(range.upperBound, value + 1) }
        .labelStyle(.iconOnly).buttonStyle(.borderless)
        .disabled(value >= range.upperBound)
    }
    .accessibilityElement(children: .contain)
    .accessibilityLabel(title)
    .accessibilityValue("\(value)")
  }
}
