import SwiftUI

/// Where a slide switch's thumb sits and which option is under it.
struct SlideTrack: Equatable {
  let count: Int
  let width: CGFloat
  /// The thumb's leading edge with the pointer at its centre, held inside the track.
  func thumb(at x: CGFloat) -> CGFloat { min(max(x - width / 2, 0), width * CGFloat(max(count - 1, 0))) }
  /// The option nearest a pointer, holding at the ends when it slides past.
  func index(at x: CGFloat) -> Int { min(max(Int((x / width).rounded(.down)), 0), max(count - 1, 0)) }
}

/// A few options as one sliding switch, such as Solo, Group and Council. Click one, or press and
/// drag: the thumb follows the pointer and settles on the nearest option, chosen on release.
///
/// It is drawn in the window's style, as `StyledSlider` is. Native matches the Home, Atlas and
/// Chat switch: a light pill in a soft capsule. Folio is a ruler: titles over a fine rule with
/// ticks between them, and a rust marker that slides along it. Bloom is Material's tonal track
/// with a filled pill that tightens while held. Retro is hardware: a recessed tray of mono
/// legends under a fader cap with a lit groove. Only the drawing changes; pointer, keyboard and
/// VoiceOver work the same in every style.
struct SlideSwitch<Value: Hashable & Sendable>: View {
  let label: String
  let options: [Value]
  let selection: Value
  let title: (Value) -> String
  let choose: @MainActor @Sendable (Value) -> Void
  @Environment(\.theme) private var theme
  @Environment(\.colorScheme) private var scheme
  @Environment(\.isEnabled) private var enabled
  @Environment(\.accessibilityReduceMotion) private var reduced
  @ScaledMetric(relativeTo: .callout) private var usual: CGFloat = 74
  @ScaledMetric(relativeTo: .callout) private var height: CGFloat = 26
  /// The whole track as laid out, which is narrower than usual in a small window.
  @State private var measured: CGFloat = 0
  private var full: CGFloat { usual * CGFloat(max(options.count, 1)) }
  private var width: CGFloat { max((measured > 0 ? measured : full) / CGFloat(max(options.count, 1)), 1) }
  /// The pointer's place along the track while it is pressed.
  @State private var pointer: CGFloat?

  private var slide: Animation? {
    reduced ? nil : theme.isNative ? .snappy(duration: 0.22) : theme.animation
  }
  private var track: SlideTrack { SlideTrack(count: options.count, width: width) }
  private var chosen: Int { options.firstIndex(of: selection) ?? 0 }
  var body: some View {
    let under = pointer.map(track.index(at:)) ?? chosen
    ZStack(alignment: .leading) {
      thumb.frame(width: width, height: height).accessibilityHidden(true)
        .offset(x: (pointer.map(track.thumb(at:)) ?? width * CGFloat(chosen)).rounded())
        // An option chosen elsewhere, such as with a command, slides the thumb too. Only the
        // thumb: animating the whole switch sent its words flying in as a chat opened.
        .animation(slide, value: selection)
      HStack(spacing: 0) {
        ForEach(Array(options.enumerated()), id: \.element) { index, option in
          words(title(option), chosen: index == under)
            .lineLimit(1).minimumScaleFactor(0.7)
            .padding(.horizontal, 6).frame(maxWidth: .infinity).frame(height: height)
            // Each option is its own button where it is drawn. A stand-in Picker reported its
            // segments elsewhere, so a press by position chose the wrong one.
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(title(option))
            .accessibilityAddTraits(option == selection ? [.isButton, .isSelected] : .isButton)
            .accessibilityAction { settle(option) }
        }
      }
    }
    .frame(idealWidth: full, maxWidth: full)
    .onGeometryChange(for: CGFloat.self, of: \.size.width) { measured = $0 }
    .contentShape(Rectangle())
    .gesture(
      DragGesture(minimumDistance: 0)
        .onChanged { drag in
          // A press glides to the option under it; after that the thumb stays with the pointer.
          let moved = abs(drag.translation.width) > 2
          let next = moved ? drag.location.x : (CGFloat(track.index(at: drag.location.x)) + 0.5) * width
          withAnimation(reduced ? nil : moved ? .interactiveSpring(duration: 0.12) : slide) {
            pointer = next
          }
        }
        .onEnded { drag in settle(options[track.index(at: drag.location.x)]) })
    .padding(theme.style == .folio ? 0 : theme.style == .retro ? 3 : 2)
    .background { tray.accessibilityHidden(true) }
    .opacity(enabled ? 1 : 0.5)
    .focusable(enabled, interactions: .activate)
    .onMoveCommand { direction in
      let step = direction == .left ? -1 : direction == .right ? 1 : 0
      guard step != 0, options.indices.contains(chosen + step) else { return }
      settle(options[chosen + step])
    }
    .onChange(of: enabled) { if !enabled { pointer = nil } }
    .accessibilityElement(children: .contain)
    .accessibilityLabel(label)
  }

  // MARK: Drawing

  @ViewBuilder private func words(_ text: String, chosen: Bool) -> some View {
    switch theme.style {
    case .native:
      Text(text).font(.callout).foregroundStyle(chosen ? .primary : .secondary)
    case .folio:
      Text(text).editrFont(.callout, weight: chosen ? .semibold : .regular)
        .foregroundStyle(chosen ? theme.text : theme.secondaryText)
        .padding(.bottom, 4)
    case .bloom:
      Text(text).editrFont(.callout, weight: .medium)
        .foregroundStyle(chosen ? theme.onPrimary : theme.onPrimaryContainer)
    case .retro:
      Text(text).font(theme.eyebrow).textCase(.uppercase).tracking(theme.eyebrowTracking)
        .foregroundStyle(chosen ? theme.canvas : theme.secondaryText)
    }
  }

  @ViewBuilder private var thumb: some View {
    switch theme.style {
    case .native:
      Capsule().fill(scheme == .dark ? Color.white.opacity(0.2) : .white)
        .shadow(color: .black.opacity(0.15), radius: 1.5, y: 0.5)
    case .folio:
      VStack(spacing: 0) {
        Spacer(minLength: 0)
        RoundedRectangle(cornerRadius: 1).fill(theme.primary).frame(height: 3).padding(.horizontal, 8)
      }
    case .bloom:
      Capsule().fill(theme.primary).padding(pointer == nil ? 0 : 2)
    case .retro:
      ZStack(alignment: .top) {
        RoundedRectangle(cornerRadius: 2).fill(theme.text)
        Rectangle().fill(PixelSpectrum.colors[3]).frame(width: 12, height: 2).offset(y: 2)
      }
    }
  }

  @ViewBuilder private var tray: some View {
    switch theme.style {
    case .native:
      Capsule().fill(Color.primary.opacity(0.07))
    case .folio:
      VStack(spacing: 0) {
        Spacer(minLength: 0)
        ZStack(alignment: .bottomLeading) {
          Rectangle().fill(theme.hairline).frame(height: 1)
          ForEach(0...options.count, id: \.self) { tick in
            Rectangle().fill(theme.secondaryText.opacity(0.6)).frame(width: 1, height: 6)
              .offset(x: min(width * CGFloat(tick), width * CGFloat(options.count) - 1))
          }
        }.padding(.bottom, 1)
      }
    case .bloom:
      Capsule().fill(theme.primaryContainer)
    case .retro:
      RoundedRectangle(cornerRadius: 3).fill(theme.hairline.opacity(0.35))
        .overlay(RoundedRectangle(cornerRadius: 3).strokeBorder(theme.hairline, lineWidth: 1))
    }
  }

  /// A choice may not take, as when Code opens its setup first; the thumb then goes back by itself.
  private func settle(_ option: Value) {
    withAnimation(slide) {
      pointer = nil
      if option != selection { choose(option) }
    }
  }
}
