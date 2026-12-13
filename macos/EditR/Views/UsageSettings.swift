import SwiftUI

/// Settings › Usage: each AI EditR runs, the plan it's on, and how much of the plan's 5-hour
/// and weekly limits is used, as the AI last reported it.
struct UsageSettings: View {
  @ObservedObject private var limits = UsageLimits.shared
  @State private var tools: [AICommand.Tool]?
  @State private var checking = false
  @State private var issue = ""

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
        Text("Plans with limits count your use over five hours and over a week, wherever you use them. Claude Code reports its use each time it answers in EditR. Codex's figures come from its own logs on this Mac, so they include Codex used elsewhere. Nothing here is sent anywhere.")
      }
    }
    .task {
      let found = await Task.detached { AICommand.installed() }.value
      tools = found
      await limits.refreshCodex()
    }
  }

  @ViewBuilder private func section(_ tool: AICommand.Tool) -> some View {
    let plan = limits.plan(tool.kind)
    Section {
      Picker("Plan", selection: Binding(get: { plan }, set: { limits.setPlan($0, for: tool.kind) })) {
        ForEach(UsageLimits.Plan.choices(tool.kind)) { Text($0.title).tag($0) }
      }
      if plan == .apiKey {
        Text("API keys are billed for what you use, with no 5-hour or weekly limits.")
          .editrFont(.callout).foregroundStyle(.secondary)
      } else if tool.kind == .gemini {
        Text("Gemini doesn't tell other apps how much of its limits you've used. Antigravity shows it in its own settings.")
          .editrFont(.callout).foregroundStyle(.secondary)
      } else if let reading = limits.readings[tool.kind] {
        if let window = reading.fiveHour { meter("5-hour limit", window) }
        if let window = reading.weekly { meter("Weekly limit", window) }
        Text("Last reported \(reading.seen, format: .relative(presentation: .named)).")
          .editrFont(.caption).foregroundStyle(.secondary)
      } else {
        Text(tool.kind == .claude
          ? "Nothing reported yet. Claude Code reports its use the next time it answers in a chat, or check now."
          : "Nothing reported yet. Codex reports its use the next time it answers, here or anywhere on this Mac.")
          .editrFont(.callout).foregroundStyle(.secondary)
      }
      if tool.kind == .claude && plan != .apiKey {
        HStack {
          Button(checking ? "Checking…" : "Check Now") { Task { await check(tool) } }
            .disabled(checking)
            .help("Asks Claude Code's smallest model to say “ok”, which uses a sliver of your limit, to read the latest figures.")
          if !issue.isEmpty { Text(issue).editrFont(.caption).foregroundStyle(.orange) }
        }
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
      ProgressView(value: window.used).tint(window.used >= 0.9 ? .orange : nil)
      if let resets = window.resets {
        Text(resets > .now ? "Resets \(resets, format: .relative(presentation: .named))" : "Has reset since")
          .editrFont(.caption).foregroundStyle(.secondary)
      }
    }
    .accessibilityElement(children: .combine)
  }

  private func check(_ tool: AICommand.Tool) async {
    checking = true
    issue = ""
    defer { checking = false }
    let folder = FileManager.default.temporaryDirectory
    do {
      let output = try await AICommand.run(
        tool.url,
        ["-p", "--tools", "", "--no-session-persistence", "--model", "haiku", "--output-format", "stream-json", "--verbose",
         "--", "Reply with just: ok"],
        in: folder, seconds: 60)
      if let reading = UsageLimits.claudeReading(output) {
        limits.record(reading, for: .claude)
      } else {
        issue = "Claude Code didn't report its limits. An API key has none."
      }
    } catch {
      issue = error.localizedDescription
    }
  }
}
