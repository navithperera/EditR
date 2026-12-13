import SwiftUI

/// A slider drawn in the window's style. Each style has one drawing language, and each slider
/// says what it is for through its `Purpose`, so a slider reads differently by purpose while
/// still belonging to its style:
///
/// - `level`: stepping up in strength, such as effort. The fill rises from the start.
/// - `amount`: how much of something, such as length, time or usage. A plain, even fill.
/// - `rate`: a tempo around a usual setting, such as speed, pace or momentum. The fill runs
///   from the `origin` (the usual setting) to the value, like a DJ's pitch fader.
///
/// Native keeps the system slider for every purpose. Folio draws a ruler: fine rules, ticks
/// and a slim marker, with rust only where the value is a choice of strength or tempo. Bloom
/// draws Material's thick tonal track with a pill handle; rate fills from the centre. Retro
/// draws DJ hardware on the pixel grid: a level meter lit in the spectrum for effort (a small
/// landmark, as RETRO.md allows), an ink bar of cells for amounts, and a pitch scale for rates.
/// All of them snap to whole cells and move in steps. Keyboard, VoiceOver and snapping are the
/// same in every style; only the drawing changes.
struct StyledSlider: View {
  enum Purpose { case level, amount, rate }
  /// A word or symbol at one end of the slider.
  struct End {
    let title: String
    var symbol: String? = nil
  }

  @Binding var value: Double
  let range: ClosedRange<Double>
  /// Discrete stops when set; continuous when nil.
  var step: Double? = nil
  var purpose: Purpose = .level
  /// For `rate`: the usual setting the fill starts from. The middle of the range when nil.
  var origin: Double? = nil
  let label: String
  var valueLabel: String = ""
  var low: End? = nil
  var high: End? = nil
  @Environment(\.theme) private var theme
  @Environment(\.accessibilityReduceMotion) private var reduced
  @Environment(\.isEnabled) private var enabled
  @FocusState private var focused: Bool

  var body: some View {
    HStack(spacing: 8) {
      if let low { end(low) }
      if theme.isNative { native } else { drawn }
      if let high { end(high) }
    }
  }

  @ViewBuilder private func end(_ end: End) -> some View {
    if let symbol = end.symbol {
      Label(end.title, systemImage: symbol).labelStyle(.iconOnly).foregroundStyle(.secondary).help(end.title)
    } else {
      Text(end.title).editrFont(.caption).foregroundStyle(.secondary)
    }
  }

  @ViewBuilder private var native: some View {
    Group {
      if let step {
        Slider(value: $value, in: range, step: step) { Text(label) }
      } else {
        Slider(value: $value, in: range) { Text(label) }
      }
    }
    .labelsHidden()
    .accessibilityValue(valueLabel)
  }

  private var drawn: some View {
    GeometryReader { proxy in
      let width = proxy.size.width
      track(width: width)
        .frame(width: width, height: proxy.size.height)
        .contentShape(Rectangle())
        .gesture(
          DragGesture(minimumDistance: 0)
            .onChanged { drag in set(fraction: drag.location.x / max(width, 1)) }
        )
    }
    .frame(height: height)
    .frame(minWidth: 80)
    .focusable()
    .focused($focused)
    .onKeyPress(.leftArrow) { nudge(-1); return .handled }
    .onKeyPress(.rightArrow) { nudge(1); return .handled }
    .overlay {
      if focused {
        RoundedRectangle(cornerRadius: theme.controlRadius + 2).stroke(theme.primary.opacity(0.5), lineWidth: 2).padding(-3)
      }
    }
    .opacity(enabled ? 1 : 0.45)
    // Retro steps from cell to cell with no gliding, as its pixel art does.
    .animation(reduced || theme.style == .retro ? nil : theme.animation, value: value)
    .accessibilityElement()
    .accessibilityLabel(label)
    .accessibilityValue(valueLabel)
    .accessibilityAdjustableAction { direction in
      switch direction {
      case .increment: nudge(1)
      case .decrement: nudge(-1)
      @unknown default: break
      }
    }
  }

  // MARK: Geometry

  private var height: CGFloat {
    switch theme.style {
    case .bloom: 28
    case .retro: 22
    default: 20
    }
  }
  private func fraction(of v: Double) -> Double {
    let span = range.upperBound - range.lowerBound
    return span > 0 ? min(max((v - range.lowerBound) / span, 0), 1) : 0
  }
  private var fraction: Double { fraction(of: value) }
  /// Where the fill starts: the low end, or for a rate its usual setting.
  private var start: Double {
    purpose == .rate ? fraction(of: origin ?? (range.lowerBound + range.upperBound) / 2) : 0
  }
  /// Stops worth drawing: only when there are few enough to tell apart.
  private var stops: Int? {
    guard let step else { return nil }
    let n = Int(((range.upperBound - range.lowerBound) / step).rounded()) + 1
    return n > 1 && n <= 12 ? n : nil
  }
  /// Tick positions, as fractions: the stops, or tenths when there are none.
  private var ticks: [Double] {
    if let stops { return (0..<stops).map { Double($0) / Double(stops - 1) } }
    return (0...10).map { Double($0) / 10 }
  }
  private func set(fraction: Double) {
    let f = min(max(fraction, 0), 1)
    var new = range.lowerBound + f * (range.upperBound - range.lowerBound)
    if let step { new = (new / step).rounded() * step }
    new = min(max(new, range.lowerBound), range.upperBound)
    if new != value { value = new }
  }
  private func nudge(_ by: Double) {
    let amount = step ?? (range.upperBound - range.lowerBound) / 10
    value = min(max(value + by * amount, range.lowerBound), range.upperBound)
  }

  @ViewBuilder private func track(width: CGFloat) -> some View {
    switch theme.style {
    case .folio: folio(width)
    case .bloom: bloom(width)
    default: retro(width)
    }
  }

  // MARK: Folio

  /// A ruler: a fine rule, ticks, a line from the start to a slim upright marker. Strength and
  /// tempo take the rust accent; amounts stay in ink. A rate's usual setting has a taller tick.
  private func folio(_ width: CGFloat) -> some View {
    let x = width * fraction
    let from = width * start
    let ink = purpose == .amount ? theme.text : theme.primary
    let lo = min(fraction, start)
    let hi = max(fraction, start)
    return ZStack(alignment: .leading) {
      Rectangle().fill(theme.hairline).frame(height: 1)
      Rectangle().fill(ink).frame(width: abs(x - from), height: 1.5).offset(x: min(x, from))
      ForEach(Array(ticks.enumerated()), id: \.offset) { _, t in
        let usual = purpose == .rate && abs(t - start) < 0.001
        let inside = stops != nil && t >= lo - 0.001 && t <= hi + 0.001
        Rectangle()
          .fill(inside ? ink : theme.secondaryText.opacity(usual ? 1 : 0.6))
          .frame(width: 1, height: usual ? 12 : (stops == nil ? 4 : 6))
          .offset(x: width * t - 0.5)
      }
      RoundedRectangle(cornerRadius: 1).fill(ink)
        .frame(width: 3, height: 16)
        .offset(x: min(max(x - 1.5, 0), width - 3))
    }
  }

  // MARK: Bloom

  /// Material's thick tonal track and a pill handle with a gap of canvas around it. Levels show
  /// a dot at each stop; a rate fills from its centre mark, as Material's centred slider does.
  private func bloom(_ width: CGFloat) -> some View {
    let x = width * fraction
    let from = width * start
    return ZStack(alignment: .leading) {
      Capsule().fill(theme.primaryContainer).frame(height: 14)
      if purpose == .rate {
        Rectangle().fill(theme.primary).frame(width: abs(x - from), height: 14)
          .offset(x: min(x, from))
        Capsule().fill(theme.onPrimaryContainer).frame(width: 2, height: 8).offset(x: from - 1)
      } else {
        Capsule().fill(theme.primary).frame(width: max(x, 14), height: 14)
      }
      if purpose == .level, let stops {
        ForEach(0..<stops, id: \.self) { i in
          let on = Double(i) / Double(stops - 1) <= fraction
          Circle().fill(on ? theme.onPrimary : theme.primary)
            .frame(width: 4, height: 4)
            .offset(x: (width - 14) * CGFloat(i) / CGFloat(stops - 1) + 5)
        }
      }
      Capsule().fill(theme.primary)
        .frame(width: 5, height: 28)
        .padding(.horizontal, 3).background(theme.canvas, in: Capsule())
        .offset(x: min(max(x - 5.5, -3), width - 8))
    }
    .clipShape(Rectangle())
  }

  // MARK: Retro

  /// DJ hardware on the pixel grid, with a square fader cap that lands on whole cells.
  /// Level: a meter of cells in the spectrum, yellow to red, the one place it is allowed here.
  /// Amount: an even bar of ink cells, with no spectrum, as settings and work surfaces are quiet.
  /// Rate: a pitch scale of thin lines lit in the action colour from the usual setting.
  /// The value itself is always said in words beside or in the label.
  private func retro(_ width: CGFloat) -> some View {
    let rate = purpose == .rate
    let cell: CGFloat = rate ? 2 : 6
    let gap: CGFloat = rate ? 4 : 2
    let pitch = cell + gap
    let count = max(Int((width + gap) / pitch), 2)
    let lo = min(fraction, start)
    let hi = max(fraction, start)
    let usual = Int((start * Double(count - 1)).rounded())
    let x = width * fraction
    return ZStack(alignment: .leading) {
      HStack(spacing: gap) {
        ForEach(0..<count, id: \.self) { i in
          let centre = (Double(i) + 0.5) / Double(count)
          let lit = rate ? (i == usual || (centre >= lo && centre <= hi)) : (centre > lo && centre < hi)
          Rectangle()
            .fill(lit ? retroColour(i, of: count) : theme.hairline)
            .frame(width: cell, height: retroHeight(i, usual: usual))
        }
      }
      .frame(height: 22, alignment: .center)
      if !rate, let stops {
        ForEach(0..<stops, id: \.self) { i in
          Rectangle().fill(theme.text)
            .frame(width: 2, height: 2)
            .offset(x: (width - 2) * CGFloat(i) / CGFloat(stops - 1), y: 10)
        }
      }
      // The fader cap: a square block with a 1pt rule and a dark groove, on whole points.
      ZStack {
        Rectangle().fill(theme.surface)
        Rectangle().strokeBorder(theme.text, lineWidth: 1)
        Rectangle().fill(rate ? theme.primary : theme.text).frame(width: 2, height: 10)
      }
      .frame(width: 12, height: 20)
      .offset(x: min(max(((x - 6) / pitch).rounded() * pitch, 0), width - 12))
    }
  }
  private func retroColour(_ i: Int, of count: Int) -> Color {
    switch purpose {
    case .level: PixelSpectrum.colors[min(5, i * 6 / count)]
    case .amount: theme.text
    case .rate: theme.primary
    }
  }
  private func retroHeight(_ i: Int, usual: Int) -> CGFloat {
    switch purpose {
    case .level: i % 2 == 0 ? 10 : 6
    case .amount: 8
    case .rate: i == usual ? 16 : (abs(i - usual) % 4 == 0 ? 10 : 5)
    }
  }
}
