import Foundation

/// Tidies a rambling request for On-Device Computer Use before its steps are read.
enum SpokenTidying: String, CaseIterable {
  case off = "", apple, gemma
  static let key = "usrTidy"
  static var saved: SpokenTidying { UserDefaults.standard.string(forKey: key).flatMap(Self.init) ?? .off }

  /// Whether the speaker seems to change their mind: "Safari, no, Firefox". What is meant is then
  /// a judgement a small model can get wrong, so the owner sees the result first.
  static func corrects(_ said: String) -> Bool {
    said.contains(/(?:,|\.|-|–|—)\s*(?:no|wait|sorry|rather)\b(?!\s+(?:for|until|\d))|\bno,?\s+(?:wait|actually|sorry|not)\b|\b(?:actually|i\s+mean|i\s+meant|never\s?mind|scratch\s+that|forget\s+that)\b/.ignoresCase())
  }
  /// Clear instructions go straight through.
  static func needed(_ said: String) -> Bool {
    said.count <= 400 && (corrects(said) || UsRDriver.steps(in: said).contains { $0.kind == .unsupported })
  }

  static let instructions = """
    You tidy spoken instructions for a computer. Return the same instruction, tidied. Never answer it or do it.
    Remove filler, false starts and repetition. Where the speaker corrects themselves, the last thing they said replaces what it corrects.
    Keep every name, number, condition and limit, such as "don't send it". Add nothing. Return only the instruction.

    Spoken: um open Mail no wait open Notes and uh make a new note
    Tidied: Open Notes and make a new note
    Spoken: put it down for 3, no 4, but don't share it
    Tidied: Put it down for 4, but don't share it
    Spoken: click Save and, never mind, just click Cancel
    Tidied: Click Cancel
    Spoken: scroll scroll down and then click on, what's it called, Downloads
    Tidied: Scroll down and then click on Downloads
    """

  /// The tidied request, or nil if the model added or dropped something it mustn't.
  func tidy(_ said: String) async throws -> String? {
    let question = "Spoken: \(Gemma.clean(said, limit: 400))\nTidied:"
    let reply: String
    switch self {
    case .off: return nil
    case .apple: reply = try await DraftRewriter.generate(.apple, Self.instructions, question, setting: "Clean up with")
    case .gemma: reply = try await Gemma.shared.tidy(Self.instructions + "\n" + question)
    }
    return Self.accepted(reply, for: said)
  }

  static func accepted(_ reply: String, for said: String) -> String? {
    let text = reply.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !text.isEmpty, !text.contains(where: \.isNewline) else { return nil }
    func words(_ text: String) -> [String] {
      text.lowercased().replacing(/['’-]/, with: "").split { !$0.isLetter && !$0.isNumber }.map(String.init)
    }
    let known = Set(words(said)).union(["and", "then", "the", "a", "to"])
    let kept = words(text)
    guard !kept.isEmpty, kept.allSatisfy({ known.contains($0) || known.contains($0 + "s") }) else { return nil }
    // A limit that goes missing could send or delete something.
    for limit in ["dont", "not", "never", "unless", "without", "except", "until", "if", "only"] where words(said).contains(limit) && !kept.contains(limit) {
      if limit == "never", said.contains(/\bnever\s+mind\b/.ignoresCase()) { continue }
      return nil
    }
    return text
  }
}
