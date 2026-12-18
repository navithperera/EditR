import AppKit
import SwiftUI

/// Settings › Check Up: every check in one list, each with what to do, and Copy Diagnostics.
struct CheckUpSettings: View {
  @EnvironmentObject var brain: Brain
  @ObservedObject private var checkUp = CheckUp.shared
  @ObservedObject private var models = LocalModels.shared
  @AppStorage("settingsPane") private var pane = SettingsPane.general.rawValue
  @State private var copied = false

  var body: some View {
    Form {
      Section {
        if checkUp.rows.isEmpty {
          HStack(spacing: 8) {
            ProgressView().controlSize(.small)
            Text("Checking\u{2026}").foregroundStyle(.secondary)
          }
        }
        ForEach(checkUp.rows) { row in
          HStack(alignment: .firstTextBaseline, spacing: 10) {
            Image(systemName: symbol(row.status))
              .foregroundStyle(color(row.status))
              .accessibilityLabel(label(row.status))
            VStack(alignment: .leading, spacing: 2) {
              Text(row.title).editrFont(.body, weight: .medium)
              Text(row.detail).editrFont(.caption).foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
                .textSelection(.enabled)
            }
            Spacer()
            if let fix = row.fix { button(fix) }
          }
          .accessibilityElement(children: .combine)
        }
      } header: {
        HStack {
          Text(summary)
          Spacer()
          if checkUp.running { ProgressView().controlSize(.small) }
        }
      } footer: {
        Text("Check Up looks at the memory folder, its index and history, free space, EditR's helper for AI apps, the AI apps on this Mac and LM Studio. It never reads your memories.")
      }
      Section {
        HStack {
          Button("Check Again", systemImage: "arrow.clockwise") { Task { await checkUp.run(brain.engine) } }
            .disabled(checkUp.running)
          Spacer()
          Button(copied ? "Copied" : "Copy Diagnostics", systemImage: copied ? "checkmark" : "doc.on.doc") { copy() }
            .disabled(checkUp.rows.isEmpty)
            .help("Copy EditR's version and each check's result, to paste into a bug report. Your memory folder's location and your memories are left out.")
        }
      }
    }
    .task { await checkUp.run(brain.engine) }
  }

  private var summary: String {
    guard !checkUp.rows.isEmpty else { return "Checking" }
    switch checkUp.worst {
    case .ok: return "Everything looks right"
    case .warn: return "Something needs a look"
    case .fail: return "Something needs fixing"
    }
  }

  @ViewBuilder private func button(_ fix: CheckUp.Fix) -> some View {
    switch fix {
    case .startLMStudio:
      Button(models.starting ? "Starting\u{2026}" : "Start Server") {
        Task {
          await models.startServer()
          await checkUp.run(brain.engine)
        }
      }
      .editrButton(.plain)
      .disabled(models.starting)
    case .connectedAIs:
      Button("Open") { pane = SettingsPane.ais.rawValue }.editrButton(.plain)
        .help("Open Settings › Connected AIs")
    case .models:
      Button("Open") { pane = SettingsPane.models.rawValue }.editrButton(.plain)
    }
  }

  private func copy() {
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString(checkUp.diagnostics(vault: brain.vault?.path), forType: .string)
    copied = true
    Task {
      try? await Task.sleep(for: .seconds(2))
      copied = false
    }
  }

  private func symbol(_ status: CheckUp.Status) -> String {
    switch status {
    case .ok: "checkmark.circle.fill"
    case .warn: "exclamationmark.triangle.fill"
    case .fail: "xmark.octagon.fill"
    }
  }
  private func color(_ status: CheckUp.Status) -> Color {
    switch status {
    case .ok: .green
    case .warn: .orange
    case .fail: .red
    }
  }
  private func label(_ status: CheckUp.Status) -> String {
    switch status {
    case .ok: "Fine"
    case .warn: "Needs a look"
    case .fail: "Needs fixing"
    }
  }
}
