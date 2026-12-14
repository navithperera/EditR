import Foundation

/// Markdown in chat messages, read the way Claude Desktop shows it: headings, lists, task lists,
/// quotes, tables, rules and fenced code. Inline styling (bold, italics, code, links) is left to
/// `AttributedString(markdown:)` in the view. Raw HTML is never interpreted: it stays text.
///
/// Also splits long replies into posts at Markdown-safe points, so a code block is never cut
/// without being closed and reopened. Pure and tested in scripts/SwiftRegressions.swift.
enum ChatMarkdown {
  indirect enum Block: Equatable {
    case heading(level: Int, text: String)
    case paragraph(String)
    /// `start` is the first number of an ordered list.
    case list(ordered: Bool, start: Int, items: [Item])
    case quote([Block])
    case code(language: String, text: String)
    case table(header: [String], alignments: [Alignment], rows: [[String]])
    case rule
    /// Text shown exactly as written, with no inline Markdown.
    case plain(String)
  }
  struct Item: Equatable {
    /// nil for an ordinary item, true or false for a ticked or unticked task.
    var task: Bool?
    var blocks: [Block]
  }
  enum Alignment: Equatable { case leading, center, trailing }

  // MARK: Blocks

  static func blocks(_ text: String) -> [Block] {
    let lines = text.replacingOccurrences(of: "\r\n", with: "\n").replacingOccurrences(of: "\r", with: "\n")
      .split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
    return blocks(lines[...])
  }

  /// The owner's own messages, as Claude Desktop shows them: text exactly as typed, except fenced
  /// code, which gets a code block.
  static func plainBlocks(_ text: String) -> [Block] {
    var result: [Block] = []
    var prose: [String] = []
    func flush() {
      let text = prose.joined(separator: "\n").trimmingCharacters(in: .newlines)
      if !text.isEmpty { result.append(.plain(text)) }
      prose = []
    }
    let lines = text.replacingOccurrences(of: "\r\n", with: "\n").split(separator: "\n", omittingEmptySubsequences: false)
    var i = 0
    while i < lines.count {
      guard let open = fence(String(lines[i])) else { prose.append(String(lines[i])); i += 1; continue }
      flush()
      var body: [String] = []
      i += 1
      while i < lines.count, !closes(String(lines[i]), open) { body.append(String(lines[i])); i += 1 }
      i += 1
      result.append(.code(language: open.info, text: body.joined(separator: "\n")))
    }
    flush()
    return result
  }

  /// A message as plain text, for copying: Markdown marks gone, list bullets and table columns kept.
  static func plainText(_ blocks: [Block]) -> String {
    func inline(_ s: String) -> String {
      let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
      return (try? AttributedString(markdown: s, options: options)).map { String($0.characters) } ?? s
    }
    return blocks.map { block -> String in
      switch block {
      case .heading(_, let text): return inline(text)
      case .paragraph(let text): return inline(text)
      case .plain(let text): return text
      case .code(_, let text): return text
      case .rule: return "—"
      case .quote(let inner):
        return plainText(inner).split(separator: "\n", omittingEmptySubsequences: false).map { "> " + $0 }
          .joined(separator: "\n")
      case .table(let header, _, let rows):
        return ([header] + rows).map { $0.map(inline).joined(separator: "\t") }.joined(separator: "\n")
      case .list(let ordered, let start, let items):
        return items.enumerated().map { n, item in
          let mark = ordered ? "\(start + n)." : item.task.map { $0 ? "☑" : "☐" } ?? "•"
          let body = plainText(item.blocks).split(separator: "\n", omittingEmptySubsequences: false)
          return ([mark + " " + (body.first ?? "")] + body.dropFirst().map { "   " + $0 }).joined(separator: "\n")
        }.joined(separator: "\n")
      }
    }.joined(separator: "\n\n")
  }

  private static func blocks(_ lines: ArraySlice<String>) -> [Block] {
    var result: [Block] = []
    var i = lines.startIndex
    while i < lines.endIndex {
      let line = lines[i]
      if blank(line) { i += 1; continue }
      if let open = fence(line) {
        var body: [String] = []
        i += 1
        while i < lines.endIndex, !closes(lines[i], open) {
          body.append(dropIndent(lines[i], upTo: open.indent))
          i += 1
        }
        i += 1  // the closing fence, or past the end when it was never closed
        result.append(.code(language: open.info, text: body.joined(separator: "\n")))
        continue
      }
      if let heading = heading(line) { result.append(heading); i += 1; continue }
      if isRule(line) { result.append(.rule); i += 1; continue }
      if quoted(line) != nil {
        var inner: [String] = []
        while i < lines.endIndex, let rest = quoted(lines[i]) { inner.append(rest); i += 1 }
        result.append(.quote(blocks(inner[...])))
        continue
      }
      if i + 1 < lines.endIndex, line.contains("|"), let alignments = delimiterRow(lines[i + 1]) {
        let header = cells(line)
        if header.count == alignments.count {
          var rows: [[String]] = []
          i += 2
          while i < lines.endIndex, !blank(lines[i]), lines[i].contains("|") {
            var row = cells(lines[i])
            row = Array((row + Array(repeating: "", count: max(0, header.count - row.count))).prefix(header.count))
            rows.append(row)
            i += 1
          }
          result.append(.table(header: header, alignments: alignments, rows: rows))
          continue
        }
      }
      if let first = marker(line) {
        let (list, next) = list(lines, from: i, first: first)
        result.append(list)
        i = next
        continue
      }
      // A paragraph runs until a blank line or the start of another block. Line breaks are kept,
      // as people and AIs mean them in a chat.
      var text: [String] = [line.trimmingCharacters(in: .whitespaces)]
      i += 1
      while i < lines.endIndex, !startsBlock(lines[i], next: i + 1 < lines.endIndex ? lines[i + 1] : nil) {
        text.append(lines[i].trimmingCharacters(in: .whitespaces))
        i += 1
      }
      result.append(.paragraph(text.joined(separator: "\n")))
    }
    return result
  }

  private static func startsBlock(_ line: String, next: String?) -> Bool {
    blank(line) || fence(line) != nil || heading(line) != nil || isRule(line) || quoted(line) != nil
      || marker(line) != nil || (line.contains("|") && next.flatMap(delimiterRow) != nil)
  }

  private static func blank(_ line: String) -> Bool { line.allSatisfy { $0 == " " || $0 == "\t" } }

  private static func indent(_ line: String) -> Int {
    var n = 0
    for c in line {
      if c == " " { n += 1 } else if c == "\t" { n += 4 } else { break }
    }
    return n
  }

  private static func dropIndent(_ line: String, upTo count: Int) -> String {
    var dropped = 0
    var index = line.startIndex
    while index < line.endIndex, dropped < count, line[index] == " " || line[index] == "\t" {
      dropped += line[index] == "\t" ? 4 : 1
      index = line.index(after: index)
    }
    return String(line[index...])
  }

  struct Fence: Equatable {
    let character: Character
    let count: Int
    let info: String
    let indent: Int
    /// The line that opens it, used to reopen a block cut between posts.
    var opening: String { String(repeating: String(character), count: count) + info }
  }

  /// An opening code fence: three or more backticks or tildes, indented at most three spaces.
  static func fence(_ line: String) -> Fence? {
    let spaces = indent(line)
    guard spaces <= 3 else { return nil }
    let rest = line.drop(while: { $0 == " " })
    guard let c = rest.first, c == "`" || c == "~" else { return nil }
    let count = rest.prefix(while: { $0 == c }).count
    guard count >= 3 else { return nil }
    let info = rest.dropFirst(count).trimmingCharacters(in: .whitespaces)
    if c == "`" && info.contains("`") { return nil }
    return Fence(character: c, count: count, info: String(info.split(separator: " ").first ?? ""), indent: spaces)
  }

  static func closes(_ line: String, _ open: Fence) -> Bool {
    guard indent(line) <= 3 else { return false }
    let rest = line.trimmingCharacters(in: .whitespaces)
    return rest.count >= open.count && rest.allSatisfy { $0 == open.character }
  }

  private static func heading(_ line: String) -> Block? {
    guard indent(line) <= 3 else { return nil }
    let rest = line.drop(while: { $0 == " " })
    let level = rest.prefix(while: { $0 == "#" }).count
    guard (1...6).contains(level) else { return nil }
    let after = rest.dropFirst(level)
    guard after.isEmpty || after.first == " " || after.first == "\t" else { return nil }
    var text = after.trimmingCharacters(in: .whitespaces)
    // A closing run of #s is decoration.
    if let end = text.lastIndex(where: { $0 != "#" }), text[text.index(after: end)...].count > 0, text[end] == " " {
      text = String(text[...end]).trimmingCharacters(in: .whitespaces)
    } else if text.allSatisfy({ $0 == "#" }) {
      text = ""
    }
    return .heading(level: level, text: text)
  }

  private static func isRule(_ line: String) -> Bool {
    guard indent(line) <= 3 else { return false }
    let marks = line.filter { $0 != " " && $0 != "\t" }
    guard marks.count >= 3, let c = marks.first, "-*_".contains(c) else { return false }
    return marks.allSatisfy { $0 == c }
  }

  private static func quoted(_ line: String) -> String? {
    guard indent(line) <= 3 else { return nil }
    let rest = line.drop(while: { $0 == " " })
    guard rest.first == ">" else { return nil }
    let after = rest.dropFirst()
    return String(after.first == " " ? after.dropFirst() : after)
  }

  private static func cells(_ line: String) -> [String] {
    var row = line.trimmingCharacters(in: .whitespaces)
    if row.hasPrefix("|") { row.removeFirst() }
    if row.hasSuffix("|") && !row.hasSuffix("\\|") { row.removeLast() }
    // Split on pipes that aren't escaped; inline code may hold escaped ones.
    var cells: [String] = []
    var current = ""
    var escaped = false
    for c in row {
      if escaped { current.append(c == "|" ? "|" : "\\\(c)"); escaped = false; continue }
      if c == "\\" { escaped = true; continue }
      if c == "|" { cells.append(current); current = ""; continue }
      current.append(c)
    }
    if escaped { current.append("\\") }
    cells.append(current)
    return cells.map { $0.trimmingCharacters(in: .whitespaces) }
  }

  private static func delimiterRow(_ line: String) -> [Alignment]? {
    guard line.contains("-") else { return nil }
    let parts = cells(line)
    var result: [Alignment] = []
    for part in parts {
      guard !part.isEmpty, part.allSatisfy({ $0 == "-" || $0 == ":" }), part.contains("-") else { return nil }
      let left = part.hasPrefix(":"), right = part.hasSuffix(":")
      result.append(left && right ? .center : right ? .trailing : .leading)
    }
    return result
  }

  struct Marker: Equatable {
    let ordered: Bool
    let number: Int
    /// The bullet character, or the delimiter after an ordered list's number.
    let symbol: Character
    let indent: Int
    /// Where the item's text starts, in columns: continuation lines are indented this far.
    let content: Int
    let text: String
  }

  static func marker(_ line: String) -> Marker? {
    let spaces = indent(line)
    guard spaces <= 3 else { return nil }
    let rest = line.drop(while: { $0 == " " || $0 == "\t" })
    if let c = rest.first, "-*+".contains(c) {
      let after = rest.dropFirst()
      guard let gap = after.first, gap == " " || gap == "\t" else { return nil }
      let text = after.drop(while: { $0 == " " || $0 == "\t" })
      let width = after.count - text.count
      return Marker(ordered: false, number: 0, symbol: c, indent: spaces, content: spaces + 1 + min(width, 4),
        text: String(text))
    }
    let digits = rest.prefix(while: \.isASCII).prefix(while: \.isNumber)
    guard (1...9).contains(digits.count), let number = Int(digits) else { return nil }
    let after = rest.dropFirst(digits.count)
    guard let delimiter = after.first, delimiter == "." || delimiter == ")" else { return nil }
    let afterDelimiter = after.dropFirst()
    guard let gap = afterDelimiter.first, gap == " " || gap == "\t" else { return nil }
    let text = afterDelimiter.drop(while: { $0 == " " || $0 == "\t" })
    let width = afterDelimiter.count - text.count
    return Marker(ordered: true, number: number, symbol: delimiter, indent: spaces,
      content: spaces + digits.count + 1 + min(width, 4), text: String(text))
  }

  private static func list(_ lines: ArraySlice<String>, from start: Int, first: Marker) -> (Block, Int) {
    var items: [Item] = []
    var i = start
    var current: Marker? = first
    while let item = current {
      var body: [String] = [item.text]
      i += 1
      current = nil
      var inFence: Fence? = fence(item.text)
      while i < lines.endIndex {
        let line = lines[i]
        if let open = inFence {
          if closes(dropIndent(line, upTo: item.content), open) { inFence = nil }
          body.append(dropIndent(line, upTo: item.content))
          i += 1
          continue
        }
        if blank(line) {
          // A blank line ends the list unless the next line carries on this item or the list.
          var next = i + 1
          while next < lines.endIndex, blank(lines[next]) { next += 1 }
          guard next < lines.endIndex else { break }
          let following = lines[next]
          if indent(following) >= item.content {
            body.append(contentsOf: Array(repeating: "", count: next - i))
            i = next
            continue
          }
          if let m = marker(following), m.ordered == item.ordered, m.symbol == item.symbol, m.indent < item.content {
            i = next
            current = m
          }
          break
        }
        if indent(line) >= item.content {
          let inner = dropIndent(line, upTo: item.content)
          if let open = fence(inner) { inFence = open }
          body.append(inner)
          i += 1
          continue
        }
        if let m = marker(line) {
          if m.ordered == item.ordered, m.symbol == item.symbol { current = m }
          break
        }
        // A lazy continuation of the item's paragraph.
        if startsBlock(line, next: nil) { break }
        body.append(line.trimmingCharacters(in: .whitespaces))
        i += 1
      }
      var task: Bool?
      if let firstLine = body.first {
        for (prefix, ticked) in [("[ ] ", false), ("[x] ", true), ("[X] ", true)] where firstLine.hasPrefix(prefix) {
          task = ticked
          body[0] = String(firstLine.dropFirst(prefix.count))
        }
        if task == nil, ["[ ]", "[x]", "[X]"].contains(firstLine) {
          task = firstLine != "[ ]"
          body[0] = ""
        }
      }
      items.append(Item(task: task, blocks: blocks(body[...])))
    }
    return (.list(ordered: first.ordered, start: first.number, items: items), i)
  }

  // MARK: Splitting long replies

  /// Splits text into parts of at most `limit` UTF-8 bytes. It cuts at a blank line outside code
  /// where it can, else between lines; a code block cut between parts is closed at the end of one
  /// and reopened, with its language, at the start of the next.
  static func split(_ text: String, limit: Int) -> [String] {
    let text = text.replacingOccurrences(of: "\r\n", with: "\n")
    guard text.utf8.count > limit else { return [text] }
    let limit = max(limit, 64)
    // Lines longer than a part on their own are broken first, at a space where there is one.
    var lines: [String] = []
    for line in text.split(separator: "\n", omittingEmptySubsequences: false) {
      lines.append(contentsOf: pieces(String(line), limit: limit / 2))
    }

    var parts: [String] = []
    /// Each line with the code fence open after it, if any.
    var current: [(line: String, open: Fence?)] = []
    var size = 0
    var open: Fence?

    func bytes(_ lines: some Collection<(line: String, open: Fence?)>) -> Int {
      lines.reduce(0) { $0 + $1.line.utf8.count + 1 } - (lines.isEmpty ? 0 : 1)
    }
    func emit(_ lines: some Collection<(line: String, open: Fence?)>, closing: Fence?) {
      var text = lines.map(\.line)
      while let last = text.last, blank(last) { text.removeLast() }
      if let closing { text.append(String(repeating: String(closing.character), count: closing.count)) }
      while let first = text.first, blank(first) { text.removeFirst() }
      if !text.isEmpty { parts.append(text.joined(separator: "\n")) }
    }
    func flush() {
      // The last blank line outside code, if the part before it is at least half full; otherwise
      // cutting inside a code block makes better use of the post than leaving a stub.
      if let cut = current.indices.last(where: { $0 > 0 && blank(current[$0].line) && current[$0].open == nil }),
        bytes(current[..<cut]) >= limit / 2
      {
        emit(current[..<cut], closing: nil)
        current = Array(current[(cut + 1)...])
      } else {
        emit(current, closing: open)
        current = open.map { [(line: $0.opening, open: $0)] } ?? []
      }
      size = bytes(current)
    }

    for line in lines {
      while true {
        let closing = open.map { $0.count + 1 } ?? 0
        let added = (current.isEmpty ? 0 : size + 1) + line.utf8.count
        if added + closing <= limit || current.isEmpty { break }
        let before = current.count
        flush()
        // Reopening a fence alone can't make room; then the line goes in a fresh part as is.
        if current.count >= before { break }
      }
      if let o = open {
        if closes(line, o) { open = nil }
      } else if let f = fence(line) {
        open = f
      }
      current.append((line: line, open: open))
      size = bytes(current)
    }
    emit(current, closing: nil)
    return parts
  }

  /// A line cut into pieces of at most `limit` bytes, at spaces where it can and between
  /// characters otherwise.
  private static func pieces(_ line: String, limit: Int) -> [String] {
    guard line.utf8.count > limit else { return [line] }
    var result: [String] = []
    var rest = Substring(line)
    while rest.utf8.count > limit {
      var end = rest.startIndex
      var used = 0
      var lastSpace: String.Index?
      for index in rest.indices {
        let width = rest[index].utf8.count
        if used + width > limit { break }
        used += width
        end = rest.index(after: index)
        if rest[index] == " " { lastSpace = end }
      }
      if let space = lastSpace, rest.distance(from: rest.startIndex, to: space) > 1 { end = space }
      if end == rest.startIndex { end = rest.index(after: end) }
      result.append(String(rest[..<end]))
      rest = rest[end...]
    }
    if !rest.isEmpty { result.append(String(rest)) }
    return result
  }

  // MARK: Code colours

  enum Token: Equatable { case plain, keyword, string, number, comment }

  /// A light, language-aware pass over code for colouring: comments, strings, numbers and the
  /// common keywords of the language named on the fence. Anything unknown stays plain.
  static func tokens(_ code: String, language: String) -> [(Token, Range<String.Index>)] {
    let lang = language.lowercased()
    let keywords = Self.keywords(for: lang)
    let hashComments = ["python", "py", "ruby", "rb", "sh", "bash", "zsh", "shell", "console", "yaml", "yml", "toml",
      "r", "perl", "make", "makefile", "dockerfile", "powershell", "ps1"].contains(lang)
    let slashComments = !["python", "py", "yaml", "yml", "toml", "sh", "bash", "zsh", "shell", "console", "html", "xml",
      "markdown", "md", "json", "text", "txt", "sql"].contains(lang)
    let dashComments = ["sql", "lua", "haskell", "hs"].contains(lang)
    var result: [(Token, Range<String.Index>)] = []
    var i = code.startIndex
    var plainStart = i
    func push(_ token: Token, _ end: String.Index) {
      if plainStart < i { result.append((.plain, plainStart..<i)) }
      result.append((token, i..<end))
      i = end
      plainStart = end
    }
    func rest(_ prefix: String) -> Bool { code[i...].hasPrefix(prefix) }
    while i < code.endIndex {
      let c = code[i]
      if (slashComments && rest("//")) || (hashComments && c == "#") || (dashComments && rest("--")) {
        push(.comment, code[i...].firstIndex(of: "\n") ?? code.endIndex)
      } else if slashComments && rest("/*") {
        let from = code.index(i, offsetBy: 2)
        push(.comment, code[from...].range(of: "*/")?.upperBound ?? code.endIndex)
      } else if c == "\"" || c == "'" || c == "`" {
        // An apostrophe inside a word (don't) isn't a string.
        if c == "'", i > code.startIndex, code[code.index(before: i)].isLetter, lang != "sql" {
          i = code.index(after: i)
          continue
        }
        var j = code.index(after: i)
        while j < code.endIndex, code[j] != c, code[j] != "\n" || c == "`" {
          if code[j] == "\\" { j = code.index(after: j); if j == code.endIndex { break } }
          j = code.index(after: j)
        }
        // Through the closing quote; an unclosed string ends before the line break.
        push(.string, j < code.endIndex && code[j] == c ? code.index(after: j) : j)
      } else if c.isNumber, i == code.startIndex || !(code[code.index(before: i)].isLetter || code[code.index(before: i)] == "_") {
        var j = i
        while j < code.endIndex, code[j].isHexDigit || code[j] == "." || code[j] == "_" || code[j] == "x" { j = code.index(after: j) }
        push(.number, j)
      } else if c.isLetter || c == "_" {
        var j = i
        while j < code.endIndex, code[j].isLetter || code[j].isNumber || code[j] == "_" { j = code.index(after: j) }
        let word = code[i..<j]
        if keywords.contains(lang == "sql" ? word.lowercased() : String(word)) {
          push(.keyword, j)
        } else {
          i = j
        }
      } else {
        i = code.index(after: i)
      }
    }
    if plainStart < code.endIndex { result.append((.plain, plainStart..<code.endIndex)) }
    return result
  }

  private static func keywords(for language: String) -> Set<String> {
    switch language {
    case "swift":
      ["let", "var", "func", "struct", "class", "enum", "protocol", "extension", "if", "else", "guard", "return",
       "for", "in", "while", "switch", "case", "default", "import", "self", "Self", "nil", "true", "false", "try",
       "throw", "throws", "async", "await", "private", "public", "static", "some", "any", "init", "where", "do", "catch"]
    case "rust", "rs":
      ["fn", "let", "mut", "pub", "struct", "enum", "impl", "trait", "use", "mod", "match", "if", "else", "for",
       "in", "while", "loop", "return", "self", "Self", "true", "false", "async", "await", "move", "ref", "const",
       "static", "where", "crate", "super", "dyn", "type", "unsafe", "Some", "None", "Ok", "Err"]
    case "python", "py":
      ["def", "class", "return", "if", "elif", "else", "for", "while", "in", "import", "from", "as", "with", "try",
       "except", "finally", "raise", "lambda", "yield", "None", "True", "False", "and", "or", "not", "is", "pass",
       "break", "continue", "async", "await", "self"]
    case "kotlin", "kt":
      ["fun", "val", "var", "class", "object", "interface", "if", "else", "when", "for", "while", "return", "import",
       "package", "null", "true", "false", "private", "public", "override", "suspend", "data", "this", "in", "is"]
    case "go", "golang":
      ["func", "package", "import", "var", "const", "type", "struct", "interface", "if", "else", "for", "range",
       "return", "go", "defer", "chan", "map", "switch", "case", "default", "nil", "true", "false"]
    case "sh", "bash", "zsh", "shell", "console", "powershell", "ps1":
      ["if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "case", "esac", "function", "return",
       "export", "local", "echo", "cd", "sudo"]
    case "sql":
      ["select", "from", "where", "insert", "into", "values", "update", "set", "delete", "create", "table", "join",
       "left", "right", "inner", "on", "group", "by", "order", "limit", "and", "or", "not", "null", "as", "with"]
    case "json":
      ["true", "false", "null"]
    case "javascript", "js", "typescript", "ts", "jsx", "tsx", "svelte":
      ["const", "let", "var", "function", "return", "if", "else", "for", "while", "of", "in", "import", "export",
       "from", "class", "new", "this", "async", "await", "try", "catch", "throw", "null", "undefined", "true",
       "false", "interface", "type", "extends", "default", "switch", "case"]
    case "c", "cpp", "c++", "objc", "java", "csharp", "cs":
      ["int", "char", "void", "return", "if", "else", "for", "while", "struct", "class", "public", "private",
       "static", "const", "new", "null", "true", "false", "include", "using", "namespace", "switch", "case"]
    default:
      []
    }
  }
}
