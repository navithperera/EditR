import SwiftUI

/// A chat message's text, formatted as Claude Desktop shows it: AIs' replies as Markdown, with
/// headings, lists, quotes, tables and code blocks you can copy; the owner's own messages exactly
/// as typed, apart from fenced code. Links open in the browser and [[wikilinks]] open the note.
struct ChatMessageBody: View {
  let blocks: [ChatMarkdown.Block]
  /// On the accent colour, as the owner's bubble is: text and code blocks are drawn for it.
  let onAccent: Bool

  init(text: String, markdown: Bool, onAccent: Bool) {
    blocks = markdown ? ChatMarkdown.blocks(text) : ChatMarkdown.plainBlocks(text)
    self.onAccent = onAccent
  }

  var body: some View {
    ChatBlocks(blocks: blocks, onAccent: onAccent)
      .environment(
        \.openURL,
        OpenURLAction { url in
          switch url.scheme?.lowercased() {
          case "http", "https", "mailto":
            return .systemAction
          case "editr":
            let target = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first?.value ?? ""
            let brain = Brain.shared
            if let note = brain.notes.first(where: {
              $0.path == target || $0.path == target + ".md" || $0.title == target
                || ($0.path as NSString).lastPathComponent == target + ".md"
            }) {
              brain.openNote(note.path)
            }
            return .handled
          default:
            return .discarded
          }
        })
  }
}

private struct ChatBlocks: View {
  let blocks: [ChatMarkdown.Block]
  let onAccent: Bool
  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in
        ChatBlockView(block: block, onAccent: onAccent)
      }
    }
  }
}

private struct ChatBlockView: View {
  let block: ChatMarkdown.Block
  let onAccent: Bool
  @Environment(\.theme) private var theme

  var body: some View {
    switch block {
    case .plain(let text):
      Text(verbatim: text).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
    case .paragraph(let text):
      Text(inline(text)).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
    case .heading(let level, let text):
      Text(inline(text))
        .editrFont(level == 1 ? .title3 : level == 2 ? .headline : .subheadline, weight: .semibold)
        .textSelection(.enabled)
        .padding(.top, level <= 2 ? 4 : 2)
    case .code(let language, let text):
      ChatCodeBlock(language: language, code: text, onAccent: onAccent)
    case .quote(let inner):
      HStack(alignment: .top, spacing: 10) {
        RoundedRectangle(cornerRadius: 1.5).fill(.secondary.opacity(0.5)).frame(width: 3)
        ChatBlocks(blocks: inner, onAccent: onAccent).foregroundStyle(.secondary)
      }.fixedSize(horizontal: false, vertical: true)
    case .list(let ordered, let start, let items):
      VStack(alignment: .leading, spacing: 4) {
        ForEach(Array(items.enumerated()), id: \.offset) { n, item in
          HStack(alignment: .firstTextBaseline, spacing: 6) {
            Group {
              if let done = item.task {
                Image(systemName: done ? "checkmark.square.fill" : "square").foregroundStyle(done ? Color.accentColor : .secondary)
              } else {
                Text(verbatim: ordered ? "\(start + n)." : "•").monospacedDigit()
              }
            }.frame(minWidth: ordered ? 18 : 10, alignment: .trailing)
            ChatBlocks(blocks: item.blocks, onAccent: onAccent)
          }
        }
      }
    case .table(let header, let alignments, let rows):
      ScrollView(.horizontal, showsIndicators: false) {
        Grid(alignment: .leading, horizontalSpacing: 14, verticalSpacing: 6) {
          GridRow {
            ForEach(Array(header.enumerated()), id: \.offset) { column, cell in
              Text(inline(cell)).fontWeight(.semibold).gridColumnAlignment(alignment(alignments[column]))
            }
          }
          Divider()
          ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
            GridRow {
              ForEach(Array(row.enumerated()), id: \.offset) { _, cell in Text(inline(cell)) }
            }
          }
        }.textSelection(.enabled).padding(.vertical, 2)
      }
    case .rule:
      Divider().padding(.vertical, 2)
    }
  }

  private func alignment(_ a: ChatMarkdown.Alignment) -> HorizontalAlignment {
    switch a {
    case .leading: .leading
    case .center: .center
    case .trailing: .trailing
    }
  }

  /// Inline Markdown: bold, italics, strikethrough, code and links. Links other than web, mail and
  /// EditR's own note links are shown as text.
  private func inline(_ text: String) -> AttributedString {
    let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
    var value = (try? AttributedString(markdown: Self.wikilinked(text), options: options)) ?? AttributedString(text)
    let mono = theme.isNative
      ? Font.system(.body, design: .monospaced)
      : .custom(BundledFonts.mono, size: Theme.size(.body) * 0.94, relativeTo: .body)
    for run in value.runs {
      if run.inlinePresentationIntent?.contains(.code) == true {
        value[run.range].font = mono
        value[run.range].backgroundColor = onAccent ? Color.black.opacity(0.18) : Color.secondary.opacity(0.14)
      }
      if let link = run.link {
        if ["http", "https", "mailto", "editr"].contains(link.scheme?.lowercased() ?? "") {
          if !onAccent { value[run.range].foregroundColor = theme.primary }
          value[run.range].underlineStyle = onAccent ? .single : nil
        } else {
          value[run.range].link = nil
        }
      }
    }
    return value
  }

  /// [[Note]] and [[Note|label]] as links EditR opens itself.
  static func wikilinked(_ text: String) -> String {
    guard text.contains("[["), let regex = try? NSRegularExpression(pattern: "\\[\\[([^\\]\\n]+)\\]\\]") else { return text }
    var value = text
    for hit in regex.matches(in: text, range: NSRange(text.startIndex..., in: text)).reversed() {
      let key = (text as NSString).substring(with: hit.range(at: 1)).components(separatedBy: "|")
      var url = URLComponents()
      url.scheme = "editr"
      url.host = "note"
      url.queryItems = [URLQueryItem(name: "path", value: key[0])]
      if let range = Range(hit.range, in: value), let link = url.url {
        value.replaceSubrange(range, with: "[\(key.last ?? key[0])](\(link.absoluteString))")
      }
    }
    return value
  }
}

/// A fenced code block: the language and a Copy button above, the code in monospace with light
/// colouring below, scrolling sideways rather than wrapping.
private struct ChatCodeBlock: View {
  let language: String
  let code: String
  let onAccent: Bool
  @Environment(\.theme) private var theme
  @State private var copied = false

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      HStack {
        Text(language.isEmpty ? "Code" : language).editrFont(.caption).foregroundStyle(.secondary)
        Spacer(minLength: 12)
        Button {
          NSPasteboard.general.clearContents()
          NSPasteboard.general.setString(code, forType: .string)
          copied = true
          Task {
            try? await Task.sleep(for: .seconds(1.5))
            copied = false
          }
        } label: {
          Label(copied ? "Copied" : "Copy", systemImage: copied ? "checkmark" : "doc.on.doc")
        }
        .buttonStyle(.borderless).editrFont(.caption).foregroundStyle(.secondary)
        .help("Copy the code")
      }
      .padding(.horizontal, 10).padding(.vertical, 5)
      Rectangle().fill(onAccent ? Color.white.opacity(0.2) : theme.hairline).frame(height: 1)
      ScrollView(.horizontal) {
        Text(colored)
          .editrMono(.callout)
          .textSelection(.enabled)
          .fixedSize(horizontal: true, vertical: true)
          .padding(10)
      }
    }
    .foregroundStyle(onAccent ? Color.white : Color.primary)
    .background(
      onAccent ? AnyShapeStyle(Color.black.opacity(0.2)) : AnyShapeStyle(Color(nsColor: .textBackgroundColor).opacity(0.7)),
      in: RoundedRectangle(cornerRadius: 8, style: .continuous)
    )
    .overlay {
      RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(onAccent ? Color.white.opacity(0.2) : theme.hairline)
    }
  }

  private var colored: AttributedString {
    var value = AttributedString()
    for (token, range) in ChatMarkdown.tokens(code, language: language) {
      var piece = AttributedString(code[range])
      if !onAccent {
        switch token {
        case .plain: break
        case .keyword: piece.foregroundColor = Color(nsColor: .systemPink)
        case .string: piece.foregroundColor = Color(nsColor: .systemRed)
        case .number: piece.foregroundColor = Color(nsColor: .systemBlue)
        case .comment: piece.foregroundColor = Color(nsColor: .secondaryLabelColor)
        }
      } else if token == .comment {
        piece.foregroundColor = Color.white.opacity(0.7)
      }
      value += piece
    }
    return value
  }
}
