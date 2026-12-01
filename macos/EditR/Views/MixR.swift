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
  @ObservedObject var conversation: MixRConversation
  var body: some View {
    HStack(alignment: .top, spacing: 10) {
      MixRMark(active: true, reduced: false).frame(width: 28, height: 28)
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

/// The effort budget: one slider from Quick to Thorough. Each band clicks into place with a
/// detent you can feel on a trackpad, and reaching Thorough sets off a small burst of sparks
/// and a light that keeps sweeping the bar while it stays at full effort.
struct EffortSlider: View {
  @Binding var budget: MixRBudget
  let reduced: Bool
  @Environment(\.theme) private var theme
  @State private var dragging = false
  /// The detent that just clicked, for its pop.
  @State private var popped: Int?
  /// When the slider last reached Thorough, for the spark burst.
  @State private var burst: Date?
  static let detents: [Double] = [0.2, 0.45, 0.7, 0.9]
  static func band(_ level: Double) -> Int { detents.filter { level >= $0 }.count }
  private var maxed: Bool { budget.mode == .simple && budget.level >= 0.9 }
  private var symbol: String {
    switch budget.level {
    case ..<0.2: "hare.fill"
    case ..<0.45: "bolt.fill"
    case ..<0.7: "scalemass.fill"
    case ..<0.9: "brain.head.profile"
    default: "sparkles"
    }
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      HStack(spacing: 6) {
        Image(systemName: budget.mode == .simple ? symbol : "slider.horizontal.3")
          .contentTransition(.symbolEffect(.replace))
          .symbolEffect(.bounce, value: reduced || theme.style == .folio ? 0 : Self.band(budget.level))
          .foregroundStyle(theme.primary)
        Text(budget.mode == .simple ? budget.levelName : "Custom: \(budget.mode.title)")
          .fontWeight(.medium).contentTransition(.interpolate)
        if maxed {
          Text("Full effort").editrEyebrow()
            .transition(.scale(scale: 0.6).combined(with: .opacity))
        }
        Spacer()
        Text(budget.summary).editrFont(.caption).foregroundStyle(.secondary).monospacedDigit()
          .contentTransition(.numericText())
      }
      GeometryReader { geo in
        let width = geo.size.width
        let x = width * budget.level
        ZStack(alignment: .leading) {
          Capsule().fill(theme.isNative ? AnyShapeStyle(.quaternary) : AnyShapeStyle(theme.secondaryContainer))
            .frame(height: theme.style == .bloom ? 12 : 6)
          Capsule().fill(theme.primary)
            .frame(width: max(theme.style == .bloom ? 12 : 6, x), height: theme.style == .bloom ? 12 : 6)
            .overlay { if maxed && !reduced && theme.style != .folio { Sheen() } }
            .clipShape(Capsule())
          ForEach(Array(Self.detents.enumerated()), id: \.offset) { index, detent in
            Circle()
              .fill(budget.level >= detent ? theme.onPrimary.opacity(0.85) : theme.secondaryText.opacity(0.45))
              .frame(width: 4, height: 4)
              .scaleEffect(popped == index ? 2.2 : 1)
              .offset(x: width * detent - 2)
          }
          thumb
            .offset(x: x - thumbWidth / 2)
          if let burst, !reduced {
            Sparks(start: burst, colors: theme.isNative ? [theme.primary, .yellow, .orange] : [theme.primary, theme.tertiary, theme.positive])
              .frame(width: 120, height: 120)
              .offset(x: x - 60)
              .allowsHitTesting(false)
          }
        }
        .frame(height: 26)
        .contentShape(Rectangle())
        .gesture(
          DragGesture(minimumDistance: 0)
            .onChanged { value in
              dragging = true
              budget.mode = .simple
              budget.level = min(1, max(0, value.location.x / max(width, 1)))
            }
            .onEnded { _ in dragging = false })
      }
      .frame(height: 26)
      .opacity(budget.mode == .simple ? 1 : 0.45)
      HStack {
        Text("Quick")
        Spacer()
        Text("Balanced")
        Spacer()
        Text("Thorough").foregroundStyle(maxed ? theme.primary : theme.secondaryText)
      }.editrFont(.caption2).foregroundStyle(.secondary)
    }
    .onChange(of: Self.band(budget.level)) { old, new in
      NSHapticFeedbackManager.defaultPerformer.perform(.alignment, performanceTime: .now)
      let index = max(old, new) - 1
      guard index >= 0, !reduced else { return }
      withAnimation(theme.style == .folio ? .easeOut(duration: 0.16) : .spring(response: 0.18, dampingFraction: 0.45)) { popped = index }
      Task {
        try? await Task.sleep(for: .milliseconds(180))
        withAnimation(.easeOut(duration: 0.2)) { if popped == index { popped = nil } }
      }
      if new == Self.detents.count, old < new { burst = .now }
    }
    .animation(reduced ? nil : theme.style == .folio ? .easeOut(duration: 0.16) : .spring(response: 0.32, dampingFraction: 0.68), value: budget.level)
    .animation(reduced ? nil : .spring(response: 0.3, dampingFraction: 0.7), value: dragging)
    .animation(reduced ? nil : .spring(response: 0.35, dampingFraction: 0.6), value: maxed)
    .help("How much effort the council may spend: more rounds, time and usage give better answers")
    .accessibilityElement(children: .ignore)
    .accessibilityLabel("Effort")
    .accessibilityValue("\(budget.levelName), \(budget.summary)")
    .accessibilityAdjustableAction { direction in
      budget.mode = .simple
      budget.level = min(1, max(0, budget.level + (direction == .increment ? 0.1 : -0.1)))
    }
  }

  private var thumbWidth: CGFloat {
    switch theme.style {
    case .native: dragging ? 24 : 20
    case .folio: 14
    case .bloom: dragging ? 3 : 5
    }
  }
  /// Native: Apple's white knob. Folio: an ink dot. Bloom: Material's slim handle, which
  /// narrows while held.
  @ViewBuilder private var thumb: some View {
    switch theme.style {
    case .native:
      Circle().fill(.white)
        .frame(width: thumbWidth, height: thumbWidth)
        .shadow(color: .black.opacity(0.22), radius: dragging ? 4 : 2, y: 1)
        .overlay {
          if maxed && !reduced {
            Circle().strokeBorder(theme.primary, lineWidth: 2)
              .phaseAnimator([false, true]) { ring, on in ring.scaleEffect(on ? 1.5 : 1).opacity(on ? 0 : 0.8) }
                animation: { _ in .easeOut(duration: 1.4) }
          }
        }
    case .folio:
      Circle().fill(theme.text)
        .frame(width: 14, height: 14)
        .overlay(Circle().strokeBorder(theme.canvas, lineWidth: 2))
        .scaleEffect(dragging ? 1.15 : 1)
    case .bloom:
      Capsule().fill(theme.primary)
        .frame(width: thumbWidth, height: 26)
        .overlay {
          if maxed && !reduced {
            Capsule().fill(theme.primary.opacity(0.25))
              .frame(width: 22, height: 34)
              .phaseAnimator([false, true]) { glow, on in glow.scaleEffect(on ? 1.25 : 0.9).opacity(on ? 0.2 : 0.5) }
                animation: { _ in .spring(response: 0.9, dampingFraction: 0.5) }
          }
        }
    }
  }
}

/// A soft light that sweeps along the filled bar while effort is at its highest.
private struct Sheen: View {
  var body: some View {
    TimelineView(.animation(minimumInterval: 1 / 30)) { context in
      let t = context.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 2.2) / 2.2
      GeometryReader { geo in
        Rectangle()
          .fill(.white.opacity(0.45))
          .frame(width: 18)
          .blur(radius: 6)
          .offset(x: -24 + (geo.size.width + 48) * t)
      }
    }
    .allowsHitTesting(false)
  }
}

/// Twelve sparks that fly out from the thumb once, when the slider reaches Thorough.
private struct Sparks: View {
  let start: Date
  let colors: [Color]
  var body: some View {
    TimelineView(.animation(minimumInterval: 1 / 60)) { context in
      let elapsed = context.date.timeIntervalSince(start)
      Canvas { ctx, size in
        guard elapsed < 0.9 else { return }
        let progress = elapsed / 0.9
        let ease = 1 - pow(1 - progress, 3)
        let center = CGPoint(x: size.width / 2, y: size.height / 2)
        for i in 0..<12 {
          let angle = Double(i) / 12 * 2 * .pi + Double(i % 3) * 0.21
          let distance = (22 + Double(i % 4) * 7) * ease
          let p = CGPoint(x: center.x + cos(angle) * distance, y: center.y + sin(angle) * distance)
          let r = (i % 2 == 0 ? 3.2 : 2.2) * (1 - progress * 0.6)
          var star = Path()
          // A four-pointed spark.
          for k in 0..<8 {
            let a = Double(k) * .pi / 4
            let len = k % 2 == 0 ? r * 1.8 : r * 0.55
            let q = CGPoint(x: p.x + cos(a) * len, y: p.y + sin(a) * len)
            if k == 0 { star.move(to: q) } else { star.addLine(to: q) }
          }
          star.closeSubpath()
          ctx.opacity = 1 - progress
          ctx.fill(star, with: .color(colors[i % colors.count]))
        }
      }
    }
  }
}

/// More budget and leadership choices.
struct MixRMore: View {
  @Binding var budget: MixRBudget
  @Binding var leadership: MixRLeadership
  var body: some View {
    Form {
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
          Slider(value: $budget.minutes, in: 1...30, step: 1) { Text("Time limit") }
          Text("Up to \(Int(budget.minutes)) minutes, then the lead wraps up.").editrFont(.caption).foregroundStyle(.secondary)
        case .usage:
          Slider(
            value: Binding(get: { log10(Double(budget.tokens)) }, set: { budget.tokens = Int(pow(10, $0) / 1000) * 1000 }),
            in: 4...6.3) { Text("Usage") }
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
          "New chats start with the AIs that are on, in this order: in Council mode the first leads. DreamR and Reorganize's council use this list too. Drag to reorder, strongest first; EditR starts from a general ranking. Seats sets how many copies of an AI take part, each with its own model and effort. EditR runs each AI itself, with no access to your files"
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
      Menu("Model: " + (MixRCatalog.claudeModels.first { $0.0 == member.model }?.1 ?? member.model)) {
        ForEach(MixRCatalog.claudeModels, id: \.0) { m in Button(m.1) { member.model = m.0 } }
      }.menuStyle(.borderlessButton).fixedSize().editrFont(.caption).help("Which Claude model takes part")
    case .codex:
      Menu("Model: " + (member.model.isEmpty ? "Default" : MixRCatalog.codexName(member.model))) {
        Button("Default") { member.model = "" }
        ForEach(MixRCatalog.codexModels, id: \.slug) { m in Button(m.name) { member.model = m.slug } }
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
