import Foundation

/// Casual wording for Fast: fillers come out by rule, and what the rules still can't read is
/// rewritten as steps by Gemma. A rewrite counts only if every step comes from the request's own
/// words, and it runs only once the owner has seen it.
extension UsRDriver {
  /// One line with spoken fillers taken out: "uh, open Firefox and then, like, scroll" is "open
  /// Firefox and then, scroll". Nothing from the first quote or typed text on is touched, and
  /// "like" goes only where it can't be a button's name.
  static func plain(_ line: String) -> String {
    var end = line.endIndex
    if let typing = line.firstMatch(of: /\b(?:type|write|enter)\s/.ignoresCase()) { end = typing.range.lowerBound }
    if let quote = line.firstMatch(of: /(?:^|\s)["“‘']/), quote.range.lowerBound < end { end = quote.range.lowerBound }
    let head = String(line[..<end])
      .replacing(/^\s*(?:(?:okay|ok|so|hey|alright|basically|um+|uh+|erm|hmm+)[\s,]+|like,\s*)+/.ignoresCase(), with: "")
      .replacing(/,?\s+or\s+like,?\s+then\s+/, with: ", then ")
      .replacing(/\s(?:um+|uh+|erm|hmm+)(?:,\s*|\s+)/, with: " ")
      .replacing(/,\s*(?:like|you know|i mean|I mean|basically),\s*/, with: ", ")
      .replacing(/\b(then|and),?\s+like,?\s+(?=(?:click|scroll|open|go|close|quit|press|search|type|select)\b)/) { "\($0.output.1) " }
    return head + line[end...]
  }

  /// Websites people name without an address. An app of the same name on this Mac comes first.
  static let sites = [
    "youtube": "https://www.youtube.com", "gmail": "https://mail.google.com", "google": "https://www.google.com", "reddit": "https://www.reddit.com",
    "github": "https://github.com", "wikipedia": "https://www.wikipedia.org", "netflix": "https://www.netflix.com", "amazon": "https://www.amazon.com",
    "twitter": "https://x.com", "instagram": "https://www.instagram.com", "facebook": "https://www.facebook.com", "linkedin": "https://www.linkedin.com",
  ]

  /// Whether a browser window's title says the tab in front is this site: "Lofi mix - YouTube", or
  /// that with the browser's name after it. "youtube - Google Search" isn't YouTube.
  static func isShowing(_ site: String, title: String, browser: String) -> Bool {
    let wanted = UsRTree.normalized(site)
    var parts = title.split(separator: /\s+[-–—|·•]\s+/).map { UsRTree.normalized(String($0).replacing(/^\(\d+\)\s*/, with: "")) }
    let app = UsRTree.normalized(browser)
    if !app.isEmpty, let end = parts.dropFirst().firstIndex(where: { $0.hasSuffix(app) }) { parts.removeSubrange(end...) }
    return !wanted.isEmpty && parts.last == wanted
  }

  // MARK: Rewriting

  /// Conditions and limits a small model may drop. A request with one is never rewritten.
  static func canRewrite(_ task: String) -> Bool {
    task.count <= 400
      && !task.contains(/\b(?:don['’]?t|do\s+not|not|never|no|unless|except|without|instead|if|only|avoid|before|after|until|when|but)\b/.ignoresCase())
  }

  static func rewritePrompt(_ task: String) -> String {
    """
    Rewrite the request as steps, one per line. Use only these forms: Open <app or website>; Click <label>; \
    Type "<text>"; Search for <words>; Scroll down; Scroll up; Go back; Refresh; New tab; Close the tab; Close <app>.
    Keep the order and the request's own names. Drop filler words. Add no steps of your own. \
    If the request doesn't say what to do step by step, answer only: unclear

    Request: hmm could we get firefox up and then have a look on github
    Open Firefox
    Open GitHub
    Request: ditch this tab, then look up train times
    Close the tab
    Search for train times
    Request: sort out my holiday photos
    unclear
    Request: \(task)
    """
  }

  /// Gemma's rewrite as steps, or nil if any of it isn't in the request.
  static func rewritten(_ reply: String, of task: String) -> [Step]? {
    let result = steps(in: reply)
    guard !result.isEmpty, result.count <= 8, result.allSatisfy({ comesFrom(task, $0) }) else { return nil }
    return result
  }

  private static func words(_ text: String) -> [String] {
    text.lowercased().split { !$0.isLetter && !$0.isNumber }.map(String.init)
  }
  private static func comesFrom(_ task: String, _ step: Step) -> Bool {
    let said = words(task)
    func has(_ any: String...) -> Bool { any.contains(where: said.contains) }
    /// The words together and in order, so nothing is reworded.
    func phrase(_ text: String?) -> Bool {
      let wanted = words(text ?? "")
      guard !wanted.isEmpty, wanted.count <= said.count else { return false }
      return (0...(said.count - wanted.count)).contains { Array(said[$0..<($0 + wanted.count)]) == wanted }
    }
    func label(_ text: String?) -> Bool {
      let extra: Set = ["click", "double", "right", "tap", "select", "choose", "press", "scroll", "on", "in", "the", "a", "an", "button", "icon", "link", "field"]
      let wanted = words(text ?? "").filter { !extra.contains($0) }
      return !wanted.isEmpty && wanted.allSatisfy(said.contains)
    }
    switch step.kind {
    case .click: return label(step.target)
    case .doubleClick: return has("double") && label(step.target)
    case .rightClick: return has("right") && label(step.target)
    case .open: return phrase(step.target)
    case .quit: return has("close", "quit", "exit", "shut", "kill") && phrase(step.target)
    case .visit:
      let address = step.text ?? ""
      return task.lowercased().contains(address.lowercased().replacing("https://", with: "")) || sites.contains { $0.value == address && said.contains($0.key) }
    case .type: return has("type", "write", "enter", "put") && phrase(step.text)
    case .search: return phrase(step.text)
    case .scroll:
      return (step.up ? has("up") : has("down") || has("scroll") && !has("up")) && (step.target == nil || label(step.target))
    case .keys:
      switch step.keys {
      case ["cmd", "w"]: return has("tab", "window", "page", "close")
      case ["cmd", "t"]: return has("tab")
      case ["cmd", "["]: return has("back")
      case ["cmd", "]"]: return has("forward")
      case ["cmd", "r"]: return has("refresh", "reload")
      default: return false
      }
    case .wait, .waitFor, .scrollUntil, .unsupported: return false
    }
  }

  /// A step in plain words, for the owner to check.
  static func describe(_ step: Step) -> String {
    let target = step.target ?? ""
    switch step.kind {
    case .click, .doubleClick, .rightClick: return target.prefix(1).uppercased() + target.dropFirst()
    case .open: return "Open \(target)"
    case .quit: return "Close \(target)"
    case .visit: return "Open \(step.text ?? "")"
    case .type: return "Type “\(step.text ?? "")”"
    case .search: return "Search for “\(step.text ?? "")”"
    case .scroll: return "Scroll \(step.up ? "up" : "down")" + (step.target == nil ? "" : target.replacing(/^scroll/, with: ""))
    case .keys:
      let known: [[String]: String] = [
        ["cmd", "w"]: "Close the tab or window (⌘W)", ["cmd", "t"]: "Open a new tab", ["cmd", "["]: "Go back", ["cmd", "]"]: "Go forward", ["cmd", "r"]: "Refresh the page",
      ]
      return known[step.keys] ?? "Press " + step.keys.joined(separator: "+")
    case .wait: return "Wait \(step.text ?? "1") s"
    case .waitFor: return "Wait for \(target)"
    case .scrollUntil: return "Scroll until \(target)"
    case .unsupported: return target
    }
  }
}
