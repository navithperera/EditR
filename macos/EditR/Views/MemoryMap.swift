import SwiftUI

/// One node of the memory map, as the engine builds it from the vault's Markdown.
struct MapNode: Decodable, Hashable, Sendable {
  struct Group: Decodable, Hashable, Sendable {
    let path, section: String
    let sub: String?
    let count: Int
  }
  struct Note: Decodable, Hashable, Sendable, Identifiable {
    let path, title, kind: String
    let placed: Bool
    var id: String { path }
  }
  let name: String
  let statements: [Group]
  let notes: [Note]
  let children: [MapNode]
}

/// A radial layout: the owner at the centre, then categories, branches and memories outward.
private struct MapLayout {
  enum Kind: Hashable {
    case root
    case branch([String])
    case note(MapNode.Note, [String])
    case statements(MapNode.Group, [String])
  }
  struct Item {
    let kind: Kind
    let label: String
    let depth: Int
    let angle: Double
    let parent: Int?
    let category: Int
    let count: Int
  }
  var items: [Item] = []
  var depth = 1

  init(nodes: [MapNode]) {
    items.append(Item(kind: .root, label: "You", depth: 0, angle: 0, parent: nil, category: -1, count: 0))
    func weight(_ n: MapNode) -> Double {
      max(1, Double(n.statements.count + n.notes.count) + n.children.map(weight).reduce(0, +))
    }
    let total = nodes.map(weight).reduce(0, +)
    var start = -Double.pi / 2
    for (c, node) in nodes.enumerated() {
      // Each category gets a slice proportional to how much it holds, with a small gap.
      let span = 2 * Double.pi * weight(node) / max(total, 1)
      place(node, path: [node.name], depth: 1, from: start + span * 0.04, to: start + span * 0.96, parent: 0, category: c)
      start += span
    }
  }
  private mutating func place(
    _ node: MapNode, path: [String], depth: Int, from: Double, to: Double, parent: Int, category: Int
  ) {
    self.depth = max(self.depth, depth + 1)
    let count = node.statements.reduce(0) { $0 + $1.count } + node.notes.count
    items.append(
      Item(
        kind: .branch(path), label: node.name, depth: depth, angle: (from + to) / 2, parent: parent,
        category: category, count: count))
    let me = items.count - 1
    func weight(_ n: MapNode) -> Double {
      max(1, Double(n.statements.count + n.notes.count) + n.children.map(weight).reduce(0, +))
    }
    let leaves = node.statements.count + node.notes.count
    let total = Double(leaves) + node.children.map(weight).reduce(0, +)
    var at = from
    let step = (to - from) / max(total, 1)
    for group in node.statements {
      // The branch already names the topic, so the bubble only says how much it holds.
      items.append(
        Item(
          kind: .statements(group, path),
          label: "\(group.count) \(group.count == 1 ? "memory" : "memories")", depth: depth + 1,
          angle: at + step / 2, parent: me, category: category, count: group.count))
      at += step
    }
    for note in node.notes {
      items.append(
        Item(
          kind: .note(note, path), label: note.title, depth: depth + 1, angle: at + step / 2,
          parent: me, category: category, count: 1))
      at += step
    }
    for child in node.children {
      let span = step * weight(child)
      place(child, path: path + [child.name], depth: depth + 1, from: at, to: at + span, parent: me, category: category)
      at += span
    }
  }
}

struct MemoryMapView: View {
  @Environment(\.theme) private var theme
  @EnvironmentObject private var brain: Brain
  let accent: Color
  @Binding var zoom: Double
  let openSection: (String, String?) -> Void
  @State private var nodes: [MapNode]
  @State private var layout: MapLayout
  @State private var selected: Int?
  @State private var offset: CGSize = .zero
  @GestureState private var drag: CGSize = .zero
  @GestureState private var pinch: CGFloat = 1
  @State private var renaming = false
  @State private var newName = ""
  @State private var moving: MapNode.Note?
  @State private var destination = ""
  @State private var message = ""
  @Environment(\.colorScheme) private var scheme

  /// `initial` shows a map before the first engine read, and lets previews render without one.
  init(
    accent: Color, zoom: Binding<Double>, initial: [MapNode] = [],
    openSection: @escaping (String, String?) -> Void
  ) {
    self.accent = accent
    _zoom = zoom
    self.openSection = openSection
    _nodes = State(initialValue: initial)
    _layout = State(initialValue: MapLayout(nodes: initial))
  }

  /// Distinct hues in order, so neighbouring categories never share a colour family.
  private static let palette: [Color] = [
    .pink, .orange, .yellow, .green, .blue, .purple, .teal, .red, .indigo, .brown, .mint,
  ]
  private func color(_ category: Int) -> Color {
    category < 0 ? accent : Self.palette[category % Self.palette.count]
  }
  private var surface: Color { Color(nsColor: .controlBackgroundColor) }
  /// Every branch path in the map, for the Move to Branch suggestions.
  private var branchPaths: [String] {
    func walk(_ n: MapNode, _ prefix: [String]) -> [String] {
      let path = prefix + [n.name]
      return [path.joined(separator: " / ")] + n.children.flatMap { walk($0, path) }
    }
    return nodes.filter { $0.name != "Preferences" }.flatMap { walk($0, []) }
  }

  private func position(_ item: MapLayout.Item, in size: CGSize) -> CGPoint {
    let scale = min(size.width, size.height) * 0.44 * zoom * pinch
    let r = Double(item.depth) / Double(max(layout.depth, 1)) * scale
    return CGPoint(
      x: size.width / 2 + offset.width + drag.width + r * cos(item.angle),
      y: size.height / 2 + offset.height + drag.height + r * sin(item.angle))
  }
  private func radius(_ item: MapLayout.Item) -> Double {
    switch item.kind {
    case .root: 20
    case .branch: item.depth == 1 ? 13 : 9
    case .note: 5.5
    case .statements: 7
    }
  }
  private func nearest(_ point: CGPoint, _ size: CGSize) -> Int? {
    layout.items.indices.compactMap { i -> (Int, Double)? in
      let p = position(layout.items[i], in: size)
      let d = hypot(p.x - point.x, p.y - point.y)
      return d <= radius(layout.items[i]) + 8 ? (i, d) : nil
    }.min { $0.1 < $1.1 }?.0
  }

  func load() async {
    do {
      let fresh = try await brain.engine.run(["map", "read"] + brain.guardArgs, as: [MapNode].self)
      if fresh != nodes {
        nodes = fresh
        layout = MapLayout(nodes: fresh)
        selected = nil
      }
    } catch { message = error.localizedDescription }
  }

  var body: some View {
    GeometryReader { geometry in
      Canvas { ctx, size in draw(&ctx, size) }
        .contentShape(Rectangle())
        .gesture(
          SpatialTapGesture().onEnded { selected = nearest($0.location, geometry.size) }
        )
        .simultaneousGesture(
          DragGesture(minimumDistance: 3).updating($drag) { v, s, _ in s = v.translation }
            .onEnded { offset.width += $0.translation.width; offset.height += $0.translation.height }
        )
        .simultaneousGesture(
          MagnifyGesture().updating($pinch) { v, s, _ in s = v.magnification }
            .onEnded { zoom = min(6, max(0.4, zoom * $0.magnification)) }
        )
        .accessibilityElement()
        .accessibilityLabel("Memory map with \(nodes.count) categories")
    }
    .overlay(alignment: .topTrailing) { organizeButton.padding(12) }
    .overlay(alignment: .bottom) {
      if let i = selected, layout.items.indices.contains(i) { detail(layout.items[i]).padding(12) }
    }
    .task(id: brain.notes) { await load() }
    .alert("Rename Branch", isPresented: $renaming) {
      TextField("Name", text: $newName)
      Button("Rename") { Task { await rename() } }
      Button("Cancel", role: .cancel) {}
    } message: {
      Text("Renames it everywhere: in your profile and in every note on this branch.")
    }
    .sheet(item: $moving) { note in moveSheet(note) }
  }

  // MARK: Drawing

  private func draw(_ ctx: inout GraphicsContext, _ size: CGSize) {
    let items = layout.items
    guard items.count > 1 else { return }
    let points = items.map { position($0, in: size) }
    let center = points[0]
    let gap = min(size.width, size.height) * 0.44 * zoom * pinch / Double(max(layout.depth, 1))
    // Curved links that leave each parent outward and arrive at the child from the centre.
    for (i, item) in items.enumerated() {
      guard let p = item.parent else { continue }
      let parent = items[p]
      let out = CGPoint(
        x: points[p].x + (p == 0 ? 0 : cos(parent.angle) * gap * 0.45),
        y: points[p].y + (p == 0 ? 0 : sin(parent.angle) * gap * 0.45))
      let inward = CGPoint(
        x: points[i].x - cos(item.angle) * gap * 0.45, y: points[i].y - sin(item.angle) * gap * 0.45)
      var path = Path()
      path.move(to: points[p])
      path.addCurve(to: points[i], control1: out, control2: inward)
      let lit = selected.map { $0 == i || $0 == p } ?? false
      let width: Double = item.depth == 1 ? 3 : item.depth == 2 ? 2 : 1.2
      ctx.stroke(
        path, with: .color(color(item.category).opacity(lit ? 0.95 : 0.5)),
        style: StrokeStyle(lineWidth: lit ? width + 1 : width, lineCap: .round))
    }
    var taken: [CGRect] = []
    for (i, item) in items.enumerated() {
      let p = points[i]
      let r = radius(item)
      let tint = color(item.category)
      let disc = CGRect(x: p.x - r, y: p.y - r, width: 2 * r, height: 2 * r)
      if selected == i {
        ctx.fill(Path(ellipseIn: disc.insetBy(dx: -7, dy: -7)), with: .color(tint.opacity(0.22)))
        ctx.stroke(Path(ellipseIn: disc.insetBy(dx: -3, dy: -3)), with: .color(tint), lineWidth: 2)
      }
      switch item.kind {
      case .root:
        ctx.fill(Path(ellipseIn: disc), with: .color(accent))
      case .branch:
        ctx.fill(Path(ellipseIn: disc), with: .color(tint.opacity(item.depth == 1 ? 1 : 0.8)))
      case .note(let note, _):
        ctx.fill(Path(ellipseIn: disc), with: .color(theme.kind(note.kind)))
      case .statements:
        // A small stack of cards: these are statements inside a profile or preferences note.
        let card = CGRect(x: p.x - r, y: p.y - r * 0.7, width: 2 * r, height: 1.4 * r)
        ctx.fill(Path(roundedRect: card.offsetBy(dx: 2, dy: -2), cornerRadius: 2.5), with: .color(tint.opacity(0.4)))
        ctx.fill(Path(roundedRect: card, cornerRadius: 2.5), with: .color(tint.opacity(0.9)))
        ctx.stroke(Path(roundedRect: card, cornerRadius: 2.5), with: .color(surface.opacity(0.9)), lineWidth: 1)
        taken.append(card.insetBy(dx: -2, dy: -2))
        continue
      }
      ctx.stroke(Path(ellipseIn: disc), with: .color(surface.opacity(0.9)), lineWidth: 1.2)
      taken.append(disc.insetBy(dx: -2, dy: -2))
    }
    // Labels: the centre and categories always, then branches, then memories where they fit.
    let order = items.indices.sorted { (items[$0].depth, -items[$0].count) < (items[$1].depth, -items[$1].count) }
    for i in order {
      let item = items[i]
      let branch: Bool = { if case .branch = item.kind { true } else { false } }()
      let important = item.depth <= 1 || branch || selected == i || items[i].parent == selected
      let font: Font =
        item.depth == 0
        ? .system(size: 13, weight: .bold)
        : item.depth == 1 ? .system(size: 12.5, weight: .semibold) : .system(size: 10.5, weight: .medium)
      let title = item.label.count > 28 ? String(item.label.prefix(27)) + "…" : item.label
      let text = ctx.resolve(Text(title).font(font).foregroundStyle(item.depth == 0 ? Color.white : .primary))
      let s = text.measure(in: CGSize(width: 260, height: 40))
      let p = points[i]
      if item.depth == 0 {
        ctx.draw(text, at: p)
        continue
      }
      // Labels sit outward from the centre, on the side the branch points to.
      let r = radius(item) + 5
      let w = s.width + 10
      // Labels sit outward from the centre, but flip or shift to stay inside the canvas.
      var right = cos(item.angle) >= 0
      if right && p.x + r + w > size.width - 4 { right = false }
      if !right && p.x - r - w < 4 { right = true }
      var box = CGRect(
        x: right ? p.x + r : p.x - r - w, y: p.y - s.height / 2 - 2, width: w, height: s.height + 4)
      box.origin.x = min(max(box.minX, 4), size.width - 4 - w)
      guard important || !taken.contains(where: { $0.intersects(box) }) else { continue }
      ctx.fill(Path(roundedRect: box, cornerRadius: box.height / 2), with: .color(surface.opacity(0.88)))
      if item.depth == 1 {
        ctx.stroke(
          Path(roundedRect: box, cornerRadius: box.height / 2), with: .color(color(item.category)),
          lineWidth: 1)
      }
      ctx.draw(text, at: CGPoint(x: box.midX, y: box.midY))
      taken.append(box)
    }
    _ = center
  }

  // MARK: Actions

  private var organizeButton: some View {
    Button {
      brain.organizeBranches()
    } label: {
      Label(brain.importing ? "Organizing…" : "Organize Branches", systemImage: "sparkles")
    }
    .editrButton().disabled(brain.importing)
    .help("Use Apple Intelligence to group your memories into categories and branches")
  }

  @ViewBuilder private func detail(_ item: MapLayout.Item) -> some View {
    HStack(spacing: 12) {
      switch item.kind {
      case .root:
        VStack(alignment: .leading, spacing: 2) {
          Text("Your memory map").editrFont(.headline)
          Text("\(nodes.count) categories. Organize Branches groups new memories with Apple Intelligence.")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
      case .branch(let path):
        VStack(alignment: .leading, spacing: 2) {
          Text(path.joined(separator: " › ")).editrFont(.headline)
          Text("\(item.count) \(item.count == 1 ? "memory" : "memories") on this branch")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
        Spacer()
        if !(path.count == 1 && path[0] == "Preferences") {
          Button("Rename…", systemImage: "pencil") {
            newName = path.last ?? ""
            renaming = true
          }
        }
      case .note(let note, let path):
        VStack(alignment: .leading, spacing: 2) {
          Text(note.title).editrFont(.headline).lineLimit(1)
          Text(path.joined(separator: " › ") + (note.placed ? "" : " (default)"))
            .editrFont(.caption).foregroundStyle(.secondary)
        }
        Spacer()
        Button("Move to Branch…", systemImage: "arrow.triangle.branch") {
          destination = note.placed ? path.joined(separator: " / ") : ""
          moving = note
        }
        Button("Open", systemImage: "doc.text") { brain.selection = note.path }
      case .statements(let group, let path):
        VStack(alignment: .leading, spacing: 2) {
          Text(path.joined(separator: " › ") + (group.sub.map { $0 == path.last ? "" : " › " + $0 } ?? ""))
            .editrFont(.headline)
          Text("\(group.count) \(group.count == 1 ? "statement" : "statements") in \(group.path)")
            .editrFont(.caption).foregroundStyle(.secondary)
        }
        Spacer()
        Button("Edit", systemImage: "pencil") {
          openSection(group.path, group.section.isEmpty ? nil : group.section)
        }
      }
    }
    .editrButton()
    .padding(.horizontal, 14).padding(.vertical, 10)
    .frame(maxWidth: 620)
    .controlSurface()
  }

  private func moveSheet(_ note: MapNode.Note) -> some View {
    VStack(alignment: .leading, spacing: 12) {
      Label("Move \(note.title)", systemImage: "arrow.triangle.branch").editrFont(.title3, weight: .bold)
      TextField("Category / Branch", text: $destination, prompt: Text("Academics / MSc"))
        .textFieldStyle(.roundedBorder)
      Text("Existing branches").editrFont(.caption).foregroundStyle(.secondary)
      ScrollView {
        VStack(alignment: .leading, spacing: 4) {
          ForEach(branchPaths, id: \.self) { path in
            Button(path) { destination = path }.buttonStyle(.link)
          }
        }.frame(maxWidth: .infinity, alignment: .leading)
      }.frame(maxHeight: 180)
      HStack {
        Spacer()
        Button("Cancel") { moving = nil }.keyboardShortcut(.cancelAction)
        Button("Move") { Task { await move(note) } }
          .keyboardShortcut(.defaultAction).editrButton(.primary)
          .disabled(destination.trimmingCharacters(in: .whitespaces).isEmpty)
      }
    }.padding(22).frame(width: 420)
  }

  private func run(_ args: [String], _ input: [String: Any]) async -> Bool {
    do {
      let json = String(decoding: try JSONSerialization.data(withJSONObject: input), as: UTF8.self)
      try await brain.engine.execute(args + ["--content-stdin"] + brain.guardArgs, input: json)
      brain.status =
        brain.mode == "direct" ? "Saved to your vault." : "Change sent to the Review Queue."
      await brain.refresh()
      await load()
      return true
    } catch {
      brain.error = error.localizedDescription
      return false
    }
  }
  private func rename() async {
    guard let i = selected, case .branch(let path) = layout.items[i].kind else { return }
    _ = await run(["map", "rename"], ["path": path, "to": newName])
  }
  private func move(_ note: MapNode.Note) async {
    if await run(["map", "apply"], ["notes": [["path": note.path, "branch": destination]]]) {
      moving = nil
    }
  }
}
