import SwiftUI

/// What shows while an AI thinks or a task runs with no measure of progress, drawn in the
/// window's style. Native keeps the system's dots and Retro its pixel crest. Folio rules a fine
/// rust line with a slim nib, as its sliders mark a value, then lets the ink fade and rules it
/// again. Bloom turns and morphs a scalloped shape in a tonal circle, as Material's loading
/// indicator does. Each moves only while it's on screen in an active window, and holds one still
/// pose under Reduce Motion.
struct ThinkingMark: View {
  /// The colour of whoever is thinking, such as an AI's own colour in a chat.
  var tint: Color? = nil
  /// Smaller, for progress beside a label.
  var compact = false
  @Environment(\.theme) private var theme
  @Environment(\.accessibilityReduceMotion) private var reduced
  @Environment(\.scenePhase) private var phase

  var body: some View {
    switch theme.style {
    case .retro: PixelActivity(writing: !compact)
    case .folio: clock(still: 0.55) { folio($0) }.frame(width: compact ? 28 : 40, height: 16)
    case .bloom:
      let size: CGFloat = compact ? 18 : 28
      clock(still: 0.3) { bloom($0, size: size) }.frame(width: size, height: size)
    default:
      Image(systemName: "ellipsis").editrFont(.title3).foregroundStyle(tint ?? theme.primary)
        .symbolEffect(.variableColor.iterative, options: .repeating, isActive: !reduced)
        .padding(.horizontal, 12).padding(.vertical, 6)
        .background((tint ?? theme.primary).opacity(0.14), in: Capsule())
    }
  }

  /// Seconds since a fixed point while moving; `still` when paused, for the one still pose.
  private func clock(still: Double, _ draw: @escaping (Double) -> some View) -> some View {
    let paused = reduced || phase != .active
    return TimelineView(.animation(minimumInterval: 1.0 / 30, paused: paused)) { context in
      draw(paused ? still : context.date.timeIntervalSinceReferenceDate)
    }
    .accessibilityHidden(true)
  }

  /// A nib rules the line left to right, the ink holds, then fades and the next line starts.
  private func folio(_ t: Double) -> some View {
    let ink = theme.primary
    let hairline = theme.hairline
    return Canvas { ctx, size in
      let period = 1.8
      let p = t < 10 ? t : t.truncatingRemainder(dividingBy: period) / period
      let writing = min(p / 0.6, 1)
      let fade = p < 0.75 ? 1 : max(0, 1 - (p - 0.75) / 0.25)
      let y = size.height - 4
      ctx.fill(Path(CGRect(x: 0, y: y, width: size.width, height: 1)), with: .color(hairline))
      let head = (size.width - 3) * writing
      ctx.fill(Path(CGRect(x: 0, y: y - 0.25, width: head, height: 1.5)), with: .color(ink.opacity(fade)))
      // The nib stands at the head while it writes, and lifts away as the ink fades.
      let nib = CGRect(x: head, y: y - 9, width: 3, height: 11)
      ctx.fill(Path(roundedRect: nib, cornerRadius: 1), with: .color(ink.opacity(p < 0.6 ? 1 : fade)))
    }
  }

  /// A seven-lobed shape that turns, its lobes swelling and settling, in a tonal circle.
  private func bloom(_ t: Double, size: CGFloat) -> some View {
    let ink = tint ?? theme.primary
    return Canvas { ctx, canvas in
      let centre = CGPoint(x: canvas.width / 2, y: canvas.height / 2)
      ctx.fill(Path(ellipseIn: CGRect(origin: .zero, size: canvas)), with: .color(ink.opacity(0.16)))
      let lobes = 7.0
      let swell = 0.09 + 0.07 * sin(t * 2 * .pi / 1.4)
      let turn = t * 2 * .pi / 2.4
      let radius = size * 0.3 * (1 + 0.06 * sin(t * 2 * .pi / 1.4 + .pi / 2))
      var shape = Path()
      for step in 0...96 {
        let angle = Double(step) / 96 * 2 * .pi
        let r = radius * (1 + swell * cos(lobes * angle))
        let point = CGPoint(x: centre.x + r * cos(angle + turn), y: centre.y + r * sin(angle + turn))
        if step == 0 { shape.move(to: point) } else { shape.addLine(to: point) }
      }
      shape.closeSubpath()
      ctx.fill(shape, with: .color(ink))
    }
  }
}

/// The composer's one row height: the message field, the attach, dictation, Live and send
/// buttons and the model chip all stand this tall, so they line up in every style.
enum ComposerRow {
  static let height: CGFloat = 30
}

/// One row while the message field has room beside the buttons. In a narrow window the field
/// takes a row of its own above them, instead of shrinking to a few letters a line. It is one
/// layout, so the field keeps its focus and cursor when the window is resized.
struct ComposerLayout: Layout {
  struct Field: LayoutValueKey { static let defaultValue = false }
  static let minimumField: CGFloat = 240
  var spacing: CGFloat = 10

  /// The field's width, and whether it needs its own row.
  static func field(width: CGFloat, buttons: [CGFloat], spacing: CGFloat) -> (width: CGFloat, alone: Bool) {
    let left = width - buttons.reduce(0, +) - spacing * CGFloat(buttons.count)
    return left < minimumField ? (width, true) : (left, false)
  }
  private func measure(_ width: CGFloat, _ views: Subviews) -> (sizes: [CGSize], alone: Bool, row: CGFloat, text: CGFloat) {
    var sizes = views.map { $0[Field.self] ? .zero : $0.sizeThatFits(.unspecified) }
    let buttons = views.indices.filter { !views[$0][Field.self] }
    let fit = Self.field(width: width, buttons: buttons.map { sizes[$0].width }, spacing: spacing)
    var text: CGFloat = 0
    for index in views.indices where views[index][Field.self] {
      text = views[index].sizeThatFits(ProposedViewSize(width: fit.width, height: nil)).height
      sizes[index] = CGSize(width: fit.width, height: text)
    }
    return (sizes, fit.alone, buttons.map { sizes[$0].height }.max() ?? 0, text)
  }
  func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
    let width = proposal.width.flatMap { $0.isFinite ? $0 : nil } ?? 640
    let all = measure(width, subviews)
    return CGSize(width: width, height: all.alone ? all.text + spacing + all.row : max(all.text, all.row))
  }
  func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
    let all = measure(bounds.width, subviews)
    var x = bounds.minX
    // On their own row, the buttons after the field keep to the trailing edge.
    let used = subviews.indices.filter { !subviews[$0][Field.self] }.map { all.sizes[$0].width + spacing }.reduce(-spacing, +)
    for index in subviews.indices {
      let size = all.sizes[index]
      if subviews[index][Field.self], all.alone {
        subviews[index].place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(size))
        x += max(0, bounds.width - used)
      } else {
        subviews[index].place(at: CGPoint(x: x, y: bounds.maxY), anchor: .bottomLeading, proposal: ProposedViewSize(size))
        x += size.width + spacing
      }
    }
  }
}

/// The Live button's face in the window's style, with a red dot that pulses while on air.
/// Native keeps the waveform symbol. Retro is a camera's tally light: a pixel record dot and LIVE
/// in mono; live, the dot pulses at its eight ticks a second and throws a ring of pixels that
/// steps outward and goes out, like a signal. Folio is a fine-ruled pill with a dot and LIVE in
/// small capitals; live, it fills with rust, the red dot swells and settles, and a ring spreads
/// from it like ink on paper. Bloom is a tonal circle that springs open into a filled pill with a
/// pulsing red dot and bars that follow the microphone, inside a soft glow that swells with your
/// voice. Only a live session moves; Reduce Motion holds a steady red dot.
struct LiveMark: View {
  let on: Bool
  /// The microphone's level, 0 to 1, while live.
  var level: Float = 0
  @Environment(\.theme) private var theme
  @Environment(\.accessibilityReduceMotion) private var reduced
  @Environment(\.scenePhase) private var phase

  var body: some View {
    switch theme.style {
    case .retro: retro
    case .folio: folio
    case .bloom: bloom
    default:
      Image(systemName: "waveform.circle.fill").font(.system(size: 26))
        .foregroundStyle(on ? AnyShapeStyle(.orange) : AnyShapeStyle(.secondary))
        .symbolEffect(.variableColor.iterative, options: .repeating, isActive: on && !reduced)
        .frame(width: ComposerRow.height, height: ComposerRow.height)
    }
  }

  private var moving: Bool { on && !reduced && phase == .active }

  // MARK: Retro

  private static let red = PixelSpectrum.colors[5]
  private static let dot = ["0110", "1111", "1111", "0110"]

  private var retro: some View {
    HStack(spacing: 5) {
      TimelineView(.animation(minimumInterval: 0.125, paused: !moving)) { context in
        // Eight ticks a beat: the dot is full for five and dim for three, and on the beat a ring
        // of pixels leaves it, one cell further out a tick, fading as it goes.
        let tick = moving ? Int(context.date.timeIntervalSinceReferenceDate * 8) % 8 : 0
        Canvas { ctx, size in
          let mid = size.width / 2
          if on && moving && tick < 4 {
            let reach = CGFloat(5 + tick * 2)
            let fade = 0.55 - Double(tick) * 0.13
            for (dx, dy) in [(-1.0, 0.0), (1, 0), (0, -1), (0, 1), (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7)] {
              let x = (mid + dx * reach - 1).rounded(), y = (mid + dy * reach - 1).rounded()
              ctx.fill(Path(CGRect(x: x, y: y, width: 2, height: 2)), with: .color(Self.red.opacity(fade)))
            }
          }
          let lit = !moving || tick < 5
          for (row, cells) in Self.dot.enumerated() {
            for (column, cell) in cells.enumerated() where cell == "1" {
              ctx.fill(Path(CGRect(x: mid - 4 + CGFloat(column * 2), y: mid - 4 + CGFloat(row * 2), width: 2, height: 2)),
                with: .color(on ? (lit ? Self.red : Self.red.opacity(0.35)) : theme.secondaryText))
            }
          }
        }
      }
      .frame(width: 18, height: 18)
      Text("LIVE").font(theme.eyebrow).tracking(theme.eyebrowTracking)
        .foregroundStyle(on ? theme.text : theme.secondaryText).fixedSize()
    }
    .padding(.leading, 5).padding(.trailing, 9).frame(height: ComposerRow.height)
    .overlay(RoundedRectangle(cornerRadius: 3).strokeBorder(on ? Self.red : theme.hairline, lineWidth: 1))
  }

  // MARK: Folio

  private var folio: some View {
    HStack(spacing: 5) {
      TimelineView(.animation(minimumInterval: 1.0 / 30, paused: !moving)) { context in
        // A beat every 1.6 seconds: the red dot swells and settles, and a ring spreads from it
        // and thins away, like ink taken up by paper.
        let beat = moving ? context.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.6) / 1.6 : 1
        let swell = moving && beat < 0.4 ? 1 + 0.35 * sin(beat / 0.4 * .pi) : 1
        ZStack {
          if on && moving {
            Circle().strokeBorder(Self.red.opacity(0.7 * (1 - beat)), lineWidth: 1)
              .frame(width: 7 + 12 * beat, height: 7 + 12 * beat)
          }
          Circle()
            .fill(on ? Self.red : .clear)
            .overlay(Circle().strokeBorder(on ? theme.onPrimary.opacity(0.9) : theme.primary, lineWidth: on ? 1 : 1.2))
            .frame(width: 7, height: 7).scaleEffect(swell)
        }
      }
      .frame(width: 14, height: 14)
      Text("Live").editrFont(.caption2, weight: .semibold).textCase(.uppercase).tracking(1.2)
        .foregroundStyle(on ? theme.onPrimary : theme.secondaryText).fixedSize()
    }
    .padding(.horizontal, 10).frame(height: ComposerRow.height)
    .background {
      let pill = RoundedRectangle(cornerRadius: ComposerRow.height / 2, style: .continuous)
      if on { pill.fill(theme.primary) } else { pill.inset(by: 0.5).stroke(theme.hairline, lineWidth: 1) }
    }
    .fixedSize()
  }

  // MARK: Bloom

  private var bloom: some View {
    HStack(spacing: 6) {
      if on {
        TimelineView(.animation(minimumInterval: 1.0 / 30, paused: !moving)) { context in
          let beat = moving ? context.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.2) / 1.2 : 1
          Circle().fill(Self.red).frame(width: 7, height: 7)
            .background(Circle().fill(Self.red.opacity(0.4 * (1 - beat))).frame(width: 7 + 9 * beat, height: 7 + 9 * beat))
        }
        .frame(width: 16, height: 16)
        bars
        Text("Live").editrFont(.caption, weight: .semibold).foregroundStyle(theme.onPrimary).fixedSize()
      } else {
        Image(systemName: "waveform").editrFont(.callout).foregroundStyle(theme.text)
      }
    }
    .padding(.horizontal, on ? 10 : 0).frame(minWidth: ComposerRow.height).frame(height: ComposerRow.height)
    .background(on ? theme.primary : theme.secondaryContainer, in: Capsule())
    // A soft glow that swells with your voice.
    .background {
      if on && !reduced { Capsule().fill(theme.primary.opacity(0.22)).padding(-2 - 5 * CGFloat(level)) }
    }
    // Opening into a pill springs, as Material's expressive motion does.
    .animation(reduced ? nil : .spring(response: 0.35, dampingFraction: 0.62), value: on)
    .animation(reduced ? nil : .easeOut(duration: 0.12), value: level)
  }

  /// Three bars that follow the microphone, so a live session shows it hears.
  private var bars: some View {
    let heard = reduced ? 0.4 : CGFloat(level)
    return HStack(spacing: 2) {
      ForEach([0.6, 1.0, 0.75], id: \.self) { share in
        Capsule().fill(theme.onPrimary).frame(width: 3, height: 5 + 11 * heard * share)
      }
    }
    .frame(height: 16)
  }
}

/// The dictation button's face, watching only the microphone's level.
struct DictationButtonFace: View {
  @ObservedObject var dictation: Dictation
  @ObservedObject var meter: LevelMeter
  init(_ dictation: Dictation) {
    self.dictation = dictation
    meter = dictation.meter
  }
  var body: some View { DictationMark(listening: dictation.listening, level: meter.level) }
}

/// Dictation, as in Claude Code: an outline microphone, and while it listens a small meter of
/// bars that follow your voice, which stops listening when clicked. The bars show what the
/// microphone measures, so they move only with sound; Reduce Motion shows a filled microphone.
struct DictationMark: View {
  let listening: Bool
  var level: Float = 0
  @Environment(\.theme) private var theme
  @Environment(\.accessibilityReduceMotion) private var reduced
  @State private var heard: [Float] = Array(repeating: 0, count: 5)

  var body: some View {
    Group {
      if listening && !reduced {
        HStack(spacing: 2) {
          ForEach(heard.indices, id: \.self) { i in
            let height = 4 + 14 * CGFloat(heard[i])
            if theme.style == .retro {
              Rectangle().fill(theme.primary).frame(width: 3, height: (height / 2).rounded() * 2)
            } else {
              Capsule().fill(theme.primary).frame(width: 3, height: height)
            }
          }
        }
        .frame(width: 40, height: ComposerRow.height)
        .background(theme.primary.opacity(0.14),
          in: RoundedRectangle(cornerRadius: theme.style == .retro ? 3 : 13, style: .continuous))
        .animation(.easeOut(duration: 0.1), value: heard)
      } else {
        Image(systemName: listening ? "mic.fill" : "mic")
          .editrFont(.title3)
          .foregroundStyle(listening ? AnyShapeStyle(theme.primary) : AnyShapeStyle(.secondary))
          .frame(width: ComposerRow.height, height: ComposerRow.height)
      }
    }
    .onChange(of: level) { heard = Array((heard + [level]).suffix(5)) }
    .onChange(of: listening) { if !listening { heard = Array(repeating: 0, count: 5) } }
  }
}
