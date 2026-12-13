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
/// draws DJ hardware on the pixel grid: a recessed tray of cells lit in the spectrum for effort
/// (a small landmark, as RETRO.md allows) or in ink for amounts, under a dark fader cap, and a
/// pitch scale for rates. All of them snap to whole cells and move in steps. `marks` names the
/// stops under the track, such as MIN · LOW · MED · HIGH · MAX. Keyboard, VoiceOver and
/// snapping are the same in every style; only the drawing changes.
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
  /// Words under the track, one per stop, spread from end to end. The current one is in ink.
  var marks: [String] = []
  /// Work is under way that this slider sets, such as an AI writing: Retro's meter pulses.
  var active: Bool = false
  @Environment(\.theme) private var theme
  @Environment(\.controlActiveState) private var windowState
  /// Retro: cells above the value that light when it moves and fall back a step per tick.
  @State private var peak = 0
  @State private var falling: Task<Void, Never>?
  /// Bloom: the handle narrows while held, as Material's does.
  @State private var pressing = false
  @Environment(\.accessibilityReduceMotion) private var reduced
  @Environment(\.isEnabled) private var enabled
  @FocusState private var focused: Bool
  /// The arrow keys have moved this slider since it took focus.
  @State private var keyed = false

  var body: some View {
    HStack(spacing: 8) {
      if let low { end(low) }
      VStack(spacing: 4) {
        if theme.isNative { native } else { drawn }
        if !marks.isEmpty { scale }
      }
      if let high { end(high) }
    }
  }

  /// The stops' words under the track. Retro sets them in its mono eyebrow with dots between,
  /// as a hardware fader's legend; the other styles use small captions.
  private var scale: some View {
    let current = step.map { Int(((value - range.lowerBound) / $0).rounded()) }
    return HStack(spacing: 0) {
      ForEach(Array(marks.enumerated()), id: \.offset) { index, mark in
        if index > 0 {
          Spacer(minLength: 4)
          if theme.style == .retro {
            Text("·").editrFont(.caption2).foregroundStyle(.tertiary)
            Spacer(minLength: 4)
          }
        }
        Group {
          if theme.style == .retro {
            Text(mark).font(theme.eyebrow).textCase(.uppercase).tracking(theme.eyebrowTracking)
          } else {
            Text(mark).editrFont(.caption2)
          }
        }
        .foregroundStyle(index == current ? theme.text : theme.secondaryText)
        .lineLimit(1).fixedSize()
      }
    }
    .padding(.horizontal, theme.style == .retro ? 1 : 0)
    .accessibilityHidden(true)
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
      // Retro's meter moves only while work runs, at its eight ticks a second, and stops when
      // the window is in the background or Reduce Motion is on. Nothing runs on an idle page.
      Group {
        if pulsing {
          TimelineView(.periodic(from: .now, by: 0.125)) { context in
            track(width: width, tick: Int(context.date.timeIntervalSinceReferenceDate * 8))
          }
        } else {
          track(width: width, tick: nil)
        }
      }
      .frame(width: width, height: proxy.size.height)
      .contentShape(Rectangle())
      .gesture(
        DragGesture(minimumDistance: 0)
          .onChanged { drag in
            if !pressing { pressing = true }
            set(fraction: (drag.location.x - inset) / max(width - inset * 2, 1))
          }
          .onEnded { _ in pressing = false }
      )
    }
    .frame(height: height)
    .frame(minWidth: 80)
    .focusable()
    .focusEffectDisabled()
    .focused($focused)
    .onKeyPress(.leftArrow) { keyed = true; nudge(-1); return .handled }
    .onKeyPress(.rightArrow) { keyed = true; nudge(1); return .handled }
    .onChange(of: focused) { if !focused { keyed = false } }
    .opacity(enabled ? 1 : 0.45)
    .onChange(of: value) { flash() }
    .animation(reduced ? nil : theme.animation, value: pressing)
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

  /// Keyboard focus shows as a ring around the handle alone, never a border around the slider,
  /// and only for the keyboard: after an arrow key, or always with Full Keyboard Access.
  private var ringed: Bool {
    focused && (keyed || NSApplication.shared.isFullKeyboardAccessEnabled)
  }
  private func ring(_ radius: CGFloat) -> some View {
    RoundedRectangle(cornerRadius: radius + 2).strokeBorder(theme.primary, lineWidth: 2).padding(-3)
      .opacity(ringed ? 1 : 0)
  }

  private var height: CGFloat {
    switch theme.style {
    case .bloom: 28
    case .retro: purpose == .rate ? 22 : 26
    default: 20
    }
  }
  /// Retro's cap stops at the ends of its tray, so its centre runs half a cap in from each end.
  private var inset: CGFloat { theme.style == .retro && purpose != .rate ? 7 : 0 }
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

  private var pulsing: Bool {
    active && theme.style == .retro && !reduced && windowState != .inactive
  }
  /// Retro: a move lights three cells above the value, like a VU meter's peak, which fall back
  /// one a tick. Nothing moves under Reduce Motion.
  private func flash() {
    guard theme.style == .retro, !reduced else { return }
    peak = 3
    falling?.cancel()
    falling = Task { @MainActor in
      while peak > 0 {
        try? await Task.sleep(for: .milliseconds(125))
        guard !Task.isCancelled else { return }
        peak -= 1
      }
    }
  }

  @ViewBuilder private func track(width: CGFloat, tick: Int?) -> some View {
    switch theme.style {
    case .folio: folio(width)
    case .bloom: bloom(width)
    default: retro(width, tick: tick)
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
        .overlay(ring(1))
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
        .frame(width: pressing ? 3 : 5, height: 28)
        .padding(.horizontal, pressing ? 4 : 3).background(theme.canvas, in: Capsule())
        .overlay(ring(6))
        .offset(x: min(max(x - 5.5, -3), width - 8))
    }
    .clipShape(Rectangle())
  }

  // MARK: Retro

  @ViewBuilder private func retro(_ width: CGFloat, tick: Int?) -> some View {
    if purpose == .rate { retroRate(width, tick: tick) } else { retroMeter(width, tick: tick) }
  }

  /// A recessed tray of square-cornered cells under a dark fader cap, compact enough for a
  /// popover. Effort lights the cells in the spectrum, yellow to red, the one place it is
  /// allowed here; amounts light them in ink. Cells and cap sit on whole points. While work
  /// runs, a dim cell travels through the lit ones at eight ticks a second.
  private func retroMeter(_ width: CGFloat, tick: Int?) -> some View {
    let pad: CGFloat = 3
    let cell: CGFloat = 7
    let gap: CGFloat = 2
    let pitch = cell + gap
    let inner = max(width - pad * 2, pitch)
    let count = max(Int((inner + gap) / pitch), 2)
    let lead = ((inner - (CGFloat(count) * pitch - gap)) / 2).rounded(.down) + pad
    let centre = { (i: Int) in lead + CGFloat(i) * pitch + cell / 2 }
    // The cap's centre: on the value, or for a continuous slider on the nearest cell.
    var x = inset + (width - inset * 2) * fraction
    if step == nil {
      let nearest = min(max(Int(((x - lead - cell / 2) / pitch).rounded()), 0), count - 1)
      x = centre(nearest)
    }
    let lit = (0..<count).filter { centre($0) <= x + 0.5 }.count
    let crest = tick.map { lit > 1 ? $0 % lit : -1 } ?? -1
    return ZStack(alignment: .leading) {
      RoundedRectangle(cornerRadius: 3).fill(theme.hairline.opacity(0.35))
        .overlay(RoundedRectangle(cornerRadius: 3).strokeBorder(theme.hairline, lineWidth: 1))
        .frame(height: 18)
      HStack(spacing: gap) {
        ForEach(0..<count, id: \.self) { i in
          let on = i < lit
          // The peak above the value after a move, half lit, falling back a cell a tick.
          let peaked = !on && i < lit + peak
          Rectangle()
            .fill(on || peaked ? retroColour(i, of: count) : theme.hairline)
            .opacity(on ? (i == crest ? 0.5 : 1) : peaked ? 0.45 : 1)
            .frame(width: cell, height: 12)
        }
      }
      .offset(x: lead)
      // The fader cap: a dark block with a lit groove, standing proud of the tray.
      ZStack(alignment: .top) {
        RoundedRectangle(cornerRadius: 2).fill(theme.text)
        Rectangle().fill(purpose == .level ? PixelSpectrum.colors[3] : theme.canvas)
          .frame(width: 2, height: 9).offset(y: 4)
      }
      .frame(width: 14, height: 26)
      .overlay(ring(2))
      .offset(x: min(max((x - 7).rounded(), 0), width - 14))
    }
  }

  /// A pitch scale of thin lines lit in the action colour from the usual setting, with a square
  /// cap that lands on whole cells.
  private func retroRate(_ width: CGFloat, tick: Int?) -> some View {
    let cell: CGFloat = 2
    let gap: CGFloat = 4
    let pitch = cell + gap
    let count = max(Int((width + gap) / pitch), 2)
    let lo = min(fraction, start)
    let hi = max(fraction, start)
    let usual = Int((start * Double(count - 1)).rounded())
    let x = width * fraction
    let phase = tick ?? 0
    return ZStack(alignment: .leading) {
      HStack(spacing: gap) {
        ForEach(0..<count, id: \.self) { i in
          let centre = (Double(i) + 0.5) / Double(count)
          let lit = i == usual || (centre >= lo && centre <= hi)
          let height: CGFloat = i == usual ? 16 : (abs(i - usual - (lit ? phase : 0)) % 4 == 0 ? 10 : 5)
          Rectangle()
            .fill(lit ? theme.primary : theme.hairline)
            .frame(width: cell, height: height)
        }
      }
      .frame(height: 22, alignment: .center)
      ZStack {
        Rectangle().fill(theme.surface)
        Rectangle().strokeBorder(theme.text, lineWidth: 1)
        Rectangle().fill(theme.primary).frame(width: 2, height: 10)
      }
      .frame(width: 12, height: 20)
      .overlay(ring(0))
      .offset(x: min(max(((x - 6) / pitch).rounded() * pitch, 0), width - 12))
    }
  }
  private func retroColour(_ i: Int, of count: Int) -> Color {
    purpose == .level ? PixelSpectrum.colors[min(5, i * 6 / count)] : theme.text
  }
}
