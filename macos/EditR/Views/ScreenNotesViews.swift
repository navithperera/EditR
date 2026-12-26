import SwiftUI

/// The notes over the main display: an outline around each thing, a line, and the words beside it.
struct ScreenNotesView: View {
  let notes: [ScreenNotes.Note]
  /// Where notes may go: the display without the menu bar and Dock, in the display's own points.
  let area: CGRect

  /// EditR's banner and approvals sit at the top middle; notes keep clear of it.
  static func banner(in area: CGRect) -> CGRect { CGRect(x: area.midX - 280, y: area.minY, width: 560, height: 130) }

  var body: some View {
    let boxes = ScreenNotes.layout(notes.map { ($0.target, ScreenNotes.boxSize($0.text)) }, in: area, banner: Self.banner(in: area))
    ZStack(alignment: .topLeading) {
      ForEach(Array(zip(notes, boxes)), id: \.0.id) { note, box in
        outline(note.target.insetBy(dx: -5, dy: -5), box, note.mine ? .blue : .orange)
      }
      ForEach(Array(zip(notes, boxes)), id: \.0.id) { note, box in
        card(note).frame(width: box.width, height: box.height).position(x: box.midX, y: box.midY)
      }
    }
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    .ignoresSafeArea()
  }

  private func outline(_ ring: CGRect, _ box: CGRect, _ color: Color) -> some View {
    // The line runs from the box's edge to the outline's, along the shortest way between them.
    func nearest(_ value: CGFloat, _ low: CGFloat, _ high: CGFloat) -> CGFloat { min(max(value, low), high) }
    let from = CGPoint(x: nearest(ring.midX, box.minX, box.maxX), y: nearest(ring.midY, box.minY, box.maxY))
    let to = CGPoint(x: nearest(from.x, ring.minX, ring.maxX), y: nearest(from.y, ring.minY, ring.maxY))
    return ZStack {
      RoundedRectangle(cornerRadius: 8, style: .continuous).path(in: ring).stroke(.white.opacity(0.9), lineWidth: 5)
      RoundedRectangle(cornerRadius: 8, style: .continuous).path(in: ring).stroke(color, lineWidth: 3)
      Path { $0.move(to: from); $0.addLine(to: to) }.stroke(color, style: StrokeStyle(lineWidth: 3, lineCap: .round))
    }
  }

  private func card(_ note: ScreenNotes.Note) -> some View {
    let color: Color = note.mine ? .blue : .orange
    return HStack(alignment: .top, spacing: 9) {
      Text(note.label).font(.system(size: 12, weight: .bold, design: .rounded)).foregroundStyle(.white)
        .frame(width: 22, height: 22).background(color, in: Circle())
      VStack(alignment: .leading, spacing: 3) {
        if !note.text.isEmpty {
          Text(note.text).font(.system(size: 13, weight: .medium)).foregroundStyle(.primary).fixedSize(horizontal: false, vertical: true)
        }
        // Always there, so a note can't pass for a message from macOS or the app under it.
        Text(note.mine ? "Your mark" : "Note from \(note.author)").font(.system(size: 10)).foregroundStyle(.secondary).lineLimit(1)
          .frame(minHeight: note.text.isEmpty ? 22 : nil)
      }
      Spacer(minLength: 0)
    }
    .padding(.horizontal, 10).padding(.vertical, note.text.isEmpty ? 6 : 9)
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: note.text.isEmpty ? .leading : .topLeading)
    .background(Color(nsColor: .windowBackgroundColor), in: RoundedRectangle(cornerRadius: 11, style: .continuous))
    .overlay { RoundedRectangle(cornerRadius: 11, style: .continuous).strokeBorder(color, lineWidth: 1.5) }
    .compositingGroup()
    .shadow(color: .black.opacity(0.28), radius: 7, y: 2)
  }
}

/// The way out of the notes: how many there are, and a button that clears them.
struct ScreenNotesBar: View {
  @ObservedObject var notes = ScreenNotes.shared
  @Environment(\.theme) private var theme
  var body: some View {
    HStack(spacing: 10) {
      Image(systemName: "text.bubble.fill").foregroundStyle(theme.barAccent)
      Text(notes.notes.count == 1 ? "1 note on screen" : "\(notes.notes.count) notes on screen").foregroundStyle(theme.barInk).bold()
      Button { ScreenMarks.shared.forget(); notes.clear() } label: {
        Text("Clear").font(.system(size: 12, weight: .semibold)).foregroundStyle(theme.barButton.ink)
          .padding(.horizontal, 12).padding(.vertical, 5).background(theme.barButton.fill, in: theme.barButtonShape).contentShape(Rectangle())
      }
      .buttonStyle(.plain).help("Remove the notes. ⌃⌥Esc does too.")
    }
    .font(.system(size: 12))
    .padding(.leading, 14).padding(.trailing, 6).padding(.vertical, 6)
    .liveBar()
    .fixedSize()
  }
}

/// Where the owner types about what they just marked; in Live they can talk instead.
struct MarkField: View {
  let letter: String
  let live: Bool
  let send: (String) -> Void
  let cancel: () -> Void
  @State private var text = ""
  @FocusState private var focused: Bool
  var body: some View {
    HStack(spacing: 8) {
      Text(letter).font(.system(size: 12, weight: .bold, design: .rounded)).foregroundStyle(.white)
        .frame(width: 22, height: 22).background(.blue, in: Circle())
      TextField(live ? "Type a note, or just talk" : "What about this?", text: $text)
        .textFieldStyle(.plain).font(.system(size: 13)).focused($focused).onSubmit { send(text) }
      Button("Send", systemImage: "arrow.up.circle.fill") { send(text) }
        .labelStyle(.iconOnly).buttonStyle(.plain).font(.system(size: 18)).foregroundStyle(.blue)
        .disabled(text.allSatisfy(\.isWhitespace)).help("Send (Return)")
      Button("Remove This Mark", systemImage: "xmark") { cancel() }
        .labelStyle(.iconOnly).buttonStyle(.plain).foregroundStyle(.secondary).help("Remove this mark (Esc)")
    }
    .padding(10).frame(width: 340)
    .background(Color(nsColor: .windowBackgroundColor), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    .overlay { RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(.blue, lineWidth: 1.5) }
    .onAppear { focused = true }
    .onExitCommand(perform: cancel)
  }
}
