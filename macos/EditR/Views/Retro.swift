import SwiftUI

/// Discrete print colours for artwork. Body text and buttons use Theme's accessible ink pairs.
struct PixelSpectrum: View {
  static let colors = [0xFFBE00, 0xFF9B00, 0xFF7900, 0xFF5229, 0xE93621, 0xC91825].map(Color.init(atlasRGB:))

  var body: some View {
    HStack(spacing: 0) {
      ForEach(Self.colors.indices, id: \.self) { i in Rectangle().fill(Self.colors[i]) }
    }.accessibilityHidden(true)
  }
}

/// A kingfisher perched on an open notebook. All dimensions are whole multiples of one cell.
struct PixelReader: View {
  var unit: CGFloat = 2
  @Environment(\.theme) private var theme
  private static let rows = [
    "        bbbbbb       ",
    "      bbbbbbbbc      ",
    "     bbbcccccccc     ",
    "    bbbccwwcckkk     ",
    "   bbbccwwkkwkkkkkkk ",
    "   bbcccywwwwkkkk    ",
    "   bbbbyyyyyy        ",
    "  bbbccoyyyyo        ",
    "  bbcccooyyyo        ",
    " bbcbbbooooy         ",
    " bbccboorro          ",
    "bbbbb rrro           ",
    "bb    k  k           ",
    "   kkkkk   kkkkk     ",
    "  kwwwwwkkkwwwwwk    ",
    "  rkkkwwwkwwwkkkr    ",
    "  rrrrkkkkkkkrrrr    ",
    "      rrrrrrr        ",
  ].map { Array($0) }

  var body: some View {
    let ink = theme.dark ? Color(atlasRGB: 0x8FA6DA) : Color(atlasRGB: 0x22223A)
    let palette: [Character: Color] = [
      "b": Color(atlasRGB: 0x315DB8), "c": Color(atlasRGB: 0x62C9CF),
      "k": ink, "w": Color(atlasRGB: 0xFFFAE5), "y": PixelSpectrum.colors[0],
      "o": PixelSpectrum.colors[2], "r": PixelSpectrum.colors[4],
    ]
    Canvas { context, _ in
      for (y, row) in Self.rows.enumerated() {
        for (x, key) in row.enumerated() {
          guard let color = palette[key] else { continue }
          context.fill(Path(CGRect(x: CGFloat(x) * unit, y: CGFloat(y) * unit, width: unit, height: unit)),
                       with: .color(color), style: FillStyle(antialiased: false))
        }
      }
    }.frame(width: unit * 21, height: unit * 18).accessibilityHidden(true)
  }
}

/// Advance one cell per tick. A static frame conveys activity with Reduce Motion.
struct PixelActivity: View {
  var writing = false
  @Environment(\.accessibilityReduceMotion) private var reduced
  @Environment(\.scenePhase) private var phase
  @Environment(\.theme) private var theme
  private static let path = [0, 1, 2, 5, 8, 7, 6, 3]

  var body: some View {
    let paused = reduced || phase == .background
    TimelineView(.animation(minimumInterval: 0.125, paused: paused)) { tick in
      let beat = paused ? 2 : Int(tick.date.timeIntervalSinceReferenceDate * 8) % 8
      Canvas { ctx, _ in
        for (index, cell) in Self.path.enumerated() {
          let age = (beat + 8 - index) % 8
          let color = age < 6 ? PixelSpectrum.colors[age] : theme.hairline
          let x = writing ? index * 5 : (cell % 3) * 6
          let y = writing ? (age < 3 ? abs(age - 1) * 4 : 8) : (cell / 3) * 6
          ctx.fill(Path(CGRect(x: x, y: y, width: 4, height: 4)), with: .color(color))
        }
      }
    }.frame(width: writing ? 39 : 16, height: 16).accessibilityHidden(true)
  }
}

/// The caller owns the work and its value. Only the visual indicator changes with style.
struct EditRProgressStyle: ProgressViewStyle {
  @Environment(\.theme) private var theme
  func makeBody(configuration: Configuration) -> some View {
    if theme.style == .retro {
      if let fraction = configuration.fractionCompleted {
        VStack(alignment: .leading, spacing: 4) {
          configuration.label
          GeometryReader { proxy in
            let n = max(1, Int(proxy.size.width / 8))
            HStack(spacing: 1) {
              ForEach(0..<n, id: \.self) { i in
                Rectangle().fill(Double(i + 1) <= fraction * Double(n)
                  ? PixelSpectrum.colors[min(5, i * 6 / n)] : theme.hairline)
              }
            }
          }.frame(height: 7)
          configuration.currentValueLabel
        }.accessibilityElement(children: .combine)
          .accessibilityValue(Text(fraction, format: .percent))
      } else {
        HStack(spacing: 8) { PixelActivity(); configuration.label }
          .accessibilityElement(children: .combine).accessibilityValue("In progress")
      }
    } else if configuration.fractionCompleted == nil && (theme.style == .folio || theme.style == .bloom) {
      // Work with no measure of progress shows the style's thinking mark.
      HStack(spacing: 8) { ThinkingMark(compact: true); configuration.label }
        .accessibilityElement(children: .combine).accessibilityValue("In progress")
    } else {
      ProgressView(configuration).progressViewStyle(.automatic)
    }
  }
}
