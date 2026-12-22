import SwiftUI

struct ReplyUsage: Codable, Sendable, Equatable {
  let model, provider: String
  let input, output, cached: Int
  let usd: Double?
  var name: String { model.isEmpty ? provider : model }
}

/// The provider output stays in memory and belongs only to the calling task.
@MainActor final class TurnMeter {
  @TaskLocal static var current: TurnMeter?
  var progress: (([ChatHelper]) -> Void)?
  private(set) var usage: ReplyUsage?
  private(set) var helpers: [ChatHelper] = []
  func capture(_ output: String, provider: String, model: String, counted: Bool = true) async {
    struct Reading: Decodable, Sendable { var usage: ReplyUsage?; var helpers: [ChatHelper]? }
    guard output.utf8.count <= 8 << 20 else { return }
    let reading = try? await Brain.shared.engine.run(
      ["chats", "usage", "--provider", provider, "--model", model, "--content-stdin"],
      input: output, as: Reading.self)
    usage = counted ? reading?.usage : nil
    helpers = reading?.helpers ?? []
  }
}

struct ChatUsage: View {
  @ObservedObject var room: WavRRoom
  @ObservedObject private var limits = UsageLimits.shared
  var body: some View {
    let groups = Dictionary(grouping: room.usage.values) { $0.provider + " " + $0.name }
    if !groups.isEmpty {
      Section("Chat usage") {
        ForEach(groups.keys.sorted(), id: \.self) { key in
          if let readings = groups[key], let first = readings.first {
            VStack(alignment: .leading, spacing: 3) {
              Text(first.name).editrFont(.callout, weight: .medium)
              Text("\(readings.map(\.input).reduce(0,+)) in · \(readings.map(\.output).reduce(0,+)) out")
              Text("\(readings.map(\.cached).reduce(0,+)) cached")
              if let kind = AICommand.Kind(rawValue: first.provider) {
                if limits.plan(kind) == .apiKey, readings.allSatisfy({ $0.usd != nil }) {
                  let cost = readings.compactMap(\.usd).reduce(0,+)
                  Text("Estimate \(cost.formatted(.currency(code: "USD").precision(.fractionLength(4))))")
                }
                if let reading = limits.readings[kind] {
                  if let short = reading.fiveHour { window("5 hours", short) }
                  if let week = reading.weekly { window("Week", week) }
                }
              }
            }.editrFont(.caption)
          }
        }
      }
    }
  }
  private func window(_ name: String, _ value: UsageLimits.Window) -> some View {
    Text("\(name) · \(value.used.formatted(.percent.precision(.fractionLength(0)))) used")
      .foregroundStyle(value.used >= 0.9 ? Color.orange : Color.secondary)
  }
}

struct ChatHandoff: View {
  struct Packet: Decodable, Sendable { let text: String; let budget: Int }
  @ObservedObject var room: WavRRoom
  @ObservedObject var council: MixRConversation
  let target: WavRRoom.Member
  @Environment(\.dismiss) private var dismiss
  @State private var draft = ""
  @State private var budget = 0
  @State private var error = ""
  @State private var last: Int?
  @State private var branch = ""
  @State private var selected = Set<String>()
  @State private var files: [ChatAttachment] = []
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text("Hand off to \(target.name)").editrFont(.title3, weight: .bold)
      Text("Review the new conversation. Only selected files go with the text.")
      if !files.isEmpty {
        DisclosureGroup("Include files · " + String(selected.count)) {
          ScrollView {
            ForEach(files) { file in
              Toggle(file.name, isOn: Binding(get: { selected.contains(file.id) }, set: { on in
                if on { selected.insert(file.id) } else { selected.remove(file.id) }
              })).disabled(selected.count >= ChatFiles.maxPerMessage && !selected.contains(file.id))
            }
          }.frame(maxHeight: 140)
        }
      }
      TextEditor(text: $draft).frame(minHeight: 260)
      if !error.isEmpty { Text(error).foregroundStyle(.orange) }
      HStack {
        Text("\(draft.utf8.count) / \(budget) bytes").foregroundStyle(.secondary)
        Spacer()
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Button("Send") {
          if room.handoff(draft, to: target, files: files.filter { selected.contains($0.id) }) { dismiss() }
          else { error = "Check that the chat is idle and the selected files are still available." }
        }.keyboardShortcut(.defaultAction)
          .disabled(draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || draft.utf8.count > budget
            || room.transcript.last?.id != last || room.branch != branch || council.running
            || room.computerUse != .off || room.switching || room.replying != nil)
      }
    }.padding(20).frame(width: 540).editrCanvas()
      .task {
        last = room.transcript.last?.id
        branch = room.branch
        var seen = Set<String>()
        files = room.transcript.flatMap(\.files).filter { file in
          file.kind != .other && ChatFiles.file(file) != nil && seen.insert(file.id).inserted
        }
        do {
          let posts = room.savedMessages.map { $0.filter { ["sender","kind","message","attachments"].contains($0.key) } }
          let data = try JSONSerialization.data(withJSONObject: ["posts": posts, "target": target.engine.kind] as [String: Any])
          let packet = try await Brain.shared.engine.run(["chats","handoff","--content-stdin"],
            input: String(decoding: data, as: UTF8.self), as: Packet.self)
          budget = packet.budget
          draft = packet.text
        } catch let failure { error = failure.localizedDescription }
      }
  }
}

struct ChatHelper: Codable, Sendable, Identifiable, Equatable {
  let id, task, status: String
  let parent, detail: String?
}

struct HelperPanel: View {
  let items: [ChatHelper]
  var body: some View {
    DisclosureGroup("Helpers (\(items.count))") {
      VStack(alignment: .leading, spacing: 6) {
        ForEach(items) { item in
          DisclosureGroup("\(item.task) · \(item.status)") {
            Text(item.detail.flatMap { $0.isEmpty ? nil : $0 } ?? "Only a summary is available.")
              .textSelection(.enabled)
          }.padding(.leading, CGFloat(depth(item)) * 12)
        }
      }
    }.editrFont(.caption)
  }
  private func depth(_ helper: ChatHelper) -> Int {
    var depth = 0
    var next = helper.parent
    while let parent = next, depth < 8, let match = items.first(where: { $0.id == parent }) {
      depth += 1
      next = match.parent
    }
    return depth
  }
}
