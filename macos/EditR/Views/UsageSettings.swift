import SwiftUI

/// Settings › Usage: each AI EditR runs, the plan it's on, and how much of the plan's 5-hour
/// and weekly limits is used, as the AI last reported it.
struct UsageSettings: View {
  @ObservedObject private var limits = UsageLimits.shared
  @State private var tools: [AICommand.Tool]?
  @State private var checking: Set<AICommand.Kind> = []
  @State private var issue: [AICommand.Kind: String] = [:]

  var body: some View {
    Form {
      if let tools {
        if tools.isEmpty {
          Section {
            Text("No AI that EditR runs is on this Mac yet. Install Claude Code, Codex or Antigravity, then come back.")
              .foregroundStyle(.secondary)
          }
        }
        ForEach(tools, id: \.kind) { tool in section(tool) }
      } else {
        Section { ProgressView("Looking for your AIs…") }
      }
      Section {
      } footer: {
        Text("Plans with limits count your use over five hours and over a week, wherever you use them. Codex and Antigravity are asked each time this page opens and after they answer, which uses none of your limit. Claude Code reports its use each time it answers in EditR. Nothing here is sent anywhere.")
      }
    }
    .task {
      let found = await Task.detached { AICommand.installed() }.value
      tools = found
      await withTaskGroup(of: Void.self) { group in
        for tool in found where tool.kind != .claude { group.addTask { await limits.refresh(tool) } }
      }
    }
  }

  @ViewBuilder private func section(_ tool: AICommand.Tool) -> some View {
    let plan = limits.plan(tool.kind)
    let reported = limits.readings[tool.kind]?.plan
    Section {
      Picker(selection: Binding(get: { plan }, set: { limits.setPlan($0, for: tool.kind) })) {
        ForEach(UsageLimits.Plan.choices(tool.kind)) { Text($0.title).tag($0) }
      } label: {
        Text("Plan")
        if let reported, reported == plan { Text("As \(tool.name) reports it") }
      }
      if plan == .apiKey {
        Text("API keys are billed for what you use, with no 5-hour or weekly limits.")
          .editrFont(.callout).foregroundStyle(.secondary)
      } else if let reading = limits.readings[tool.kind] {
        if let window = reading.fiveHour { meter("5-hour limit", window) }
        if let window = reading.weekly { meter("Weekly limit", window) }
        ForEach(reading.others.keys.sorted(), id: \.self) { name in meter(name, reading.others[name]!) }
        if tool.kind == .gemini && reading.fiveHour == nil {
          Text("Antigravity counts a weekly limit only, shared by its models.").editrFont(.caption).foregroundStyle(.secondary)
        }
        Text("Last reported \(reading.seen, format: .relative(presentation: .named)).")
          .editrFont(.caption).foregroundStyle(.secondary)
      } else {
        Text(tool.kind == .claude
          ? "Nothing reported yet. Claude Code reports its use the next time it answers in a chat, or check now."
          : "Nothing reported yet. Try Refresh, and make sure \(tool.name) is signed in.")
          .editrFont(.callout).foregroundStyle(.secondary)
      }
      if plan != .apiKey {
        HStack {
          if tool.kind == .claude {
            Button(checking.contains(.claude) ? "Checking…" : "Check Now") { Task { await check(tool) } }
              .help("Asks Claude Code's smallest model to say “ok”, which uses a sliver of your limit, to read the latest figures.")
          } else {
            Button(checking.contains(tool.kind) ? "Refreshing…" : "Refresh") {
              Task {
                checking.insert(tool.kind)
                await limits.refresh(tool)
                checking.remove(tool.kind)
              }
            }.help("Asks \(tool.name) for its limits. This runs no model and uses none of your limit.")
          }
          if let issue = issue[tool.kind], !issue.isEmpty { Text(issue).editrFont(.caption).foregroundStyle(.orange) }
        }.disabled(checking.contains(tool.kind))
      }
    } header: {
      Text(tool.name)
    }
  }

  private func meter(_ title: String, _ window: UsageLimits.Window) -> some View {
    VStack(alignment: .leading, spacing: 6) {
      HStack {
        Text(title)
        Spacer()
        Text(window.used, format: .percent.precision(.fractionLength(0))).monospacedDigit()
          .foregroundStyle(window.used >= 0.9 ? .orange : .secondary)
      }
      UsageBar(used: window.used)
      if let resets = window.resets {
        Text(resets > .now ? "Resets \(resets, format: .relative(presentation: .named))" : "Has reset since")
          .editrFont(.caption).foregroundStyle(.secondary)
      }
    }
    .accessibilityElement(children: .combine)
  }

  private func check(_ tool: AICommand.Tool) async {
    checking.insert(.claude)
    issue[.claude] = nil
    defer { checking.remove(.claude) }
    let folder = FileManager.default.temporaryDirectory
    do {
      let output = try await AICommand.run(
        tool.url,
        ["-p", "--tools", "", "--no-session-persistence", "--model", "haiku", "--output-format", "stream-json", "--verbose",
         "--", "Reply with just: ok"],
        in: folder, seconds: 60)
      ClaudeVersions.learn(from: output)
      if let reading = UsageLimits.claudeReading(output) {
        limits.record(reading, for: .claude)
      } else {
        issue[.claude] = "Claude Code didn't report its limits. An API key has none."
      }
    } catch {
      issue[.claude] = error.localizedDescription
    }
  }
}

/// How much of a limit is used, drawn as the window's style draws its sliders, but still.
/// Native is the system's bar. Retro is a tray of whole cells, each lit in its place on a ramp
/// from white through yellow to red, like a level meter. Folio is a ruler: a fine rule marked
/// in quarters, ruled in rust as far as is used. Bloom is
/// Material's linear indicator: a thick rounded fill, a gap, the tonal rest, and a stop dot.
struct UsageBar: View {
  let used: Double
  @Environment(\.theme) private var theme
  @Environment(\.colorScheme) private var scheme
  private var near: Bool { used >= 0.9 }

  var body: some View {
    switch theme.style {
    case .retro: GeometryReader { retro($0.size.width) }.frame(height: 14)
    case .folio: GeometryReader { folio($0.size.width) }.frame(height: 12)
    case .bloom: GeometryReader { bloom($0.size.width) }.frame(height: 8)
    default: ProgressView(value: used).tint(near ? .orange : nil)
    }
  }

  private func retro(_ width: CGFloat) -> some View {
    let cell: CGFloat = 6, gap: CGFloat = 2, inset: CGFloat = 3
    let count = max(1, Int((width - inset * 2 + gap) / (cell + gap)))
    let lit = Int((used * Double(count)).rounded(.up))
    return ZStack(alignment: .leading) {
      RoundedRectangle(cornerRadius: 3).fill(theme.hairline.opacity(0.35))
        .overlay(RoundedRectangle(cornerRadius: 3).strokeBorder(theme.hairline, lineWidth: 1))
      HStack(spacing: gap) {
        ForEach(0..<count, id: \.self) { i in
          Rectangle().fill(i < lit ? ramp(Double(i) / Double(max(count - 1, 1))) : theme.hairline)
            .frame(width: cell, height: 8)
        }
      }.offset(x: inset)
    }
  }

  /// White, then the spectrum's yellow halfway, then its red. On a light page the white is a
  /// pale cream, so the first cells still show against the tray.
  private func ramp(_ t: Double) -> Color {
    let white = scheme == .dark ? 0xFFFFFF : 0xE6D3A3
    let (from, to, f) = t < 0.5 ? (white, 0xFFBE00, t * 2) : (0xFFBE00, 0xC91825, (t - 0.5) * 2)
    func part(_ c: Int, _ shift: Int) -> Double { Double((c >> shift) & 0xFF) / 255 }
    func mix(_ shift: Int) -> Double { part(from, shift) + (part(to, shift) - part(from, shift)) * f }
    return Color(red: mix(16), green: mix(8), blue: mix(0))
  }

  private func folio(_ width: CGFloat) -> some View {
    let x = width * used
    let ink = near ? Color.orange : theme.primary
    return ZStack(alignment: .leading) {
      Rectangle().fill(theme.hairline).frame(height: 1)
      ForEach([0.0, 0.25, 0.5, 0.75, 1.0], id: \.self) { t in
        Rectangle().fill(theme.secondaryText.opacity(0.6)).frame(width: 1, height: 4)
          .offset(x: min(width * t, width - 1))
      }
      Rectangle().fill(ink).frame(width: x, height: 1.5)
    }
  }

  private func bloom(_ width: CGFloat) -> some View {
    let x = width * used
    let gap: CGFloat = used > 0.005 && used < 0.995 ? 4 : 0
    let fill = near ? Color.orange : theme.primary
    return ZStack(alignment: .leading) {
      Capsule().fill(theme.primaryContainer)
        .frame(width: max(width - x - gap, 0)).offset(x: x + gap)
      if used > 0.005 { Capsule().fill(fill).frame(width: max(x, 8)) }
      // Material's stop indicator, where the track ends.
      Circle().fill(fill).frame(width: 4, height: 4).offset(x: width - 6)
    }
  }
}
