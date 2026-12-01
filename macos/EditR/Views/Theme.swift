import AppKit
import CoreText
import SwiftUI

/// EditR's three looks. Native follows Apple's own apps and system settings; Folio is warm
/// editorial minimalism; Bloom is Material You, with tones derived from one seed colour.
enum EditRStyle: String, CaseIterable, Identifiable {
  case native, folio, bloom
  var id: Self { self }
  var title: String {
    switch self {
    case .native: "Native"
    case .folio: "Folio"
    case .bloom: "Bloom"
    }
  }
  var summary: String {
    switch self {
    case .native: "Looks like Apple's own apps: system fonts, Liquid Glass and your Mac's accent colour."
    case .folio: "Warm editorial minimalism: parchment paper, serif headings, crisp hairlines and earthy accents."
    case .bloom: "Material You: soft tonal colours from your accent colour, rounded pills and lively motion."
    }
  }
}

/// The fonts bundled for Folio and Bloom, registered for this process when EditR starts.
enum BundledFonts {
  static let serif = "Newsreader"
  static let sans = "Plus Jakarta Sans"
  static let mono = "JetBrains Mono"
  static func register() {
    for url in Bundle.main.urls(forResourcesWithExtension: "ttf", subdirectory: nil) ?? [] {
      CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
    }
  }
}

/// Everything a screen needs to draw in the current style.
struct Theme: Equatable {
  var style: EditRStyle = .native
  var dark = false
  /// Folio headings in the sans-serif instead of the serif.
  var sansHeadings = false
  /// The seed for Bloom's tones and Native's accent: an sRGB colour, or -1 for the Mac's accent.
  var accentRGB = -1
  /// Dusk: dark surroundings in softened greys, never black, with notes on light paper.
  var dusk = false

  var isNative: Bool { style == .native }

  // MARK: Colour roles. Native returns system colours, so it follows macOS exactly.

  /// The window and page background.
  var canvas: Color {
    switch style {
    case .native: Color(nsColor: .windowBackgroundColor)
    case .folio: dusk ? hex(0x262520) : dark ? hex(0x1C1B18) : hex(0xFAF9F5)
    case .bloom: tone(neutral: true, dusk ? 13 : dark ? 6 : 98)
    }
  }
  /// Cards, sidebars and raised panels.
  var surface: Color {
    switch style {
    case .native: Color(nsColor: .controlBackgroundColor)
    case .folio: dusk ? hex(0x2F2E29) : dark ? hex(0x252420) : hex(0xF5F4ED)
    case .bloom: tone(neutral: true, dusk ? 18 : dark ? 12 : 94)
    }
  }
  /// A step above `surface`: fields and nested panels.
  var surfaceHigh: Color {
    switch style {
    case .native: Color(nsColor: .textBackgroundColor)
    case .folio: dusk ? hex(0x383731) : dark ? hex(0x2E2D28) : hex(0xEFEEE6)
    case .bloom: tone(neutral: true, dusk ? 23 : dark ? 17 : 92)
    }
  }
  /// Where notes are read and written. In Dusk it stays light, like a page under a desk lamp,
  /// because long text reads best dark on light.
  var paper: Color {
    guard dusk else { return isNative ? Color(nsColor: .textBackgroundColor) : surfaceHigh }
    switch style {
    case .native: return hex(0xF4F3EF)
    case .folio: return hex(0xF5F4ED)
    case .bloom: return tone(neutral: true, 95)
    }
  }
  var paperInk: Color {
    guard dusk else { return text }
    switch style {
    case .native: return hex(0x1D1D1F)
    case .folio: return hex(0x141413)
    case .bloom: return tone(neutral: true, 10)
    }
  }
  /// Headings and links on the paper: the accent, deep enough to read on a light page.
  var paperAccent: Color {
    guard dusk else { return primary }
    switch style {
    case .native: return accentRGB < 0 ? Color(nsColor: NSColor.controlAccentColor.blended(withFraction: 0.35, of: .black) ?? .systemBlue) : readableAccent(accentRGB, dark: false)
    case .folio: return hex(0xB5583B)
    case .bloom: return tone(40)
    }
  }
  var text: Color {
    switch style {
    case .native: .primary
    case .folio: dark ? hex(0xF0EEE6) : hex(0x141413)
    case .bloom: tone(neutral: true, dark ? 90 : 10)
    }
  }
  var secondaryText: Color {
    switch style {
    case .native: .secondary
    case .folio: dark ? hex(0xA8A59C) : hex(0x5E5D59)
    case .bloom: tone(neutral: true, variant: true, dark ? 80 : 30)
    }
  }
  /// 1px borders.
  var hairline: Color {
    switch style {
    case .native: Color(nsColor: .separatorColor)
    case .folio: dusk ? hex(0x48473F) : dark ? hex(0x3A3934) : hex(0xE5E4DF)
    case .bloom: tone(neutral: true, variant: true, dark ? 30 : 80)
    }
  }
  /// Primary actions and active states.
  var primary: Color {
    switch style {
    case .native: accentRGB < 0 ? .accentColor : readableAccent(accentRGB, dark: dark)
    case .folio: hex(0xD97757)
    case .bloom: tone(dark ? 80 : 40)
    }
  }
  var onPrimary: Color {
    switch style {
    case .native: .white
    case .folio: hex(0xFAF9F5)
    case .bloom: tone(dark ? 20 : 99, chroma: 0.02)
    }
  }
  /// Soft fills for prominent but calm actions (Bloom), and the selected item.
  var primaryContainer: Color {
    switch style {
    case .native: Color.accentColor.opacity(0.15)
    case .folio: dark ? hex(0x3D2A22) : hex(0xF6E3DA)
    case .bloom: tone(dark ? 30 : 90, chroma: 0.07)
    }
  }
  var onPrimaryContainer: Color {
    switch style {
    case .native: .primary
    case .folio: dark ? hex(0xF3C9B7) : hex(0x6B2F1B)
    case .bloom: tone(dark ? 90 : 10, chroma: 0.06)
    }
  }
  /// Tonal fills for secondary buttons, chips and selected navigation.
  var secondaryContainer: Color {
    switch style {
    case .native: Color.primary.opacity(0.06)
    case .folio: dark ? hex(0x2E2D28) : hex(0xEFEEE6)
    case .bloom: tone(dark ? 30 : 90, chroma: 0.03, hueShift: 15)
    }
  }
  /// Highlights and badges.
  var tertiary: Color {
    switch style {
    case .native: .purple
    case .folio: hex(0x6A9BCC)
    case .bloom: tone(dark ? 80 : 40, hueShift: 60)
    }
  }
  var positive: Color {
    switch style {
    case .native: .green
    case .folio: hex(0x788C5D)
    case .bloom: tone(dark ? 80 : 40, hueShift: 140 - seedHue)
    }
  }
  /// Colours for the four memory kinds, flat earth tones in Folio and tonal in Bloom.
  func kind(_ type: String) -> Color {
    switch style {
    case .native: MemoryKind.systemColor(type)
    case .folio:
      switch type {
      case "profile": hex(0xD97757)
      case "project": hex(0xC4963F)
      case "knowledge": hex(0x6A9BCC)
      case "journal": hex(0x788C5D)
      default: hex(0x8A877E)
      }
    case .bloom:
      switch type {
      case "profile": tone(dark ? 75 : 50, hueShift: 0)
      case "project": tone(dark ? 75 : 50, hueShift: 60)
      case "knowledge": tone(dark ? 75 : 50, hueShift: 180)
      case "journal": tone(dark ? 75 : 50, hueShift: 270)
      default: tone(neutral: true, 50)
      }
    }
  }

  // MARK: Shape and motion

  var controlRadius: CGFloat { style == .folio ? 8 : style == .bloom ? 20 : 8 }
  var cardRadius: CGFloat { style == .folio ? 12 : style == .bloom ? 20 : 12 }
  var containerRadius: CGFloat { style == .folio ? 16 : style == .bloom ? 28 : 16 }
  var animation: Animation {
    switch style {
    case .native: .default
    case .folio: .easeOut(duration: 0.16)
    case .bloom: .spring(response: 0.35, dampingFraction: 0.72)
    }
  }

  // MARK: Type

  /// The font for a text style. Native uses the system font unchanged.
  func font(_ style: Font.TextStyle, weight: Font.Weight? = nil) -> Font {
    let size = Self.size(style)
    let font: Font
    switch self.style {
    case .native:
      return weight.map { .system(style, weight: $0) } ?? .system(style)
    case .folio:
      let heading = [.largeTitle, .title, .title2, .title3].contains(style)
      if heading {
        font = sansHeadings
          ? .custom(BundledFonts.sans, size: size, relativeTo: style).weight(weight ?? .semibold)
          : .custom(BundledFonts.serif, size: size + 2, relativeTo: style).weight(weight ?? .medium)
      } else {
        font = .custom(BundledFonts.sans, size: size, relativeTo: style).weight(weight ?? (style == .headline ? .semibold : .regular))
      }
    case .bloom:
      let heading = [.largeTitle, .title, .title2, .title3, .headline].contains(style)
      font = .custom(BundledFonts.sans, size: style == .body ? 15 : size, relativeTo: style)
        .weight(weight ?? (heading ? .bold : .regular))
    }
    return font
  }
  /// Small uppercase labels for metadata, badges and shortcuts.
  var eyebrow: Font {
    style == .native ? .caption2.weight(.semibold) : .custom(BundledFonts.mono, size: 11, relativeTo: .caption2).weight(.medium)
  }
  var eyebrowTracking: CGFloat { style == .folio ? 1.2 : style == .bloom ? 0.6 : 0.3 }
  /// Extra space between body lines: Folio reads at about 1.6.
  var bodyLineSpacing: CGFloat { style == .folio ? 6 : style == .bloom ? 4 : 0 }
  var headingTracking: CGFloat { style == .native ? 0 : -0.4 }

  static func size(_ style: Font.TextStyle) -> CGFloat {
    switch style {
    case .largeTitle: 28
    case .title: 24
    case .title2: 20
    case .title3: 17
    case .headline: 14
    case .subheadline: 12
    case .callout: 13
    case .footnote: 11
    case .caption: 11
    case .caption2: 10
    default: 14
    }
  }

  // MARK: Colour helpers

  private func hex(_ rgb: Int) -> Color { Color(atlasRGB: rgb) }
  /// The seed's hue in degrees, from the chosen accent or the Mac's.
  var seedHue: Double {
    let ns = accentRGB < 0
      ? (NSColor.controlAccentColor.usingColorSpace(.sRGB) ?? .systemBlue)
      : NSColor(Color(atlasRGB: accentRGB)).usingColorSpace(.sRGB) ?? .systemBlue
    return OKLCH.hue(r: ns.redComponent, g: ns.greenComponent, b: ns.blueComponent)
  }
  /// A Material tone from the seed: lightness 0 (black) to 100 (white).
  private func tone(neutral: Bool = false, variant: Bool = false, _ t: Double, chroma: Double? = nil, hueShift: Double = 0) -> Color {
    let c = chroma ?? (neutral ? (variant ? 0.018 : 0.008) : 0.13)
    // Material tones are CIELAB lightness (L*); convert to luminance, then to OKLab lightness.
    // Pure black and white are avoided, as both specs ask.
    let y = t > 8 ? pow((t + 16) / 116, 3) : t / 903.3
    let l = min(0.985, max(0.16, cbrt(y)))
    return OKLCH.color(l: l, c: c, h: seedHue + hueShift)
  }
}

/// Perceptual colour maths for Bloom's tones.
enum OKLCH {
  static func hue(r: Double, g: Double, b: Double) -> Double {
    let (l, a, bb) = oklab(lin(r), lin(g), lin(b))
    _ = l
    let h = atan2(bb, a) * 180 / .pi
    return h < 0 ? h + 360 : h
  }
  static func color(l: Double, c: Double, h: Double) -> Color {
    let rad = h * .pi / 180
    var chroma = c
    // Lower chroma until the colour fits in sRGB.
    for _ in 0..<24 {
      let (r, g, b) = rgb(l, chroma * cos(rad), chroma * sin(rad))
      if [r, g, b].allSatisfy({ $0 >= -0.0005 && $0 <= 1.0005 }) {
        return Color(.sRGB, red: gamma(r), green: gamma(g), blue: gamma(b))
      }
      chroma *= 0.85
    }
    let (r, g, b) = rgb(l, 0, 0)
    return Color(.sRGB, red: gamma(r), green: gamma(g), blue: gamma(b))
  }
  private static func lin(_ x: Double) -> Double { x <= 0.04045 ? x / 12.92 : pow((x + 0.055) / 1.055, 2.4) }
  private static func gamma(_ x: Double) -> Double {
    let v = min(1, max(0, x))
    return v <= 0.0031308 ? v * 12.92 : 1.055 * pow(v, 1 / 2.4) - 0.055
  }
  private static func oklab(_ r: Double, _ g: Double, _ b: Double) -> (Double, Double, Double) {
    let l = cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
    let m = cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
    let s = cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
    return (
      0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
      1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
      0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s
    )
  }
  private static func rgb(_ L: Double, _ a: Double, _ b: Double) -> (Double, Double, Double) {
    let l = pow(L + 0.3963377774 * a + 0.2158037573 * b, 3)
    let m = pow(L - 0.1055613458 * a - 0.0638541728 * b, 3)
    let s = pow(L - 0.0894841775 * a - 1.2914855480 * b, 3)
    return (
      4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
      -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
      -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s
    )
  }
}

private struct ThemeKey: EnvironmentKey {
  static let defaultValue = Theme()
}
extension EnvironmentValues {
  var theme: Theme {
    get { self[ThemeKey.self] }
    set { self[ThemeKey.self] = newValue }
  }
}

// MARK: Buttons

enum EditRButtonKind { case primary, secondary, plain }

/// Native uses Apple's bordered buttons; Folio flat blocks with hairlines; Bloom pills with
/// tonal fills and state layers.
struct EditRButtonStyle: PrimitiveButtonStyle {
  let kind: EditRButtonKind
  func makeBody(configuration: Configuration) -> some View {
    ThemedButton(kind: kind, configuration: configuration)
  }
}
private struct ThemedButton: View {
  let kind: EditRButtonKind
  let configuration: PrimitiveButtonStyleConfiguration
  @Environment(\.theme) private var theme
  var body: some View {
    switch (theme.style, kind) {
    case (.native, .primary): Button(configuration).buttonStyle(.borderedProminent)
    case (.native, .secondary): Button(configuration).buttonStyle(.bordered)
    case (_, .plain): Button(configuration).buttonStyle(.plain)
    default: Button(configuration).buttonStyle(FlatButtonStyle(kind: kind, theme: theme))
    }
  }
}
/// Folio and Bloom's buttons, drawn by hand so they follow each spec exactly.
private struct FlatButtonStyle: ButtonStyle {
  let kind: EditRButtonKind
  let theme: Theme
  @Environment(\.isEnabled) private var enabled
  @State private var hovering = false
  func makeBody(configuration: Configuration) -> some View {
    let primary = kind == .primary
    let bloom = theme.style == .bloom
    let fill = primary ? theme.primary : (bloom ? theme.secondaryContainer : theme.surface)
    let ink = primary ? theme.onPrimary : (bloom ? theme.onPrimaryContainer : theme.text)
    let shape = RoundedRectangle(cornerRadius: bloom ? 999 : theme.controlRadius, style: .continuous)
    // State layers: 8% on hover, 12% when pressed (Bloom); a quiet darkening for Folio.
    let layer = configuration.isPressed ? 0.12 : hovering ? 0.08 : 0
    return configuration.label
      .font(theme.font(.callout, weight: bloom ? .semibold : .medium))
      .foregroundStyle(ink)
      .padding(.horizontal, bloom ? 16 : 12)
      .frame(minHeight: bloom ? 36 : 28)
      .background(fill, in: shape)
      .overlay(shape.fill(ink.opacity(layer)))
      .overlay(primary || bloom ? nil : shape.strokeBorder(theme.hairline, lineWidth: 1))
      .contentShape(shape)
      .opacity(enabled ? 1 : 0.45)
      .scaleEffect(bloom && configuration.isPressed ? 0.97 : 1)
      .onHover { hovering = $0 }
      .animation(theme.animation, value: configuration.isPressed)
      .animation(theme.animation, value: hovering)
  }
}

extension View {
  /// A button in the current style: `.primary` for the main action, `.secondary` for others.
  func editrButton(_ kind: EditRButtonKind = .secondary) -> some View {
    buttonStyle(EditRButtonStyle(kind: kind))
  }
  /// Text in the current style's font for a text style.
  func editrFont(_ style: Font.TextStyle, weight: Font.Weight? = nil) -> some View {
    modifier(ThemedFont(style: style, weight: weight))
  }
  /// A raised panel: tonal fill and a hairline, no shadow, in the style's card shape.
  func editrCard(padding: CGFloat? = nil, accented: Bool = false, border: Color? = nil) -> some View {
    modifier(ThemedCard(padding: padding, accented: accented, border: border))
  }
  /// Monospaced text: SF Mono in Native, JetBrains Mono in Folio and Bloom.
  func editrMono(_ style: Font.TextStyle) -> some View {
    modifier(ThemedMono(style: style))
  }
  /// A text input's background: a tonal field with a hairline (Folio) or a soft pill (Bloom).
  func editrField() -> some View {
    modifier(ThemedField())
  }
  /// A small rounded label such as a source or a tag.
  func editrChip(tint: Color? = nil) -> some View {
    modifier(ThemedChip(tint: tint))
  }
  /// The page background for Folio and Bloom; Native keeps the system's.
  func editrCanvas() -> some View {
    modifier(ThemedCanvas())
  }
  /// An uppercase eyebrow label for metadata.
  func editrEyebrow() -> some View {
    modifier(ThemedEyebrow())
  }
  /// A reading or writing surface: light paper in Dusk, unchanged otherwise.
  func editrPaper() -> some View {
    modifier(ThemedPaper())
  }
}

private struct ThemedFont: ViewModifier {
  let style: Font.TextStyle
  let weight: Font.Weight?
  @Environment(\.theme) private var theme
  func body(content: Content) -> some View {
    let heading = [.largeTitle, .title, .title2, .title3].contains(style)
    content.font(theme.font(style, weight: weight))
      .tracking(heading ? theme.headingTracking : 0)
      .lineSpacing(style == .body ? theme.bodyLineSpacing : 0)
  }
}
private struct ThemedCard: ViewModifier {
  let padding: CGFloat?
  let accented: Bool
  let border: Color?
  @Environment(\.theme) private var theme
  func body(content: Content) -> some View {
    let shape = RoundedRectangle(cornerRadius: theme.cardRadius, style: .continuous)
    let padded = content.padding(padding ?? (theme.isNative ? 12 : 16))
    if theme.isNative {
      // Like the grouped panels in Apple's apps: a quiet fill, no border or shadow.
      padded.background(accented ? AnyShapeStyle(Color.accentColor.opacity(0.08)) : AnyShapeStyle(.background.secondary), in: shape)
        .overlay(border.map { shape.strokeBorder($0.opacity(0.6), lineWidth: 1) })
    } else {
      padded.background(accented ? theme.primaryContainer : theme.surface, in: shape)
        .overlay(shape.strokeBorder(border ?? theme.hairline, lineWidth: theme.style == .folio || border != nil ? 1 : 0))
    }
  }
}
private struct ThemedField: ViewModifier {
  @Environment(\.theme) private var theme
  func body(content: Content) -> some View {
    let shape = RoundedRectangle(cornerRadius: theme.style == .bloom ? 24 : theme.isNative ? 16 : theme.controlRadius, style: .continuous)
    if theme.isNative {
      content.background(.background.secondary, in: shape)
        .overlay(shape.strokeBorder(Color(nsColor: .separatorColor), lineWidth: 0.5))
    } else {
      content.background(theme.style == .bloom ? theme.surfaceHigh : theme.canvas, in: shape)
        .overlay(theme.style == .folio ? shape.strokeBorder(theme.hairline, lineWidth: 1) : nil)
    }
  }
}
private struct ThemedChip: ViewModifier {
  let tint: Color?
  @Environment(\.theme) private var theme
  func body(content: Content) -> some View {
    let fill: Color = tint.map { $0.opacity(0.16) } ?? (theme.isNative ? Color.primary.opacity(0.08) : theme.secondaryContainer)
    content.padding(.horizontal, theme.style == .bloom ? 10 : 6).padding(.vertical, 2)
      .background(fill, in: RoundedRectangle(cornerRadius: theme.style == .folio ? 4 : 999, style: .continuous))
  }
}
private struct ThemedCanvas: ViewModifier {
  @Environment(\.theme) private var theme
  func body(content: Content) -> some View {
    if theme.isNative {
      content
    } else {
      content.scrollContentBackground(.hidden).background(theme.canvas)
        .foregroundStyle(theme.text)
    }
  }
}
private struct ThemedEyebrow: ViewModifier {
  @Environment(\.theme) private var theme
  func body(content: Content) -> some View {
    content.font(theme.eyebrow).textCase(.uppercase).tracking(theme.eyebrowTracking)
      .foregroundStyle(theme.secondaryText)
  }
}

private struct ThemedMono: ViewModifier {
  let style: Font.TextStyle
  @Environment(\.theme) private var theme
  func body(content: Content) -> some View {
    content.font(theme.isNative ? .system(style, design: .monospaced) : .custom(BundledFonts.mono, size: Theme.size(style), relativeTo: style))
  }
}

private struct ThemedPaper: ViewModifier {
  @Environment(\.theme) private var theme
  func body(content: Content) -> some View {
    if theme.dusk {
      content
        .foregroundStyle(theme.paperInk)
        .tint(theme.paperAccent)
        .environment(\.colorScheme, .light)
        .background(theme.paper)
        .clipShape(RoundedRectangle(cornerRadius: theme.cardRadius, style: .continuous))
    } else {
      content
    }
  }
}
