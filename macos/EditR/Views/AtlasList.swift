import SwiftUI

/// The Atlas as a readable outline, as EditR for Android shows it: a page per kind of memory
/// (All, Profile, Projects, Knowledge, Journal), newest first. All starts with the memory map's
/// categories, which open in place to their branches and memories.
struct AtlasList: View {
  @EnvironmentObject private var brain: Brain
  @Environment(\.accessibilityReduceMotion) private var reduced
  @Environment(\.theme) private var theme
  @AppStorage("atlasListKind") private var kind = ""
  @State private var map: [MapNode] = []
  /// Selects a memory, as clicking one does in the other views.
  let select: (String) -> Void
  /// Opens a note at a section, as the Map view does for a branch's statements.
  let openSection: (String, String?) -> Void
  var compact = false

  private var shown: [NoteRow] {
    brain.notes.filter { kind.isEmpty || $0.type == kind }.sorted { $0.updated > $1.updated }
  }

  var body: some View {
    let shown = self.shown
    VStack(alignment: .leading, spacing: 0) {
      ScrollView(.horizontal, showsIndicators: false) {
        HStack(spacing: 8) {
          chip("All", key: "")
          ForEach(MemoryKind.all, id: \.self) { chip(MemoryKind.name($0), key: $0) }
        }.padding(.horizontal, compact ? 10 : 16).padding(.vertical, 10)
      }
      ScrollView {
        LazyVStack(alignment: .leading, spacing: compact ? 6 : 10) {
          if kind.isEmpty && !map.isEmpty && !compact {
            eyebrow("Categories")
            ForEach(map, id: \.name) { node in AtlasCategoryCard(node: node, select: select, openSection: openSection) }
            eyebrow("All memories").padding(.top, 8)
          }
          if shown.isEmpty {
            VStack(spacing: 6) {
              Text("No memories here yet").editrFont(.headline)
            }.frame(maxWidth: .infinity).padding(.vertical, 40)
          }
          ForEach(shown) { note in row(note) }
        }
        .padding(.horizontal, compact ? 10 : 16).padding(.bottom, 16)
      }
    }
    .task(id: brain.notes) {
      guard !compact else { return }
      map = (try? await brain.engine.run(["map", "read"] + brain.guardArgs, as: [MapNode].self)) ?? map
    }
  }

  private func chip(_ label: String, key: String) -> some View {
    Button {
      withAnimation(reduced ? nil : theme.animation) { kind = key }
    } label: {
      Text(label).editrFont(.callout, weight: kind == key ? .semibold : nil)
        .editrChip(tint: kind == key ? (key.isEmpty ? theme.primary : theme.kind(key)) : nil)
    }
    .buttonStyle(.plain)
    .accessibilityAddTraits(kind == key ? .isSelected : [])
  }

  private func eyebrow(_ text: String) -> some View {
    Text(text.uppercased()).editrFont(.caption, weight: .semibold).foregroundStyle(.secondary)
      .padding(.leading, 4)
  }

  private func row(_ note: NoteRow) -> some View {
    let selected = brain.selection == note.path
    return Button {
      select(note.path)
    } label: {
      HStack(spacing: 12) {
        Circle().fill(theme.kind(note.type)).frame(width: 10, height: 10)
        VStack(alignment: .leading, spacing: 2) {
          Text(note.title).editrFont(.headline).lineLimit(1)
          if !note.summary.trimmingCharacters(in: .whitespaces).isEmpty && !compact {
            Text(note.summary).editrFont(.footnote).foregroundStyle(.secondary).lineLimit(2)
          }
        }
        Spacer(minLength: 8)
        Image(systemName: "chevron.right").foregroundStyle(.secondary).editrFont(.footnote)
      }
      .frame(maxWidth: .infinity, alignment: .leading)
      .contentShape(Rectangle())
      .editrCard(padding: compact ? 10 : 14, accented: selected)
    }
    .buttonStyle(.plain)
    .help(note.path)
  }
}

/// A category of the memory map, opened in place to its branches and memories.
private struct AtlasCategoryCard: View {
  let node: MapNode
  let select: (String) -> Void
  let openSection: (String, String?) -> Void
  @State private var expanded = false
  @Environment(\.accessibilityReduceMotion) private var reduced
  @Environment(\.theme) private var theme

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      Button {
        withAnimation(reduced ? nil : theme.animation) { expanded.toggle() }
      } label: {
        HStack {
          VStack(alignment: .leading, spacing: 2) {
            Text(node.name).editrFont(.headline)
            Text(Self.counts(node)).editrFont(.footnote).foregroundStyle(.secondary)
          }
          Spacer()
          Image(systemName: "chevron.down").foregroundStyle(.secondary)
            .rotationEffect(.degrees(expanded ? 180 : 0))
        }
        .padding(16)
        .contentShape(Rectangle())
      }
      .buttonStyle(.plain)
      .accessibilityLabel("\(node.name), \(Self.counts(node))")
      .accessibilityHint(expanded ? "Collapses the category" : "Expands the category")
      if expanded { AtlasBranch(node: node, depth: 0, select: select, openSection: openSection) }
    }
    .editrCard(padding: 0)
  }

  /// "3 notes · 12 statements", or "Empty".
  static func counts(_ node: MapNode) -> String {
    func notes(_ n: MapNode) -> Int { n.notes.count + n.children.map(notes).reduce(0, +) }
    func statements(_ n: MapNode) -> Int {
      n.statements.reduce(0) { $0 + $1.count } + n.children.map(statements).reduce(0, +)
    }
    let parts = [(notes(node), "note"), (statements(node), "statement")].filter { $0.0 > 0 }
      .map { "\($0.0) \($0.1)\($0.0 == 1 ? "" : "s")" }
    return parts.isEmpty ? "Empty" : parts.joined(separator: " · ")
  }
}

private struct AtlasBranch: View {
  @Environment(\.theme) private var theme
  let node: MapNode
  let depth: Int
  let select: (String) -> Void
  let openSection: (String, String?) -> Void

  var body: some View {
    let indent = CGFloat(16 + depth * 16)
    VStack(alignment: .leading, spacing: 0) {
      ForEach(node.statements, id: \.self) { group in
        Divider()
        line(indent: indent, color: theme.kind(group.path.hasPrefix("profile") ? "profile" : "knowledge")) {
          openSection(group.path, group.section)
        } content: {
          VStack(alignment: .leading, spacing: 1) {
            Text(group.section).editrFont(.body).lineLimit(1)
            Text("\(group.count) \(group.count == 1 ? "statement" : "statements") in \(((group.path as NSString).lastPathComponent as NSString).deletingPathExtension)")
              .editrFont(.caption).foregroundStyle(.secondary)
          }
        }
      }
      ForEach(node.notes) { note in
        Divider()
        line(indent: indent, color: theme.kind(note.kind)) { select(note.path) } content: {
          Text(note.title).editrFont(.body).lineLimit(1)
        }
      }
      ForEach(node.children, id: \.name) { child in
        Divider()
        Text(child.name.uppercased()).editrFont(.caption, weight: .semibold).foregroundStyle(.secondary)
          .padding(.leading, indent).padding(.top, 12).padding(.bottom, 2)
        AtlasBranch(node: child, depth: depth + 1, select: select, openSection: openSection)
      }
    }
  }

  private func line(
    indent: CGFloat, color: Color, action: @escaping () -> Void, @ViewBuilder content: () -> some View
  ) -> some View {
    Button(action: action) {
      HStack(spacing: 10) {
        Circle().fill(color).frame(width: 8, height: 8)
        content()
        Spacer(minLength: 8)
        Image(systemName: "chevron.right").foregroundStyle(.secondary).editrFont(.footnote)
      }
      .padding(.leading, indent).padding(.trailing, 16).padding(.vertical, 10)
      .contentShape(Rectangle())
    }
    .buttonStyle(.plain)
  }
}
