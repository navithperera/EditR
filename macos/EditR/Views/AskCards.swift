import SwiftUI

/// Questions from connected apps, on every screen until the owner answers: which app, which AI,
/// and the whole message before anything is sent.
struct AskCards: View {
  @ObservedObject var center: AskCenter
  var compact = false
  var body: some View {
    let waiting = center.waiting
    if !waiting.isEmpty {
      VStack(spacing: 10) {
        ForEach(waiting) { question in card(question) }
      }
      .padding(.horizontal, compact ? 0 : 16).padding(.vertical, compact ? 0 : 10)
    }
  }

  private func card(_ q: AskCenter.Question) -> some View {
    VStack(alignment: .leading, spacing: 10) {
      HStack(alignment: .top, spacing: 10) {
        Image(systemName: "app.connected.to.app.below.fill").foregroundStyle(.secondary).accessibilityHidden(true)
        VStack(alignment: .leading, spacing: 2) {
          Text("\(q.app) wants to ask \(q.name)").editrFont(.headline)
          Text(
            (q.local ? "The message below stays on this Mac." : "The message below goes to that AI's provider and uses your plan.")
              + " Apps name themselves, so allow this only if you just asked for it."
          ).editrFont(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
      }
      ScrollView {
        Text(q.message).editrMono(.callout).textSelection(.enabled)
          .frame(maxWidth: .infinity, alignment: .leading)
          .padding(.horizontal, 10).padding(.vertical, 8)
      }
      .frame(maxHeight: compact ? 110 : 180)
      .editrField()
      .accessibilityLabel("The whole message")
      HStack(spacing: 8) {
        Spacer(minLength: 0)
        Button("Decline") { center.decide(q.id, .decline) }
          .editrButton(.plain).foregroundStyle(.secondary).help("\(q.app) is told you declined")
        Button("Always Allow") { center.decide(q.id, .always) }
          .editrButton().help("Don't ask again for \(q.app). Change this in Settings › Connected AIs.")
        Button("Allow Once") { center.decide(q.id, .once) }
          .editrButton(.primary).help("Send this question once")
      }
    }
    .padding(14).controlSurface()
    .accessibilityElement(children: .contain)
  }
}

/// Settings › Connected AIs: whether connected apps may ask the owner's AIs, and which always may.
struct AskSettings: View {
  @ObservedObject var center: AskCenter
  var body: some View {
    Section {
      Toggle(isOn: Binding(get: { center.on }, set: { center.set($0) })) {
        VStack(alignment: .leading, spacing: 2) {
          Text("Let connected apps ask your AIs")
          Text("Answers use your plan with that AI, and the question goes to its provider unless the AI runs on this Mac.")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
      }
      ForEach(center.allowed, id: \.self) { app in
        LabeledContent {
          Button("Remove") { center.forget(app) }.help("Ask me again before \(app) asks an AI")
        } label: {
          Text(app)
          Text("Always allowed")
        }
      }
    } header: {
      Text("Questions from apps")
    } footer: {
      Text("Apps connected to EditR, such as Spectralyzer, can list Claude, Codex and the models on this Mac, and ask one a question. Gemini isn't offered, because nothing can keep it away from your files. You see each app's first question before it is sent. The AI answers once, with no tools, files, memories or web search, and EditR keeps the question and answer only in memory, for ten minutes.")
    }
  }
}
