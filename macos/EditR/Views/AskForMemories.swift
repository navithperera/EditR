import SwiftUI

/// A request to AIs in the WavR room to compare what they know about the owner with the whole
/// Memory Atlas, and send what's new or changed through `reconcile_memory_dump`.
struct MemoryAsk: Equatable {
  let date: Date
  let names: [String]

  /// The WavR message for the chosen AIs.
  static func message(names: [String], focus: String) -> String {
    let focus = focus.trimmingCharacters(in: .whitespacesAndNewlines)
    return """
      \(names.map { "@" + $0 }.joined(separator: " ")) Please compare what you know about me with my whole EditR Memory Atlas, \
      then add what's missing and correct what's out of date.
      1. Call get_brain_overview to see what's saved. Use search_memory or read_note to check anything you're unsure of.
      2. Gather what you know about me: your saved memories, custom instructions and our conversations. \
      Leave out what's already recorded with the same meaning, guesses, passwords and keys.
      3. Send what's new, and corrections, in one reconcile_memory_dump call with source_ai set to your WavR name. \
      For a correction, set replaces to the existing statement word for word. Give effective dates where known.
      4. Then post here how many new facts and corrections you sent, and anything you weren't sure about.
      """ + (focus.isEmpty ? "" : "\nFocus on: \(focus)")
  }
  /// Whether a proposal's source names this AI, ignoring case, spaces and punctuation.
  static func same(_ a: String, _ b: String) -> Bool {
    let key = { (s: String) in s.lowercased().filter { $0.isLetter || $0.isNumber } }
    return !key(a).isEmpty && key(a) == key(b)
  }
}

/// Ask the AIs connected to the WavR room to compare their memories with the atlas.
struct AskForMemories: View {
  @EnvironmentObject private var brain: Brain
  @ObservedObject var room: WavRRoom
  @State private var chosen = Set<String>()
  @State private var unchosen = Set<String>()
  @State private var focus = ""

  private var connected: [WavRRoom.Participant] { room.participants.filter { !$0.onDevice } }

  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text("Ask the AIs connected to EditR to compare what they know about you with your whole Memory Atlas. They add what's missing and correct what's out of date, using EditR's tools.")
        .font(.callout)
      if !room.live {
        offAir
      } else if connected.isEmpty {
        noAIs
      } else {
        list
        TextField("Focus on (optional), for example: my work and current projects", text: $focus)
        HStack {
          Text(brain.mode == "direct"
            ? "Changes are saved as they arrive, and History keeps earlier versions."
            : "Changes wait in the Review Queue for you to approve.")
            .font(.caption).foregroundStyle(.secondary)
          Spacer()
          Button("Ask \(selected.count) \(selected.count == 1 ? "AI" : "AIs")", systemImage: "paperplane") { ask() }
            .buttonStyle(.glassProminent)
            .disabled(selected.isEmpty)
            .help("Post the request in the WavR room for the AIs you ticked")
        }
      }
      Spacer(minLength: 0)
    }
  }

  private var selected: [String] {
    connected.map(\.name).filter { !unchosen.contains($0) || chosen.contains($0) }
  }

  private var offAir: some View {
    VStack(alignment: .leading, spacing: 8) {
      Label("WavR is off. AIs join a WavR room to receive the request.", systemImage: "antenna.radiowaves.left.and.right.slash")
      Button("Go on Air", systemImage: "antenna.radiowaves.left.and.right") { room.start() }
        .buttonStyle(.glass)
    }
  }
  private var noAIs: some View {
    VStack(alignment: .leading, spacing: 8) {
      Label("No AIs are in the room yet. Paste the invitation into Claude, ChatGPT or another AI app connected to EditR, then come back here.",
        systemImage: "person.2.slash")
      Button("Copy Invitation", systemImage: "doc.on.doc") {
        brain.copy(room.invite)
        brain.status = "Invitation copied. Paste it into an AI app connected to EditR."
      }.buttonStyle(.glass)
    }
  }

  private var list: some View {
    VStack(alignment: .leading, spacing: 6) {
      ForEach(connected) { ai in
        HStack(spacing: 8) {
          Toggle(isOn: Binding(
            get: { selected.contains(ai.name) },
            set: { on in
              if on { chosen.insert(ai.name); unchosen.remove(ai.name) } else { unchosen.insert(ai.name); chosen.remove(ai.name) }
            }
          )) { EmptyView() }.toggleStyle(.checkbox).labelsHidden()
          WavRAvatar(name: ai.name, onDevice: false, size: 22)
          Text(ai.name).fontWeight(.medium)
          Text(ai.listening ? "listening" : "last seen " + ai.lastSeen.formatted(.relative(presentation: .named)))
            .font(.caption).foregroundStyle(.secondary)
          Spacer()
          status(ai.name)
        }
      }
    }
    .padding(10)
    .background(.quaternary.opacity(0.3), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
  }

  @ViewBuilder private func status(_ name: String) -> some View {
    if let ask = brain.memoryAsk, ask.names.contains(name) {
      let replied = room.posts.contains { $0.sender == name && $0.date > ask.date }
      let waiting = brain.proposals.filter { MemoryAsk.same($0.source_ai, name) }.count
      HStack(spacing: 6) {
        if waiting > 0 {
          Button("\(waiting) to review") { brain.sheet = nil; brain.area = .review }
            .buttonStyle(.link).font(.caption)
            .help("Open the Review Queue")
        }
        Label(replied ? "Replied" : "Asked", systemImage: replied ? "checkmark.circle.fill" : "clock")
          .font(.caption).foregroundStyle(replied ? .green : .secondary)
      }
    }
  }

  private func ask() {
    let names = selected
    room.councilPost(sender: WavRRoom.ownerName, message: MemoryAsk.message(names: names, focus: focus), owner: true)
    brain.memoryAsk = MemoryAsk(date: .now, names: names)
    brain.status = "Asked \(ListFormatter.localizedString(byJoining: names)) in WavR. "
      + (room.stayTuned ? "AIs that are listening start right away." : "Each AI sees it the next time it reads the room.")
  }
}
