import SwiftUI

/// The Live and Computer Use bar in each style: Liquid Glass in Native, paper in Folio, tonal in
/// Bloom, and stacked pixels in Retro that jump as the owner talks.
extension Theme {
  /// Text and symbols on the bar.
  var barInk: Color {
    switch style {
    case .native: .primary
    case .folio: text
    case .retro: Color(atlasRGB: 0x19191D)
    case .bloom: onPrimaryContainer
    }
  }
  /// The bar's symbol, which marks that an AI or the microphone is on.
  var barAccent: Color {
    switch style {
    case .native: .orange
    case .folio: primary
    case .retro: barInk
    case .bloom: primary
    }
  }
  /// Stop and Clear stand out from the bar in every style.
  var barButton: (fill: Color, ink: Color) {
    switch style {
    case .native: (Color(atlasRGB: 0xB84700), .white)
    case .folio: (primary, onPrimary)
    case .retro: (Color(atlasRGB: 0x19191D), Color(atlasRGB: 0xFFD44A))
    case .bloom: (primary, onPrimary)
    }
  }
  var barButtonShape: AnyShape {
    switch style {
    case .retro: AnyShape(PixelShape(unit: 3))
    case .folio: AnyShape(RoundedRectangle(cornerRadius: 5, style: .continuous))
    case .native, .bloom: AnyShape(Capsule())
    }
  }
}

/// A rectangle whose corners step in by whole pixels.
struct PixelShape: Shape {
  var unit: CGFloat = 4
  /// Corners that stay square, for a button against the edge of the screen.
  var squareTrailing = false
  func path(in rect: CGRect) -> Path {
    let steps: [CGFloat] = [2, 1]
    var path = Path()
    for (row, inset) in steps.enumerated() {
      let y = CGFloat(row) * unit, width = rect.width - inset * unit * (squareTrailing ? 1 : 2)
      path.addRect(CGRect(x: rect.minX + inset * unit, y: rect.minY + y, width: width, height: unit))
      path.addRect(CGRect(x: rect.minX + inset * unit, y: rect.maxY - y - unit, width: width, height: unit))
    }
    path.addRect(rect.insetBy(dx: 0, dy: CGFloat(steps.count) * unit))
    return path
  }
}

/// Retro's stripes, yellow at the top to red-orange at the bottom, on whole pixels.
struct PixelStripes: View {
  var body: some View {
    Canvas { context, size in
      let unit: CGFloat = 4, rows = Int((size.height / unit).rounded(.up))
      for row in 0..<rows {
        let color = PixelSpectrum.colors[min(3, row * 4 / max(rows, 1))]
        context.fill(Path(CGRect(x: 0, y: CGFloat(row) * unit, width: size.width, height: unit)),
          with: .color(color), style: FillStyle(antialiased: false))
      }
    }
    .accessibilityHidden(true)
  }
}

/// Red pixels that rise and fall along the bar's lower edge with the owner's voice.
struct PixelEqualizer: View {
  /// The microphone's level, 0 to 1.
  let level: Float
  @State private var beat = 0
  @Environment(\.accessibilityReduceMotion) private var reduced
  static let unit: CGFloat = 4
  /// The most pixels a column reaches: two inside the bar, the rest below it.
  static let tallest = 6

  /// How many pixels tall a column is now. Quiet is flat; loud fills it, unevenly, like a meter.
  static func height(column: Int, columns: Int, level: Float, beat: Int) -> Int {
    guard level > 0.04, columns > 0 else { return 0 }
    let wave = 0.45 + 0.55 * abs(sin(Double(column) * 1.9 + Double(beat) * 0.8) * cos(Double(column) * 0.7 - Double(beat) * 0.5))
    // Taller towards the middle, as a voice looks on a mixing desk.
    let middle = 1 - 0.5 * abs(Double(column) / Double(max(columns - 1, 1)) - 0.5) * 2
    let loud = min(1, Double(level) * 1.6)
    return min(tallest, max(1, Int((loud * wave * middle * Double(tallest) * 1.35).rounded())))
  }

  var body: some View {
    Canvas { context, size in
      let unit = Self.unit, step = unit * 3, columns = Int((size.width - unit * 4) / step)
      for column in 0..<max(columns, 0) {
        // Still a level meter with Reduce Motion: every column shows the same height.
        let height = reduced ? Int(min(1, level * 1.6) * Float(Self.tallest)) : Self.height(column: column, columns: columns, level: level, beat: beat)
        for row in 0..<height {
          let color = PixelSpectrum.colors[row >= 4 ? 5 : 4]
          context.fill(Path(CGRect(x: unit * 2 + CGFloat(column) * step, y: CGFloat(row) * unit, width: unit * 2, height: unit)),
            with: .color(color), style: FillStyle(antialiased: false))
        }
      }
    }
    .frame(height: unitHeight)
    .onChange(of: level) { beat &+= 1 }
    .accessibilityHidden(true).allowsHitTesting(false)
  }
  private var unitHeight: CGFloat { Self.unit * CGFloat(Self.tallest) }
}

/// Folio's reaction to the owner's voice: a pen line that ripples as they talk.
private struct InkLine: View {
  let level: Double
  @State private var beat = 0.0
  @Environment(\.theme) private var theme
  var body: some View {
    Canvas { context, size in
      guard level > 0.03 else { return }
      var line = Path()
      for x in stride(from: 0, through: size.width, by: 2) {
        let along: Double = x / size.width
        // Still at both ends, where the pen starts and lifts.
        let wave: Double = sin(x * 0.16 + beat) * sin(along * Double.pi)
        let y: Double = size.height / 2 + wave * level * (size.height / 2 - 1)
        if x == 0 { line.move(to: CGPoint(x: x, y: y)) } else { line.addLine(to: CGPoint(x: x, y: y)) }
      }
      context.stroke(line, with: .color(theme.swatch), style: StrokeStyle(lineWidth: 1.5, lineCap: .round, lineJoin: .round))
    }
    .frame(height: 9)
    .onChange(of: level) { beat += 0.7 }
    .accessibilityHidden(true).allowsHitTesting(false)
  }
}

private struct LiveBarBackground: ViewModifier {
  /// The microphone's level for Retro's pixels, or nil for a bar that doesn't listen.
  let level: Float?
  @Environment(\.theme) private var theme
  @Environment(\.accessibilityReduceTransparency) private var opaque
  @Environment(\.accessibilityReduceMotion) private var reduced
  /// How loud the owner is, stretched so ordinary talking shows.
  private var voice: Double { min(1, Double(level ?? 0) * 1.6) }
  func body(content: Content) -> some View {
    switch theme.style {
    case .native:
      if opaque {
        content.background(theme.canvas, in: Capsule()).overlay(Capsule().strokeBorder(.orange, lineWidth: 1.5))
      } else {
        // The glass lights up around its edge with the owner's voice.
        content.glassEffect(.regular.tint(.orange.opacity(0.22)), in: .capsule)
          .overlay(Capsule().strokeBorder(.orange.opacity(voice), lineWidth: 1 + 2.5 * voice).allowsHitTesting(false))
          .animation(.easeOut(duration: 0.12), value: voice)
      }
    case .folio:
      let shape = RoundedRectangle(cornerRadius: 10, style: .continuous)
      content.background(theme.canvas, in: shape).overlay(shape.strokeBorder(theme.swatch, lineWidth: 1.5))
        .overlay(alignment: .bottom) { if level != nil { InkLine(level: reduced ? 0 : voice).padding(.horizontal, 14).padding(.bottom, 1) } }
    case .bloom:
      // A second tone swells out from the middle.
      content.background {
        Capsule().fill(theme.primary.opacity(0.2)).scaleEffect(x: reduced ? 1 : voice, y: 1).opacity(voice > 0.03 ? (reduced ? voice : 1) : 0)
          .animation(.spring(response: 0.25, dampingFraction: 0.75), value: voice)
          .background(theme.primaryContainer).clipShape(Capsule())
      }
    case .retro:
      content.background { PixelStripes().clipShape(PixelShape()) }
        .overlay(alignment: .bottom) {
          if let level { PixelEqualizer(level: level).offset(y: CGFloat(PixelEqualizer.tallest - 2) * PixelEqualizer.unit) }
        }
        // Room under the bar for the pixels, so the card below never moves.
        .padding(.bottom, level == nil ? 0 : CGFloat(PixelEqualizer.tallest - 2) * PixelEqualizer.unit)
    }
  }
}
private struct LiveCardBackground: ViewModifier {
  @Environment(\.theme) private var theme
  func body(content: Content) -> some View {
    if theme.isNative {
      let shape = RoundedRectangle(cornerRadius: 14, style: .continuous)
      content.background(.regularMaterial, in: shape).overlay(shape.strokeBorder(.orange.opacity(0.35), lineWidth: 1))
    } else {
      let shape = theme.style == .retro ? AnyShape(PixelShape()) : AnyShape(RoundedRectangle(cornerRadius: theme.cardRadius, style: .continuous))
      content.foregroundStyle(theme.text).background(theme.surface, in: shape)
        .overlay { if theme.style != .retro { shape.stroke(theme.hairline, lineWidth: 1) } }
    }
  }
}
extension View {
  /// The bar's background in the current style.
  func liveBar(level: Float? = nil) -> some View { modifier(LiveBarBackground(level: level)) }
  /// The card under the bar.
  func liveCard() -> some View { modifier(LiveCardBackground()) }
}
