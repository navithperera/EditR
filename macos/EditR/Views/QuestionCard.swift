import SwiftUI

struct QuestionCard: Codable, Sendable, Equatable {
  struct Question: Codable, Sendable, Equatable {
    struct Option: Codable, Sendable, Equatable {
      let label, detail: String
      let recommended: Bool
    }
    let title: String
    let multiple: Bool
    let options: [Option]
  }
  let questions: [Question]
  struct Parsed: Codable, Sendable {
    let text: String
    let question: QuestionCard?
  }
  static var enabled: Bool { UserDefaults.standard.object(forKey: "questionCards") as? Bool ?? true }
  static let instructions = #"""
    If you need clarification, ask in the owner's language with one fenced block like this:
    ```editr-question
    {"questions":[{"title":"Which audience?","options":[{"label":"Team","detail":"Use internal terms","recommended":true},{"label":"Public","detail":"Explain technical terms"}],"multiple":false,"other":true}]}
    ```
    Use 1 to 4 questions with 2 to 4 concise options each. Never request permissions or approvals this way.
    """#
  static func parse(_ text: String) async throws -> Parsed {
    guard text.contains("```editr-question") else { return Parsed(text: text, question: nil) }
    return try await EditrEngineClient().run(["questions", "parse", "--content-stdin"], input: text, as: Parsed.self)
  }
}

struct QuestionBubble: View {
  @ObservedObject var room: WavRRoom
  let post: WavRRoom.Post
  let showName, council: Bool
  @AppStorage("questionCards") private var enabled = true
  @State private var parsed: QuestionCard.Parsed?
  var body: some View {
    VStack(alignment: .leading) {
      WavRBubble(post: post, showName: showName, visibleText: enabled ? parsed?.text : nil)
      if enabled, let card = parsed?.question {
        if let reply = room.answerFor(post) {
          Label(reply.answerTo == post.id ? reply.message : "Answered in words", systemImage: "checkmark.circle")
            .editrFont(.caption).padding(.leading, 36)
        } else {
          QuestionForm(card: card) { answer in
            if !room.answer(post, text: answer) { room.issue = "Couldn’t answer. Check the member and the length of your reply." }
          }.disabled(council || room.computerUse != .off || !room.mentionNames.contains(post.sender))
            .padding(.leading, 36)
          if !room.mentionNames.contains(post.sender) {
            Text("\(post.sender) isn't in this chat now. Add it to answer this question.")
              .editrFont(.caption).foregroundStyle(.secondary).padding(.leading, 36)
          }
        }
      }
    }.task(id: enabled) {
      guard enabled, post.kind != .owner, parsed == nil else { return }
      parsed = try? await QuestionCard.parse(post.message)
    }
  }
}

struct QuestionForm: View {
  let card: QuestionCard
  let finish: (String) -> Void
  @State private var index = 0
  @State private var choices: [Int: Set<Int>] = [:]
  @State private var other: [Int: String] = [:]
  @State private var showOther: Set<Int> = []
  @FocusState private var typing: Bool
  private var question: QuestionCard.Question { card.questions[index] }
  private var selected: Set<Int> { choices[index] ?? [] }
  private var ready: Bool {
    !selected.isEmpty || (showOther.contains(index)
      && !(other[index] ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      Text("Question \(index + 1) of \(card.questions.count)").editrFont(.caption)
      Text(question.title).font(.headline)
      if question.multiple { Text("Choose any that apply.").foregroundStyle(.secondary) }
      ForEach(Array(question.options.enumerated()), id: \.offset) { n, option in
        Button { choose(n) } label: {
          HStack {
            Image(systemName: question.multiple ? (selected.contains(n) ? "checkmark.square.fill" : "square")
              : (selected.contains(n) ? "checkmark.circle.fill" : "circle")).accessibilityHidden(true)
            VStack(alignment: .leading) {
              Text("\(n + 1). " + option.label + (option.recommended ? " · Recommended" : ""))
              Text(option.detail).editrFont(.caption).foregroundStyle(.secondary)
            }
          }
        }.buttonStyle(.plain).accessibilityAddTraits(selected.contains(n) ? .isSelected : [])
      }
      Button("Other") { beginOther() }.help("Type a custom answer (O)")
      if showOther.contains(index) {
        TextField("Your answer", text: Binding(get: { other[index] ?? "" }, set: { other[index] = $0 })).focused($typing)
          .onSubmit { if ready { advance() } }
      }
      HStack {
        if index > 0 { Button("Back") { index -= 1 } }
        Button("Skip") { choices[index] = []; showOther.remove(index); advance() }
        if card.questions.count > 1 { Button("Skip all") { finish("Skipped all questions") } }
        Spacer()
        Button(index + 1 == card.questions.count ? "Send answer" : "Next") { advance() }.disabled(!ready)
      }
    }.padding().editrCard().focusable()
      .onKeyPress(characters: .decimalDigits) { press in
        guard !typing, let n = Int(press.characters), (1...question.options.count).contains(n) else { return .ignored }
        choose(n - 1)
        return .handled
      }
      .onKeyPress("o") {
        guard !typing else { return .ignored }
        beginOther()
        return .handled
      }
      .onKeyPress(.return) {
        guard !typing, ready else { return .ignored }
        advance()
        return .handled
      }
  }

  private func choose(_ n: Int) {
    if !question.multiple { choices[index] = [n]; showOther.remove(index) }
    else if selected.contains(n) { choices[index]?.remove(n) }
    else { choices[index, default: []].insert(n) }
  }
  private func beginOther() {
    if !question.multiple { choices[index] = [] }
    showOther.insert(index)
    typing = true
  }
  private func advance() {
    typing = false
    if index + 1 < card.questions.count { index += 1; return }
    let lines = card.questions.enumerated().map { i, q in
      var labels = (choices[i] ?? []).sorted().map { q.options[$0].label }
      if showOther.contains(i), let words = other[i], !words.isEmpty { labels.append("Other: " + words) }
      return q.title + " " + (labels.isEmpty ? "Skipped" : labels.joined(separator: " · "))
    }
    finish("Picked: " + lines.joined(separator: "\n"))
  }
}
