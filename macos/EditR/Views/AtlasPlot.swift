import SwiftUI
import simd

enum AtlasLayout: String, CaseIterable {
  case orbit = "Orbit"
  case canopy = "Canopy"
  case clusters = "Clusters"
  case map = "Map"
  case list = "List"
  var symbol: String {
    switch self {
    case .orbit: "globe"
    case .canopy: "tree"
    case .clusters: "circle.hexagongrid"
    case .map: "brain.head.profile"
    case .list: "list.bullet"
    }
  }
  var hint: String {
    switch self {
    case .orbit: "Drag to rotate · Pinch or use the zoom buttons · Click a memory to select it"
    case .canopy: "Each branch grows from the memory it links to · Drag to pan · Click to select"
    case .clusters: "Grouped by memory type · Drag to pan · Click a memory to select it"
    case .map: "Your memories as categories and branches · Drag to pan · Click to rename, move or edit"
    case .list: "Your memories by kind, newest first · Click a memory to select it · Open a category to see its branches"
    }
  }
}

struct AtlasLayoutPicker: View {
  @Binding var layout: AtlasLayout
  var title = "Atlas view"
  var body: some View {
    Picker(title, selection: $layout) {
      ForEach(AtlasLayout.allCases, id: \.self) { item in
        Label(item.rawValue, systemImage: item.symbol).tag(item)
      }
    }.pickerStyle(.segmented)
  }
}

/// Immutable topology and layout. Camera changes reuse it; only projection runs per frame.
struct AtlasGeometry {
  /// One drawn connection per pair of memories. `forward` means `a` links to `b`.
  struct Link {
    let a: Int, b: Int
    var forward: Bool, backward: Bool
    var tree = false
  }
  /// A folder, memory type or shelf. `extent` is a radius (x) or half-size (x, y).
  struct Region {
    let name: String
    let members: [Int]
    let center: SIMD3<Double>
    let extent: SIMD2<Double>
  }
  let layout: AtlasLayout
  let points: [SIMD3<Double>]
  let links: [Link]
  let degree: [Int]
  let neighbours: [[Int]]
  let folders: [Region]
  let clusters: [Region]
  let roots: [Int]
  let shelf: Region?
  let vault: SIMD3<Double>
  /// Topic sections drawn as small branches attached to their note.
  struct Branch {
    let note: Int
    let heading: String
    let count: Int
    let point: SIMD3<Double>
  }
  let branches: [Branch]

  init(
    notes: [NoteRow], links raw: [[String]], layout: AtlasLayout, sections: [AtlasSection] = []
  ) {
    self.layout = layout
    let n = notes.count
    var index: [String: Int] = [:]
    for (i, note) in notes.enumerated() where index[note.path] == nil { index[note.path] = i }
    var list: [Link] = []
    var pairs: [SIMD2<Int>: Int] = [:]
    var degree = Array(repeating: 0, count: n)
    var neighbours = Array(repeating: [Int](), count: n)
    var outgoing = Array(repeating: [Int](), count: n)
    for pair in raw {
      guard pair.count == 2, let s = index[pair[0]], let t = index[pair[1]], s != t else { continue }
      if let k = pairs[SIMD2(min(s, t), max(s, t))] {
        if list[k].a == s { list[k].forward = true } else { list[k].backward = true }
      } else {
        pairs[SIMD2(min(s, t), max(s, t))] = list.count
        list.append(Link(a: s, b: t, forward: true, backward: false))
        degree[s] += 1
        degree[t] += 1
        neighbours[s].append(t)
        neighbours[t].append(s)
      }
      outgoing[s].append(t)
    }
    let rank = degree
    let hubFirst: (Int, Int) -> Bool = { rank[$0] != rank[$1] ? rank[$0] > rank[$1] : $0 < $1 }
    let folderOf = notes.map { ($0.path as NSString).deletingLastPathComponent }
    var locations = Array(repeating: SIMD3<Double>.zero, count: n)
    var clusters: [Region] = []
    var roots: [Int] = []
    var shelf: Region?
    var vault = SIMD3<Double>(0, -0.9, 0)
    var parent = [Int?](repeating: nil, count: n)

    switch layout {
    case .orbit:
      // Each folder claims the free sphere points nearest its anchor, so folders read as caps.
      let sphere = (0..<n).map { Self.fibonacci($0, n) }
      let groups = Dictionary(grouping: 0..<n, by: { folderOf[$0] })
      let names = groups.keys.sorted()
      var taken = Array(repeating: false, count: n)
      let bySize = names.sorted {
        let (a, b) = (groups[$0]!.count, groups[$1]!.count)
        return a != b ? a > b : $0 < $1
      }
      for name in bySize {
        let anchor = Self.fibonacci(names.firstIndex(of: name)!, names.count)
        let free = (0..<n).filter { !taken[$0] }
          .sorted { simd_dot(sphere[$0], anchor) > simd_dot(sphere[$1], anchor) }
        for (member, slot) in zip(groups[name]!.sorted(by: hubFirst), free) {
          locations[member] = sphere[slot]
          taken[slot] = true
        }
      }
    case .clusters, .map, .list:
      let groups = Dictionary(grouping: 0..<n, by: { notes[$0].type })
      let kinds = groups.keys.sorted { MemoryKind.order($0) < MemoryKind.order($1) }
      let largest = Double(groups.values.map(\.count).max() ?? 1)
      let ring = kinds.count > 1 ? 0.55 : 0
      let room = kinds.count > 1 ? ring * sin(.pi / Double(kinds.count)) * 0.94 : 0.8
      for (g, kind) in kinds.enumerated() {
        let members = groups[kind]!.sorted(by: hubFirst)
        let angle = 2 * Double.pi * Double(g) / Double(kinds.count) - .pi / 2
        let center = SIMD3(ring * cos(angle), ring * sin(angle), 0)
        let radius = min(room, 0.11 + 0.3 * sqrt(Double(members.count) / largest))
        for (k, i) in members.enumerated() {
          let r =
            members.count == 1 ? 0 : radius * 0.84 * sqrt((Double(k) + 0.5) / Double(members.count))
          let a = Double(k) * 2.399963
          locations[i] = center + SIMD3(r * cos(a), r * sin(a), 0)
        }
        clusters.append(
          Region(name: kind, members: members, center: center, extent: SIMD2(radius, radius)))
      }
    case .canopy:
      // A link from a child to its parent forms a branch. Breadth-first search picks one parent.
      var children = Array(repeating: [Int](), count: n)
      var hasParent = Array(repeating: false, count: n)
      for child in 0..<n {
        for target in outgoing[child] {
          children[target].append(child)
          hasParent[child] = true
        }
      }
      var level = Array(repeating: 0, count: n)
      var seen = Array(repeating: false, count: n)
      var order: [Int] = []
      var forest: [Int] = []
      func grow(_ root: Int) {
        seen[root] = true
        forest.append(root)
        var queue = [root]
        var head = 0
        while head < queue.count {
          let node = queue[head]
          head += 1
          order.append(node)
          for child in children[node] where !seen[child] {
            seen[child] = true
            parent[child] = node
            level[child] = level[node] + 1
            queue.append(child)
          }
        }
      }
      for i in 0..<n where !hasParent[i] { grow(i) }
      for i in 0..<n where !seen[i] { grow(i) }
      var kids = Array(repeating: [Int](), count: n)
      for node in order { if let p = parent[node] { kids[p].append(node) } }
      var leaves = Array(repeating: 1, count: n)
      for node in order.reversed() where !kids[node].isEmpty {
        leaves[node] = kids[node].reduce(0) { $0 + leaves[$1] }
      }
      // Memories with no links rest on a shelf. Linked roots stay in the canopy row.
      let trees = forest.filter { !kids[$0].isEmpty || rank[$0] > 0 }
      let singles = forest.filter { kids[$0].isEmpty && rank[$0] == 0 }
      roots = trees
      // Tidy tree: every leaf gets one slot; a parent sits above the middle of its leaves.
      var start = Array(repeating: 0.0, count: n)
      var cursor = 0.0
      for root in trees {
        start[root] = cursor
        cursor += Double(leaves[root]) + 0.6
      }
      for node in order where !kids[node].isEmpty {
        var next = start[node]
        for child in kids[node] {
          start[child] = next
          next += Double(leaves[child])
        }
      }
      let width = max(cursor - 0.6, 1)
      let unit = min(1.9 / width, 0.34)
      let deepest = order.lazy.filter { parent[$0] != nil }.map { level[$0] }.max() ?? 0
      // Memories without links rest on a shelf below the branches instead of one long row.
      let perRow =
        singles.isEmpty
        ? 1 : min(singles.count, max(8, Int(ceil(sqrt(Double(singles.count) * 4)))))
      let rows = (singles.count + perRow - 1) / perRow
      let shelfTop = trees.isEmpty ? 0 : Double(deepest) + 1.15
      let span = singles.isEmpty ? Double(deepest) : shelfTop + Double(max(rows - 1, 0)) * 0.55
      let k = span == 0 ? 0 : min(1.45 / span, 0.5)
      let top = -0.58 + (1.45 - span * k) / 2
      vault = SIMD3(0, max(-0.94, top - 0.34), 0)
      for node in order where parent[node] != nil || !kids[node].isEmpty {
        let center = start[node] + Double(leaves[node]) / 2
        locations[node] = SIMD3((center - width / 2) * unit, top + Double(level[node]) * k, 0)
      }
      let shelfUnit = min(1.9 / Double(perRow), 0.22)
      for (j, node) in singles.enumerated() {
        let row = j / perRow
        let inRow = min(perRow, singles.count - row * perRow)
        let x = (Double(j % perRow) - Double(inRow - 1) / 2) * shelfUnit
        locations[node] = SIMD3(x, top + (shelfTop + Double(row) * 0.55) * k, 0)
      }
      if !singles.isEmpty {
        let y0 = top + shelfTop * k
        let y1 = top + (shelfTop + Double(rows - 1) * 0.55) * k
        shelf = Region(
          name: "Unbranched", members: singles, center: SIMD3(0, (y0 + y1) / 2, 0),
          extent: SIMD2(Double(perRow - 1) / 2 * shelfUnit, (y1 - y0) / 2))
      }
      for i in list.indices where parent[list[i].a] == list[i].b || parent[list[i].b] == list[i].a {
        list[i].tree = true
      }
    }
    var folders: [Region] = []
    if layout != .canopy {
      for (name, members) in Dictionary(grouping: 0..<n, by: { folderOf[$0] }) {
        guard members.count > 1, !name.isEmpty, layout == .orbit || name.contains("/") else {
          continue
        }
        var c = members.reduce(SIMD3<Double>.zero) { $0 + locations[$1] } / Double(members.count)
        if layout == .orbit { c = simd_length(c) > 1e-6 ? simd_normalize(c) : SIMD3(0, -1, 0) }
        folders.append(Region(name: name, members: members, center: c, extent: .zero))
      }
      folders.sort { $0.name < $1.name }
    }
    // Branches fan out around their note, outward from the centre so they do not cover links.
    var branches: [Branch] = []
    let bySource = Dictionary(grouping: sections, by: \.path)
    for (path, items) in bySource {
      guard let i = index[path] else { continue }
      let p = locations[i]
      let n = Double(items.count)
      for (k, item) in items.enumerated() {
        let spread = n == 1 ? 0 : (Double(k) / (n - 1) - 0.5)
        let point: SIMD3<Double>
        switch layout {
        case .orbit:
          // A ring in the sphere's tangent plane, pushed slightly outward.
          let normal = simd_length(p) > 1e-6 ? simd_normalize(p) : SIMD3(0, 0, 1)
          let helper = abs(normal.y) < 0.9 ? SIMD3<Double>(0, 1, 0) : SIMD3(1, 0, 0)
          let u = simd_normalize(simd_cross(normal, helper))
          let v = simd_cross(normal, u)
          let angle = 2 * Double.pi * Double(k) / max(n, 1)
          let r = 0.13 + 0.01 * n
          point = simd_normalize(normal + r * (cos(angle) * u + sin(angle) * v)) * 1.06
        case .clusters, .map, .list:
          let out = simd_length(SIMD2(p.x, p.y)) > 1e-6 ? atan2(p.y, p.x) : -Double.pi / 2
          let angle = out + spread * min(Double.pi * 1.4, 0.45 * n)
          let r = 0.09 + 0.004 * n
          point = p + SIMD3(r * cos(angle), r * sin(angle), 0)
        case .canopy:
          point = p + SIMD3(spread * min(0.5, 0.07 * n), 0.13, 0)
        }
        branches.append(Branch(note: i, heading: item.heading, count: item.count, point: point))
      }
    }
    self.branches = branches
    points = locations
    links = list
    self.degree = degree
    self.neighbours = neighbours
    self.folders = folders
    self.clusters = clusters
    self.roots = roots
    self.shelf = shelf
    self.vault = vault
  }

  static func fibonacci(_ i: Int, _ n: Int) -> SIMD3<Double> {
    let y = 1 - 2 * (Double(i) + 0.5) / Double(max(n, 1))
    let r = sqrt(max(0, 1 - y * y))
    let a = Double(i) * .pi * (3 - sqrt(5))
    return SIMD3(r * cos(a), y, r * sin(a))
  }
}

/// Maps layout coordinates to the canvas. Orbit treats the pan as a rotation.
private struct AtlasCamera {
  let size: CGSize, layout: AtlasLayout, zoom: Double, pan: CGSize
  var sphere: Double { min(size.width * 0.42, size.height * 0.40) * zoom }
  var flat: CGSize {
    switch layout {
    case .canopy: CGSize(width: size.width * 0.46 * zoom, height: size.height * 0.44 * zoom)
    default:
      CGSize(
        width: min(size.width, size.height) * 0.47 * zoom,
        height: min(size.width, size.height) * 0.47 * zoom)
    }
  }
  var angles: (Double, Double) { (pan.width * 0.009 + 0.38, pan.height * 0.009 - 0.22) }
  func project(_ v: SIMD3<Double>) -> SIMD3<Double> {
    guard layout == .orbit else {
      let s = flat
      return SIMD3(
        size.width / 2 + v.x * s.width + pan.width, size.height / 2 + v.y * s.height + pan.height,
        0)
    }
    let (a, b) = angles
    let x = v.x * cos(a) + v.z * sin(a)
    let z = v.z * cos(a) - v.x * sin(a)
    let y = v.y * cos(b) - z * sin(b)
    let depth = v.y * sin(b) + z * cos(b)
    let p = 3.8 / (3.8 - depth)
    return SIMD3(size.width / 2 + x * sphere * p, size.height / 2 + y * sphere * p, depth)
  }
}

struct AtlasPlot: View {
  @Environment(\.theme) private var theme
  let notes: [NoteRow], graph: AtlasGeometry
  let folderGuides: Bool
  let selection: String?, accent: Color
  let select: (String?) -> Void
  let openSection: (String,String) -> Void
  @Binding var zoom: Double
  @State private var offset: CGSize = .zero
  @State private var hover: Int?
  @State private var tapped: String?
  @State private var tween: Task<Void, Never>?
  /// Orbit's spin after a drag, slowing to a stop; see `spin(_:)`.
  @State private var coast: Task<Void, Never>?
  @AppStorage("atlasMomentumOn") private var momentumOn = true
  /// How far Orbit carries on after a drag, from 0.1 (light) to 1 (heavy).
  @AppStorage("atlasMomentum") private var momentum = 0.5
  /// Orbit turns the other way from a drag, like scrolling a page, instead of following it.
  @AppStorage("atlasOrbitReversed") private var orbitReversed = false
  @GestureState private var drag: CGSize = .zero
  @GestureState private var pinch: CGFloat = 1
  @Environment(\.colorScheme) private var scheme
  @Environment(\.accessibilityReduceMotion) private var reduceMotion

  private struct Frame {
    var points: [CGPoint], depth: [Double], radius: [Double]
  }
  private var orbit: Bool { graph.layout == .orbit }
  /// A drag as Orbit applies it: reversed when Settings › Atlas says the globe moves the other way.
  private var turn: @Sendable (CGSize) -> CGSize {
    let sign: CGFloat = orbit && orbitReversed ? -1 : 1
    return { CGSize(width: $0.width * sign, height: $0.height * sign) }
  }
  private var surface: Color { Color(nsColor: .controlBackgroundColor) }

  private func camera(_ size: CGSize) -> AtlasCamera {
    AtlasCamera(
      size: size, layout: graph.layout, zoom: zoom * pinch,
      pan: CGSize(width: offset.width + drag.width, height: offset.height + drag.height))
  }
  private func frame(_ cam: AtlasCamera, selected: Int?) -> Frame {
    let n = notes.count
    let base = n <= 60 ? 6.5 : n <= 250 ? 5.0 : n <= 600 ? 3.6 : 2.8
    let growth = n <= 250 ? 1.1 : n <= 600 ? 0.7 : 0.45
    var f = Frame(points: [], depth: [], radius: [])
    f.points.reserveCapacity(n)
    for (i, v) in graph.points.enumerated() {
      let p = cam.project(v)
      f.points.append(CGPoint(x: p.x, y: p.y))
      f.depth.append(p.z)
      var r = base + min(3.5, sqrt(Double(graph.degree[i])) * growth)
      if orbit { r *= 0.8 + 0.2 * p.z }
      if i == selected { r += 2.5 }
      f.radius.append(r)
    }
    return f
  }
  private func nearest(_ point: CGPoint, _ size: CGSize) -> Int? {
    let f = frame(camera(size), selected: nil)
    return f.points.indices.compactMap { i -> (Int, Double)? in
      let d = hypot(f.points[i].x - point.x, f.points[i].y - point.y)
      return d <= max(10, f.radius[i] + 6) ? (i, d - f.depth[i] * 4) : nil
    }.min { $0.1 < $1.1 }?.0
  }

  var body: some View {
    GeometryReader { geometry in
      Canvas { ctx, size in draw(&ctx, camera(size)) }
        .contentShape(Rectangle())
        .gesture(
          SpatialTapGesture().onEnded { event in
            coast?.cancel()
            let cam = camera(geometry.size)
            let parent = nearest(event.location, geometry.size)
            if parent == nil, let branch = graph.branches.filter({ visibleBranch($0) }).min(by: {
              let a = cam.project($0.point), b = cam.project($1.point)
              return hypot(a.x-event.location.x,a.y-event.location.y) < hypot(b.x-event.location.x,b.y-event.location.y)
            }) {
              let p = cam.project(branch.point)
              if hypot(p.x-event.location.x,p.y-event.location.y) <= 11 {
                openSection(notes[branch.note].path,branch.heading); return
              }
            }
            let hit = parent.flatMap {
              notes.indices.contains($0) ? notes[$0].path : nil
            }
            tapped = hit
            select(hit)
          }
        )
        .simultaneousGesture(
          DragGesture(minimumDistance: 3).updating($drag) { [turn] v, s, _ in s = turn(v.translation) }
            // Grabbing a spinning globe stops it, as a hand would.
            .onChanged { _ in coast?.cancel() }
            .onEnded { v in
              tween?.cancel()
              let moved = turn(v.translation)
              offset.width += moved.width
              offset.height += moved.height
              if orbit { spin(turn(v.velocity)) }
            }
        )
        .simultaneousGesture(
          MagnifyGesture().updating($pinch) { v, s, _ in s = v.magnification }
            .onEnded { zoom = min(12, max(0.35, zoom * $0.magnification)) }
        )
        .onContinuousHover { phase in
          switch phase {
          case .active(let point):
            let hit = nearest(point, geometry.size)
            if hit != hover { hover = hit }
          case .ended: hover = nil
          }
        }
        .pointerStyle(
          drag != .zero ? PointerStyle.grabActive : hover != nil ? PointerStyle.link : .grabIdle)
        .onChange(of: selection) { _, value in
          guard let value, value != tapped, let i = notes.firstIndex(where: { $0.path == value })
          else { return }
          focus(on: i, geometry.size)
        }
        .onDisappear {
          tween?.cancel()
          coast?.cancel()
        }
        .onChange(of: graph.layout) { coast?.cancel() }
        .accessibilityElement()
        .accessibilityLabel(
          "Atlas, \(graph.layout.rawValue) view, \(notes.count) memories, \(graph.links.count) connections"
        )
        .accessibilityValue(selection.flatMap { s in notes.first { $0.path == s }?.title } ?? "")
        .accessibilityHint("Select a memory in the Memories list to focus it here.")
    }
  }

  /// Bring a memory chosen elsewhere into view: rotate it to the front, or pan to it.
  private func focus(on i: Int, _ size: CGSize) {
    guard graph.points.indices.contains(i) else { return }
    let cam = camera(size)
    let v = graph.points[i]
    var target = offset
    if orbit {
      let (a0, b0) = cam.angles
      let a = atan2(-v.x, v.z)
      let b = atan2(v.y, sqrt(v.x * v.x + v.z * v.z))
      target.width += remainder(a - a0, 2 * .pi) / 0.009
      target.height += remainder(b - b0, 2 * .pi) / 0.009
    } else {
      let p = cam.project(v)
      let inner = CGRect(origin: .zero, size: size).insetBy(
        dx: size.width * 0.2, dy: size.height * 0.2)
      guard !inner.contains(CGPoint(x: p.x, y: p.y)) else { return }
      target = CGSize(width: -v.x * cam.flat.width, height: -v.y * cam.flat.height)
    }
    tween?.cancel()
    coast?.cancel()
    guard !reduceMotion else {
      offset = target
      return
    }
    let start = offset
    tween = Task { @MainActor in
      for step in 1...18 {
        try? await Task.sleep(for: .milliseconds(14))
        guard !Task.isCancelled else { return }
        let t = 1 - pow(1 - Double(step) / 18, 3)
        offset = CGSize(
          width: start.width + (target.width - start.width) * t,
          height: start.height + (target.height - start.height) * t)
      }
    }
  }

  /// Momentum: let go of Orbit mid-drag and it keeps turning, slowing to a stop; see OrbitCoast.
  private func spin(_ velocity: CGSize) {
    coast?.cancel()
    guard momentumOn, !reduceMotion, var motion = OrbitCoast(velocity: velocity, momentum: momentum)
    else { return }
    coast = Task { @MainActor in
      let clock = ContinuousClock()
      var last = clock.now
      while !Task.isCancelled {
        try? await Task.sleep(for: .milliseconds(8))
        guard !Task.isCancelled else { return }
        let now = clock.now
        let step = motion.advance(by: (now - last) / .seconds(1))
        last = now
        offset.width += step.width
        offset.height += step.height
        if motion.stopped { return }
      }
    }
  }

  // MARK: Drawing

  private func draw(_ ctx: inout GraphicsContext, _ cam: AtlasCamera) {
    let selected = selection.flatMap { s in notes.firstIndex { $0.path == s } }
    let f = frame(cam, selected: selected)
    guard f.points.count == notes.count, !notes.isEmpty else { return }
    let focus = selected.map { Set(graph.neighbours[$0] + [$0]) } ?? []
    var occupied: [CGRect] = []
    switch graph.layout {
    case .orbit: drawSphere(&ctx, cam)
    case .clusters, .map, .list: occupied = drawClusters(&ctx, cam)
    case .canopy: drawTrunk(&ctx, cam, f)
    }
    if folderGuides { occupied += drawFolders(&ctx, cam, f, selected) }
    if orbit {
      drawLinks(&ctx, cam, f, selected, front: false)
      drawNodes(&ctx, cam, f, selected, focus, front: false)
      drawLinks(&ctx, cam, f, selected, front: true)
      drawNodes(&ctx, cam, f, selected, focus, front: true)
    } else {
      drawLinks(&ctx, cam, f, selected, front: nil)
      drawNodes(&ctx, cam, f, selected, focus, front: nil)
    }
    // Labels avoid visible memories, not only other labels. Dimmed memories do not block them.
    for i in f.points.indices
    where (!orbit || f.depth[i] > -0.05) && (selected == nil || focus.contains(i)) {
      let r = f.radius[i] + 1
      occupied.append(CGRect(x: f.points[i].x - r, y: f.points[i].y - r, width: 2 * r, height: 2 * r))
    }
    for branch in graph.branches where visibleBranch(branch) {
      let p = cam.project(branch.point)
      let center = CGPoint(x:p.x,y:p.y)
      var stem = Path()
      stem.move(to:f.points[branch.note]); stem.addLine(to:center)
      ctx.stroke(stem, with:.color(accent.opacity(0.62)), style:StrokeStyle(lineWidth:1,dash:[2,2]))
      ctx.fill(Path(roundedRect:CGRect(x:p.x-3,y:p.y-3,width:6,height:6),cornerRadius:2),with:.color(accent))
      let label = ctx.resolve(Text(branch.heading).font(theme.font(.caption2, weight: .medium)))
      let size = label.measure(in:cam.size)
      let box = CGRect(x:p.x+6,y:p.y-size.height/2,width:size.width,height:size.height)
      if !occupied.contains(where:{$0.intersects(box)}) {ctx.draw(label,at:box.origin,anchor:.topLeading);occupied.append(box)}
    }
    drawLabels(&ctx, cam, f, selected, focus, &occupied)
  }

  private func visibleBranch(_ branch: AtlasGeometry.Branch) -> Bool {
    notes.indices.contains(branch.note) && (notes[branch.note].path == selection || (selection == nil && graph.branches.count <= 16))
  }
  private func drawSphere(_ ctx: inout GraphicsContext, _ cam: AtlasCamera) {
    let center = CGPoint(x: cam.size.width / 2, y: cam.size.height / 2)
    let radius = cam.sphere * 1.038
    let disc = Path(
      ellipseIn: CGRect(
        x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2))
    let dark = scheme == .dark
    ctx.fill(
      disc,
      with: .radialGradient(
        Gradient(colors: [
          accent.opacity(dark ? 0.10 : 0.04), accent.opacity(dark ? 0.16 : 0.09),
          accent.opacity(dark ? 0.26 : 0.18),
        ]), center: CGPoint(x: center.x - radius * 0.35, y: center.y - radius * 0.45),
        startRadius: 0, endRadius: radius * 1.6))
    var front = Path()
    var back = Path()
    for ring in 0..<11 {
      var last: SIMD3<Double>?
      for step in 0...72 {
        let angle = Double(step) * 2 * .pi / 72
        let lat = ring < 6 ? angle : Double(ring - 8) * .pi / 6
        let lon = ring < 6 ? Double(ring) * .pi / 6 : angle
        let p = cam.project(SIMD3(cos(lat) * cos(lon), sin(lat), cos(lat) * sin(lon)))
        if let q = last {
          if q.z + p.z >= 0 {
            front.move(to: CGPoint(x: q.x, y: q.y))
            front.addLine(to: CGPoint(x: p.x, y: p.y))
          } else {
            back.move(to: CGPoint(x: q.x, y: q.y))
            back.addLine(to: CGPoint(x: p.x, y: p.y))
          }
        }
        last = p
      }
    }
    ctx.stroke(back, with: .color(accent.opacity(dark ? 0.07 : 0.06)), lineWidth: 0.6)
    ctx.stroke(front, with: .color(accent.opacity(dark ? 0.20 : 0.15)), lineWidth: 0.7)
    ctx.stroke(disc, with: .color(accent.opacity(dark ? 0.42 : 0.32)), lineWidth: 1)
  }

  /// Draws a halo and title per memory type. Returns the title boxes.
  private func drawClusters(_ ctx: inout GraphicsContext, _ cam: AtlasCamera) -> [CGRect] {
    let dark = scheme == .dark
    var titles: [CGRect] = []
    for region in graph.clusters {
      let c = cam.project(region.center)
      let r = region.extent.x * cam.flat.width + 10
      let halo = Path(ellipseIn: CGRect(x: c.x - r, y: c.y - r, width: 2 * r, height: 2 * r))
      let kind = theme.kind(region.name)
      ctx.fill(halo, with: .color(kind.opacity(dark ? 0.11 : 0.07)))
      ctx.stroke(halo, with: .color(kind.opacity(dark ? 0.38 : 0.28)), lineWidth: 1)
      let title = ctx.resolve(
        Text("\(MemoryKind.name(region.name)) · \(region.members.count)")
          .font(.system(size: 11, weight: .semibold)).foregroundStyle(kind))
      let anchor = CGPoint(x: c.x, y: c.y - r - 5)
      let size = title.measure(in: CGSize(width: 300, height: 40))
      ctx.draw(title, at: anchor, anchor: .bottom)
      titles.append(
        CGRect(
          x: anchor.x - size.width / 2 - 4, y: anchor.y - size.height - 2,
          width: size.width + 8, height: size.height + 4))
    }
    return titles
  }

  private func drawTrunk(_ ctx: inout GraphicsContext, _ cam: AtlasCamera, _ f: Frame) {
    let v = cam.project(graph.vault)
    let root = CGPoint(x: v.x, y: v.y)
    var stems = Path()
    for i in graph.roots {
      let p = f.points[i]
      stems.move(to: CGPoint(x: root.x, y: root.y + 11))
      stems.addCurve(
        to: CGPoint(x: p.x, y: p.y - f.radius[i]),
        control1: CGPoint(x: root.x, y: (root.y + p.y) / 2),
        control2: CGPoint(x: p.x, y: (root.y + p.y) / 2))
    }
    let faint = graph.roots.count > 40 ? 0.22 : 0.4
    ctx.stroke(
      stems, with: .color(.secondary.opacity(faint)),
      style: StrokeStyle(lineWidth: 1, lineCap: .round, dash: [3, 4]))
    if let shelf = graph.shelf {
      let c = cam.project(shelf.center)
      let half = CGSize(
        width: shelf.extent.x * cam.flat.width + 18, height: shelf.extent.y * cam.flat.height + 16)
      let box = CGRect(
        x: c.x - half.width, y: c.y - half.height, width: 2 * half.width, height: 2 * half.height)
      let shape = Path(roundedRect: box, cornerRadius: 14, style: .continuous)
      ctx.fill(shape, with: .color(.primary.opacity(0.035)))
      ctx.stroke(
        shape, with: .color(.primary.opacity(0.12)), style: StrokeStyle(lineWidth: 1, dash: [4, 4]))
      let title = ctx.resolve(
        Text("Not yet linked · \(shelf.members.count)").font(.system(size: 10.5, weight: .semibold))
          .foregroundStyle(.secondary))
      ctx.draw(title, at: CGPoint(x: box.minX + 10, y: box.minY - 4), anchor: .bottomLeading)
      if graph.roots.isEmpty {
        var stem = Path()
        stem.move(to: CGPoint(x: root.x, y: root.y + 11))
        stem.addLine(to: CGPoint(x: root.x, y: box.minY - 18))
        ctx.stroke(
          stem, with: .color(.secondary.opacity(0.4)),
          style: StrokeStyle(lineWidth: 1, lineCap: .round, dash: [3, 4]))
      }
    }
    let badge = CGRect(x: root.x - 34, y: root.y - 11, width: 68, height: 22)
    ctx.fill(Path(roundedRect: badge, cornerRadius: 11), with: .color(surface))
    ctx.fill(Path(roundedRect: badge, cornerRadius: 11), with: .color(accent.opacity(0.14)))
    ctx.stroke(
      Path(roundedRect: badge, cornerRadius: 11), with: .color(accent.opacity(0.55)), lineWidth: 1)
    let label = ctx.resolve(
      Text("\(Image(systemName: "books.vertical.fill")) Vault")
        .font(.system(size: 11, weight: .semibold)).foregroundStyle(accent))
    ctx.draw(label, at: root)
  }

  /// Dotted spokes join memories that share a folder. Returns the label boxes it drew.
  private func drawFolders(
    _ ctx: inout GraphicsContext, _ cam: AtlasCamera, _ f: Frame, _ selected: Int?
  ) -> [CGRect] {
    var spokes = Path()
    var hubs: [(CGPoint, String)] = []
    for region in graph.folders {
      let hub = cam.project(orbit ? region.center * 1.17 : region.center)
      if orbit && hub.z < -0.2 { continue }
      let point = CGPoint(x: hub.x, y: hub.y)
      // Orbit folders can span a hemisphere, so spokes appear only for the selection's folder.
      let spoked =
        region.members.count <= 48
        && (!orbit || region.members.contains(where: { $0 == selected }))
      if spoked {
        for i in region.members where !orbit || f.depth[i] > -0.3 {
          spokes.move(to: point)
          spokes.addLine(to: f.points[i])
        }
      }
      hubs.append((point, (region.name as NSString).lastPathComponent.capitalized))
    }
    ctx.stroke(
      spokes, with: .color(.secondary.opacity(0.32)),
      style: StrokeStyle(lineWidth: 0.9, lineCap: .round, dash: [1.5, 3.5]))
    var boxes: [CGRect] = []
    for (point, name) in hubs {
      let text = ctx.resolve(
        Text("\(Image(systemName: "folder")) \(name)").font(.system(size: 10, weight: .semibold))
          .foregroundStyle(.secondary))
      let size = text.measure(in: CGSize(width: 220, height: 30))
      let box = CGRect(
        x: point.x - size.width / 2 - 6, y: point.y - size.height / 2 - 2,
        width: size.width + 12, height: size.height + 4)
      if boxes.contains(where: { $0.intersects(box) }) { continue }
      let pill = Path(roundedRect: box, cornerRadius: box.height / 2)
      ctx.fill(pill, with: .color(surface.opacity(0.9)))
      ctx.stroke(pill, with: .color(.secondary.opacity(0.3)), lineWidth: 0.75)
      ctx.draw(text, at: point)
      boxes.append(box)
    }
    return boxes
  }

  private func drawLinks(
    _ ctx: inout GraphicsContext, _ cam: AtlasCamera, _ f: Frame, _ selected: Int?, front: Bool?
  ) {
    var quiet = Path()
    var quietHeads = Path()
    var lit = Path()
    var litHeads = Path()
    let arrows = graph.links.count <= 320
    func head(_ path: inout Path, at node: Int, along d: CGVector) {
      let length = hypot(d.dx, d.dy)
      guard length > 0.001 else { return }
      let u = CGVector(dx: d.dx / length, dy: d.dy / length)
      let size = notes.count > 250 ? 5.0 : 7.0
      let c = f.points[node]
      let tip = CGPoint(x: c.x - u.dx * (f.radius[node] + 1.5), y: c.y - u.dy * (f.radius[node] + 1.5))
      let base = CGPoint(x: tip.x - u.dx * size, y: tip.y - u.dy * size)
      path.move(to: tip)
      path.addLine(to: CGPoint(x: base.x - u.dy * size * 0.5, y: base.y + u.dx * size * 0.5))
      path.addLine(to: CGPoint(x: base.x + u.dy * size * 0.5, y: base.y - u.dx * size * 0.5))
      path.closeSubpath()
    }
    for link in graph.links {
      let (a, b) = (link.a, link.b)
      let emphasised =
        (selected.map { a == $0 || b == $0 } ?? false) || (hover.map { a == $0 || b == $0 } ?? false)
      var line = Path()
      var intoA = CGVector.zero
      var intoB = CGVector.zero
      let pa = f.points[a]
      let pb = f.points[b]
      switch graph.layout {
      case .orbit:
        // Follow the great circle so links hug the sphere instead of cutting through it.
        let (va, vb) = (graph.points[a], graph.points[b])
        let omega = acos(max(-1, min(1, simd_dot(va, vb))))
        let steps = max(2, Int(omega * 9))
        var arc: [SIMD3<Double>] = []
        for s in 0...steps {
          let t = Double(s) / Double(steps)
          let v =
            sin(omega) < 1e-4
            ? simd_normalize(va + (vb - va) * t + SIMD3(0, 1e-3, 0))
            : (sin((1 - t) * omega) * va + sin(t * omega) * vb) / sin(omega)
          arc.append(cam.project(v * 1.01))
        }
        for s in 1...steps where front == nil || ((arc[s - 1].z + arc[s].z) >= 0) == front {
          line.move(to: CGPoint(x: arc[s - 1].x, y: arc[s - 1].y))
          line.addLine(to: CGPoint(x: arc[s].x, y: arc[s].y))
        }
        intoB = CGVector(dx: arc[steps].x - arc[steps - 1].x, dy: arc[steps].y - arc[steps - 1].y)
        intoA = CGVector(dx: arc[0].x - arc[1].x, dy: arc[0].y - arc[1].y)
      case .canopy where link.tree:
        let mid = (pa.y + pb.y) / 2
        let c1 = CGPoint(x: pa.x, y: mid)
        let c2 = CGPoint(x: pb.x, y: mid)
        line.move(to: pa)
        line.addCurve(to: pb, control1: c1, control2: c2)
        intoB = CGVector(dx: pb.x - c2.x, dy: pb.y - c2.y)
        intoA = CGVector(dx: pa.x - c1.x, dy: pa.y - c1.y)
      default:
        // A gentle bow keeps crossing links apart and shows direction clearly.
        let bow = graph.layout == .canopy ? 0.22 : 0.12
        let control = CGPoint(
          x: (pa.x + pb.x) / 2 - (pb.y - pa.y) * bow, y: (pa.y + pb.y) / 2 + (pb.x - pa.x) * bow)
        line.move(to: pa)
        line.addQuadCurve(to: pb, control: control)
        intoB = CGVector(dx: pb.x - control.x, dy: pb.y - control.y)
        intoA = CGVector(dx: pa.x - control.x, dy: pa.y - control.y)
      }
      if line.isEmpty { continue }
      if emphasised { lit.addPath(line) } else { quiet.addPath(line) }
      guard arrows || emphasised, hypot(pb.x - pa.x, pb.y - pa.y) > 24 else { continue }
      for (node, along, wanted) in [(b, intoB, link.forward), (a, intoA, link.backward)]
      where wanted && (front == nil || (f.depth[node] >= 0) == front) {
        if emphasised {
          head(&litHeads, at: node, along: along)
        } else {
          head(&quietHeads, at: node, along: along)
        }
      }
    }
    let dark = scheme == .dark
    // Dense vaults fade quiet links so structure and selection still read.
    let density = max(0.2, min(1, 260 / Double(max(graph.links.count, 1))))
    var strength = (selected == nil ? (dark ? 0.66 : 0.58) : 0.14) * density
    if front == false { strength *= 0.35 }
    let width = notes.count > 250 ? 0.9 : 1.35
    ctx.stroke(quiet, with: .color(accent.opacity(strength)), style: StrokeStyle(lineWidth: width, lineCap: .round))
    ctx.fill(quietHeads, with: .color(accent.opacity(strength)))
    let glow = front == false ? 0.06 : 0.2
    ctx.stroke(lit, with: .color(accent.opacity(glow)), style: StrokeStyle(lineWidth: 6, lineCap: .round))
    ctx.stroke(
      lit, with: .color(accent.opacity(front == false ? 0.45 : 1)),
      style: StrokeStyle(lineWidth: 2.2, lineCap: .round))
    ctx.fill(litHeads, with: .color(accent.opacity(front == false ? 0.45 : 1)))
  }

  private func drawNodes(
    _ ctx: inout GraphicsContext, _ cam: AtlasCamera, _ f: Frame, _ selected: Int?,
    _ focus: Set<Int>, front: Bool?
  ) {
    let visible = CGRect(origin: .zero, size: cam.size).insetBy(dx: -24, dy: -24)
    let order = f.points.indices.filter {
      (front == nil || (f.depth[$0] >= 0) == front) && visible.contains(f.points[$0])
    }.sorted { f.depth[$0] < f.depth[$1] }
    for i in order {
      let p = f.points[i]
      let r = f.radius[i]
      let disc = CGRect(x: p.x - r, y: p.y - r, width: 2 * r, height: 2 * r)
      let dimmed = selected != nil && !focus.contains(i)
      var strength = dimmed ? 0.3 : 1
      if orbit { strength *= 0.6 + 0.4 * (f.depth[i] + 1) / 2 }
      if i == selected {
        ctx.fill(Path(ellipseIn: disc.insetBy(dx: -8, dy: -8)), with: .color(accent.opacity(0.2)))
        ctx.stroke(Path(ellipseIn: disc.insetBy(dx: -3.5, dy: -3.5)), with: .color(accent), lineWidth: 2)
      } else if i == hover {
        ctx.stroke(
          Path(ellipseIn: disc.insetBy(dx: -3, dy: -3)), with: .color(accent.opacity(0.75)),
          lineWidth: 1.5)
      }
      ctx.fill(Path(ellipseIn: disc), with: .color(theme.kind(notes[i].type).opacity(strength)))
      ctx.stroke(
        Path(ellipseIn: disc), with: .color(surface.opacity(dimmed ? 0.5 : 0.95)),
        lineWidth: r > 4 ? 1.5 : 1)
    }
  }

  private func drawLabels(
    _ ctx: inout GraphicsContext, _ cam: AtlasCamera, _ f: Frame, _ selected: Int?,
    _ focus: Set<Int>, _ occupied: inout [CGRect]
  ) {
    let bounds = CGRect(origin: .zero, size: cam.size)
    let budget = notes.count <= 40 ? notes.count : min(70, 18 + Int(cam.zoom * 14))
    var drawn = 0
    let rest = f.points.indices.filter {
      $0 != selected && $0 != hover && (selected == nil || focus.contains($0))
        && (!orbit || f.depth[$0] > -0.05) && bounds.contains(f.points[$0])
    }.sorted {
      (graph.degree[$0], f.depth[$0], -$0) > (graph.degree[$1], f.depth[$1], -$1)
    }
    let ordered = [selected, hover == selected ? nil : hover].compactMap { $0 } + rest
    for i in ordered {
      let important = i == selected || i == hover
      if !important && drawn >= budget { break }
      let full = notes[i].title
      let title = full.count > 30 ? String(full.prefix(29)) + "…" : full
      let text = ctx.resolve(
        Text(title).font(.system(size: important ? 11.5 : 10.5, weight: important ? .semibold : .medium))
          .foregroundStyle(.primary))
      let size = text.measure(in: CGSize(width: 280, height: 40))
      let p = f.points[i]
      let r = f.radius[i] + (i == selected ? 6 : 4)
      let w = size.width + 12
      let h = size.height + 4
      let options = [
        CGRect(x: p.x - w / 2, y: p.y + r, width: w, height: h),
        CGRect(x: p.x + r, y: p.y - h / 2, width: w, height: h),
        CGRect(x: p.x - r - w, y: p.y - h / 2, width: w, height: h),
        CGRect(x: p.x - w / 2, y: p.y - r - h, width: w, height: h),
      ]
      let candidates = i == selected ? options : Array(options[1...]) + [options[0]]
      var chosen = candidates.first { box in
        bounds.contains(box) && !occupied.contains(where: { $0.intersects(box) })
      }
      if chosen == nil && important {
        let box = candidates[0]
        chosen = box.offsetBy(
          dx: min(max(0, bounds.minX + 4 - box.minX), bounds.maxX - 4 - box.maxX),
          dy: min(max(0, bounds.minY + 4 - box.minY), bounds.maxY - 4 - box.maxY))
      }
      guard let box = chosen else { continue }
      let pill = Path(roundedRect: box, cornerRadius: h / 2)
      ctx.fill(pill, with: .color(surface.opacity(important ? 0.96 : 0.84)))
      if i == selected {
        ctx.stroke(pill, with: .color(accent), lineWidth: 1.2)
      } else if important {
        ctx.stroke(pill, with: .color(.secondary.opacity(0.35)), lineWidth: 0.75)
      }
      ctx.draw(text, at: CGPoint(x: box.midX, y: box.midY))
      occupied.append(box.insetBy(dx: -2, dy: -1))
      drawn += 1
    }
  }
}

/// Orbit's spin after a drag: it starts at the drag's speed and slows under friction, as if the
/// globe had weight. Momentum, from 0.1 (light) to 1 (heavy), sets how long the spin takes to fade.
struct OrbitCoast {
  /// A flick faster than this, in points a second, spins as if it were this fast.
  static let fastest = 3000.0
  /// Slower than this and there's nothing to carry on: the pointer had stopped before letting go.
  static let slowest = 60.0
  private(set) var speed: CGSize
  /// Seconds for the speed to fall to about a third.
  let fade: Double
  init?(velocity: CGSize, momentum: Double) {
    let clamp = { (v: Double) in min(Self.fastest, max(-Self.fastest, v)) }
    speed = CGSize(width: clamp(velocity.width), height: clamp(velocity.height))
    fade = 0.12 + min(1, max(0.1, momentum)) * 1.1
    guard hypot(speed.width, speed.height) > Self.slowest else { return nil }
  }
  var stopped: Bool { hypot(speed.width, speed.height) < 8 }
  /// Moves on by `seconds` (a frame, at most 1/20 s so a stall can't fling it) and returns how far.
  mutating func advance(by seconds: Double) -> CGSize {
    let dt = min(0.05, max(0, seconds))
    let step = CGSize(width: speed.width * dt, height: speed.height * dt)
    let friction = exp(-dt / fade)
    speed = CGSize(width: speed.width * friction, height: speed.height * friction)
    return step
  }
}
