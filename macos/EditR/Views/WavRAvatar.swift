import SwiftUI

/// A playful profile picture for each WavR participant, drawn in code so nothing is bundled:
/// a pixel critter for Claude, a knot for ChatGPT, a prompt for Codex, a sparkle for Gemini,
/// an arch for Antigravity and Apple's own symbol for Apple Intelligence.
struct WavRAvatar: View {
  let name: String
  var onDevice = false
  var size: CGFloat = 26

  enum Look { case owner, claude, chatgpt, codex, gemini, apple, antigravity, local, other }

  static func look(_ name: String, onDevice: Bool = false) -> Look {
    let key = name.lowercased()
    if name == WavRRoom.ownerName { return .owner }
    let prefixes: [(String, Look)] = [
      ("claude", .claude), ("chatgpt", .chatgpt), ("gpt", .chatgpt), ("openai", .chatgpt),
      ("codex", .codex), ("gemini", .gemini), ("apple", .apple), ("antigravity", .antigravity),
      ("agy", .antigravity),
    ]
    if let match = prefixes.first(where: { key.hasPrefix($0.0) }) { return match.1 }
    return onDevice ? .local : .other
  }

  var body: some View {
    let look = Self.look(name, onDevice: onDevice)
    ZStack {
      Circle().fill(background(look))
      face(look)
    }
    .frame(width: size, height: size)
    .overlay(Circle().strokeBorder(.primary.opacity(0.08)))
    .accessibilityLabel("\(name) avatar")
  }

  private func background(_ look: Look) -> AnyShapeStyle {
    switch look {
    case .claude: AnyShapeStyle(Color(red: 0.96, green: 0.93, blue: 0.88))
    case .chatgpt: AnyShapeStyle(Color(white: 0.08))
    case .codex:
      AnyShapeStyle(
        LinearGradient(
          colors: [Color(red: 0.16, green: 0.2, blue: 0.45), Color(red: 0.42, green: 0.36, blue: 0.95)],
          startPoint: .topLeading, endPoint: .bottomTrailing))
    case .gemini, .apple, .antigravity: AnyShapeStyle(Color.white)
    case .local: AnyShapeStyle(LinearGradient(colors: [.indigo, .purple], startPoint: .top, endPoint: .bottom))
    case .owner: AnyShapeStyle(Color.accentColor.gradient)
    case .other: AnyShapeStyle(WavRColor.of(name).gradient)
    }
  }

  @ViewBuilder private func face(_ look: Look) -> some View {
    switch look {
    case .claude: Critter().padding(size * 0.16)
    case .chatgpt: Knot().stroke(.white, lineWidth: max(1, size * 0.055)).padding(size * 0.2)
    case .codex:
      Text(">_").font(.system(size: size * 0.42, weight: .heavy, design: .monospaced))
        .foregroundStyle(.white)
    case .gemini:
      Sparkle()
        .fill(
          LinearGradient(
            colors: [
              Color(red: 0.27, green: 0.52, blue: 0.95), Color(red: 0.6, green: 0.45, blue: 0.85),
              Color(red: 0.85, green: 0.42, blue: 0.5),
            ], startPoint: .topLeading, endPoint: .bottomTrailing)
        ).padding(size * 0.17)
    case .apple:
      Image(systemName: "apple.intelligence").font(.system(size: size * 0.56, weight: .semibold))
        .foregroundStyle(
          AngularGradient(
            colors: [.orange, .pink, .purple, .blue, .cyan, .orange], center: .center))
    case .antigravity:
      Arch().stroke(
        AngularGradient(colors: [.blue, .red, .yellow, .green, .blue], center: .center),
        style: StrokeStyle(lineWidth: size * 0.14, lineCap: .round, lineJoin: .round)
      ).padding(size * 0.24)
    case .local:
      Image(systemName: "cpu").font(.system(size: size * 0.48, weight: .semibold)).foregroundStyle(.white)
    case .owner:
      Image(systemName: "person.fill").font(.system(size: size * 0.48)).foregroundStyle(.white)
    case .other:
      Text(String(name.prefix(1)).uppercased()).font(.system(size: size * 0.46, weight: .bold))
        .foregroundStyle(.white)
    }
  }
}

/// A little pixel critter with eyes, arms and four legs.
private struct Critter: View {
  static let rows = [
    "..########..",
    "..##o##o##..",
    "############",
    "..########..",
    "..########..",
    "..#.#..#.#..",
    "..#.#..#.#..",
  ]
  var body: some View {
    Canvas { context, canvas in
      let columns = CGFloat(Self.rows[0].count)
      let cell = min(canvas.width / columns, canvas.height / CGFloat(Self.rows.count))
      let origin = CGPoint(
        x: (canvas.width - cell * columns) / 2,
        y: (canvas.height - cell * CGFloat(Self.rows.count)) / 2)
      for (y, row) in Self.rows.enumerated() {
        for (x, pixel) in row.enumerated() where pixel != "." {
          let rect = CGRect(
            x: origin.x + CGFloat(x) * cell, y: origin.y + CGFloat(y) * cell,
            width: cell + 0.3, height: cell + 0.3)
          let color = pixel == "o" ? Color(white: 0.12) : Color(red: 0.85, green: 0.47, blue: 0.34)
          context.fill(Path(rect), with: .color(color))
        }
      }
    }
  }
}

/// Six interlocking loops around a centre.
private struct Knot: Shape {
  func path(in rect: CGRect) -> Path {
    let radius = min(rect.width, rect.height) / 2
    let center = CGPoint(x: rect.midX, y: rect.midY)
    let loop = CGRect(x: -radius * 0.28, y: -radius, width: radius * 0.56, height: radius * 1.02)
    var path = Path()
    for step in 0..<6 {
      let turn = CGAffineTransform(translationX: center.x, y: center.y)
        .rotated(by: .pi / 3 * CGFloat(step))
      path.addPath(Path(roundedRect: loop, cornerRadius: radius * 0.28), transform: turn)
    }
    return path
  }
}

/// A four-pointed sparkle with curved sides.
private struct Sparkle: Shape {
  func path(in rect: CGRect) -> Path {
    let c = CGPoint(x: rect.midX, y: rect.midY)
    var path = Path()
    path.move(to: CGPoint(x: rect.midX, y: rect.minY))
    for point in [
      CGPoint(x: rect.maxX, y: rect.midY), CGPoint(x: rect.midX, y: rect.maxY),
      CGPoint(x: rect.minX, y: rect.midY), CGPoint(x: rect.midX, y: rect.minY),
    ] {
      path.addQuadCurve(to: point, control: c)
    }
    return path
  }
}

/// A rounded arch, like a figure lifting off.
private struct Arch: Shape {
  func path(in rect: CGRect) -> Path {
    var path = Path()
    path.move(to: CGPoint(x: rect.minX, y: rect.maxY))
    path.addCurve(
      to: CGPoint(x: rect.maxX, y: rect.maxY),
      control1: CGPoint(x: rect.minX + rect.width * 0.2, y: rect.minY - rect.height * 0.3),
      control2: CGPoint(x: rect.maxX - rect.width * 0.2, y: rect.minY - rect.height * 0.3))
    return path
  }
}

#Preview {
  HStack {
    ForEach(["You", "Claude", "ChatGPT", "Codex", "Gemini", "Apple Intelligence", "Antigravity", "qwen3", "Mistral"], id: \.self) {
      WavRAvatar(name: $0, onDevice: $0 == "qwen3", size: 64)
    }
  }.padding()
}
