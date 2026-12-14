import AppKit
import CoreText
import SwiftUI

/// EditR's four looks. Native follows Apple's own apps and system settings; Folio is warm
/// editorial minimalism; Bloom is Material You, with tones derived from one seed colour.
enum EditRStyle: String, CaseIterable, Identifiable {
  case native, folio, bloom, retro
  var id: Self { self }
  var title: String {
    switch self {
    case .native: "Native"
    case .folio: "Folio"
    case .retro: "Retro"
    case .bloom: "Bloom"
    }
  }
  var summary: String {
    switch self {
    case .native: "System type and macOS controls with Liquid Glass navigation."
    case .folio: "Warm paper, fine rules and a choice of serif or sans headings."
    case .retro: "Graphic type, crisp edges and stepped pixel illustrations."
    case .bloom: "Rounded controls and tonal surfaces derived from your chosen colour."
    }
  }
}

/// The fonts bundled for Folio and Bloom, registered for this process when EditR starts.
enum BundledFonts {
  static let serif = "Newsreader"
  static let folioSans = "Helvetica Neue"
  static let sans = "Plus Jakarta Sans"
  static let mono = "JetBrains Mono"
  static func register() {
    UserFonts.registerSaved()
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
  /// Native's accent: an sRGB colour, or -1 for the Mac's accent.
  var accentRGB = -1
  /// The seed for Bloom's tones, set apart from Native's accent: an sRGB colour, or -1 for the Mac's accent.
  var bloomRGB = -1
  var increasedContrast = false
  var customFont = ""

  var isNative: Bool { style == .native }

  // MARK: Colour roles. Native returns system colours, so it follows macOS exactly.

  /// The window and page background.
  var canvas: Color {
    switch style {
    case .native: Color(nsColor: .windowBackgroundColor)
    case .folio: dark ? hex(0x1C1B18) : hex(0xFAF9F5)
    case .retro: dark ? hex(0x15151B) : hex(0xF7F6F2)
    case .bloom: tone(neutral: true, dark ? 6 : 98)
    }
  }
  /// Cards, sidebars and raised panels.
  var surface: Color {
    switch style {
    case .native: Color(nsColor: .controlBackgroundColor)
    case .folio: dark ? hex(0x252420) : hex(0xF5F4ED)
    case .retro: dark ? hex(0x1D1D24) : hex(0xFCFBF8)
    case .bloom: tone(neutral: true, dark ? 13 : 94, chroma: 0.022)
    }
  }
  /// A step above `surface`: fields and nested panels.
  var surfaceHigh: Color {
    switch style {
    case .native: Color(nsColor: .textBackgroundColor)
    case .folio: dark ? hex(0x2E2D28) : hex(0xEFEEE6)
    case .retro: dark ? hex(0x272730) : hex(0xEFEEE9)
    case .bloom: tone(neutral: true, dark ? 17 : 92)
    }
  }
  /// Where notes are read and written.
  var paper: Color { isNative ? Color(nsColor: .textBackgroundColor) : canvas }
  var text: Color {
    switch style {
    case .native: .primary
    case .folio: dark ? hex(0xF0EEE6) : hex(0x141413)
    case .retro: dark ? hex(0xF2F0E9) : hex(0x191919)
    case .bloom: tone(neutral: true, dark ? 90 : 10)
    }
  }
  var secondaryText: Color {
    if increasedContrast { return text }
    return switch style {
    case .native: .secondary
    case .folio: dark ? hex(0xA8A59C) : hex(0x5E5D59)
    case .retro: dark ? hex(0xB7B5AD) : hex(0x605E58)
    case .bloom: tone(neutral: true, variant: true, dark ? 80 : 30)
    }
  }
  /// 1px borders.
  var hairline: Color {
    if increasedContrast { return text.opacity(0.65) }
    return switch style {
    case .native: Color(nsColor: .separatorColor)
    case .folio: dark ? hex(0x3A3934) : hex(0xE5E4DF)
    case .retro: dark ? hex(0x42424B) : hex(0xDCD9D0)
    case .bloom: tone(neutral: true, variant: true, dark ? 30 : 80)
    }
  }
  /// Primary actions and active states.
  var primary: Color {
    switch style {
    case .native: accentRGB < 0 ? .accentColor : readableAccent(accentRGB, dark: dark)
    case .folio: dark ? hex(0xF1AD70) : hex(0x9B432B)
    case .retro: dark ? hex(0xFFB642) : hex(0xAD3016)
    case .bloom: tone(dark ? 80 : 40)
    }
  }
  var onPrimary: Color {
    switch style {
    case .native: .white
    case .folio: dark ? hex(0x311C14) : hex(0xFFFCF8)
    case .retro: dark ? hex(0x19191D) : hex(0xFFFCF4)
    case .bloom: tone(dark ? 20 : 99, chroma: 0.02)
    }
  }
  /// Decorative swatches can carry more colour than foreground text.
  var swatch: Color {
    if style == .retro { return hex(0xFF7900) }
    return style == .folio ? hex(dark ? 0xDF8648 : 0xD97757) : primary
  }

  /// Soft fills for prominent but calm actions (Bloom), and the selected item.
  var primaryContainer: Color {
    switch style {
    case .native: primary.opacity(0.13)
    case .folio: dark ? hex(0x3D2D21) : hex(0xF6E3DA)
    case .retro: dark ? hex(0x413319) : hex(0xFFE9AF)
    case .bloom: tone(dark ? 30 : 90, chroma: 0.07)
    }
  }
  var onPrimaryContainer: Color {
    switch style {
    case .native: .primary
    case .folio: dark ? hex(0xF3D0A9) : hex(0x6B2F1B)
    case .retro: dark ? hex(0xFFE3A5) : hex(0x452B0D)
    case .bloom: tone(dark ? 90 : 10, chroma: 0.06)
    }
  }
  /// Tonal fills for secondary buttons, chips and selected navigation.
  var secondaryContainer: Color {
    switch style {
    case .native: Color.primary.opacity(0.06)
    case .folio: dark ? hex(0x2E2D28) : hex(0xEFEEE6)
    case .retro: dark ? hex(0x293049) : hex(0xE3EBFC)
    case .bloom: tone(dark ? 30 : 90, chroma: 0.03, hueShift: 15)
    }
  }
  /// Highlights and badges.
  var tertiary: Color {
    switch style {
    case .native: .purple
    case .folio: dark ? hex(0x98C3DD) : hex(0x355F79)
    case .retro: dark ? hex(0x96B9FF) : hex(0x244B99)
    case .bloom: tone(dark ? 80 : 40, hueShift: 60)
    }
  }
  var positive: Color {
    switch style {
    case .native: .green
    case .folio: dark ? hex(0xB4CCA2) : hex(0x496437)
    case .retro: dark ? hex(0x81D6B0) : hex(0x156449)
    case .bloom: tone(dark ? 80 : 40, hueShift: 140 - seedHue)
    }
  }
  /// Colours for the four memory kinds, flat earth tones in Folio and tonal in Bloom.
  func kind(_ type: String) -> Color {
    switch style {
    case .native: MemoryKind.systemColor(type)
    case .folio:
      switch type {
      case "profile": hex(dark ? 0xDF8648 : 0xD97757)
      case "project": hex(0xC4963F)
      case "knowledge": hex(0x6A9BCC)
      case "journal": hex(0x788C5D)
      default: hex(0x8A877E)
      }
    case .retro:
      switch type {
      case "profile": hex(0xE6532D)
      case "project": hex(0xE99A09)
      case "knowledge": tertiary
      case "journal": positive
      default: secondaryText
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

  var controlRadius: CGFloat { style == .retro ? 3 : style == .folio ? 6 : style == .bloom ? 14 : 8 }
  var cardRadius: CGFloat { style == .retro ? 3 : style == .folio ? 8 : style == .bloom ? 16 : 12 }
  var animation: Animation {
    switch style {
    case .native: .default
    case .folio: .easeOut(duration: 0.16)
    case .retro: .easeOut(duration: 0.14)
    case .bloom: .spring(response: 0.24, dampingFraction: 0.86)
    }
  }

  // MARK: Type

  /// The font for a text style. Native uses the system font unchanged.
  func font(_ style: Font.TextStyle, weight: Font.Weight? = nil) -> Font {
    let size = Self.size(style)
    let font: Font
    if !customFont.isEmpty && !(self.style == .folio && !sansHeadings && [.largeTitle, .title, .title2, .title3].contains(style)) {
      let heading = [.largeTitle, .title, .title2, .title3, .headline].contains(style)
      return .custom(customFont, size: size, relativeTo: style)
        .weight(weight ?? (heading ? .semibold : .regular))
    }
    switch self.style {
    case .native:
      return weight.map { .system(style, weight: $0) } ?? .system(style)
    case .folio:
      let heading = [.largeTitle, .title, .title2, .title3].contains(style)
      if heading {
        font = sansHeadings
          ? .custom(BundledFonts.folioSans, size: size, relativeTo: style).weight(weight ?? .semibold)
          : .custom(BundledFonts.serif, size: size + 2, relativeTo: style).weight(weight ?? .medium)
      } else {
        font = .custom(BundledFonts.folioSans, size: size, relativeTo: style).weight(weight ?? (style == .headline ? .semibold : .regular))
      }
    case .retro:
      let heading = [.largeTitle, .title, .title2, .title3, .headline].contains(style)
      font = .custom("Avenir Next", size: size, relativeTo: style)
        .weight(weight ?? (heading ? .bold : .medium))
    case .bloom:
      let heading = [.largeTitle, .title, .title2, .title3, .headline].contains(style)
      font = .custom(BundledFonts.sans, size: size, relativeTo: style)
        .weight(weight ?? (heading ? .bold : .regular))
    }
    return font
  }
  /// Small uppercase labels for metadata, badges and shortcuts.
  var eyebrow: Font {
    style == .native ? .caption2.weight(.semibold) : .custom(BundledFonts.mono, size: 11, relativeTo: .caption2).weight(.medium)
  }
  var eyebrowTracking: CGFloat { style == .folio ? 1.2 : style == .bloom ? 0.6 : 0.3 }
  /// Keep reading rhythm stable when only the style changes.
  var bodyLineSpacing: CGFloat { 2 }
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
    default: 13
    }
  }

  // MARK: Colour helpers

  private func hex(_ rgb: Int) -> Color { Color(atlasRGB: rgb) }
  /// The seed's hue in degrees, from Bloom's chosen colour or the Mac's accent.
  var seedHue: Double {
    let ns = bloomRGB < 0
      ? (NSColor.controlAccentColor.usingColorSpace(.sRGB) ?? .systemBlue)
      : NSColor(Color(atlasRGB: bloomRGB)).usingColorSpace(.sRGB) ?? .systemBlue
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
  @Environment(\.accessibilityReduceMotion) private var reduced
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
      .padding(.horizontal, 12)
      .frame(minHeight: 28)
      .background(fill, in: shape)
      .overlay(shape.fill(ink.opacity(layer)))
      .overlay(primary || bloom ? nil : shape.strokeBorder(theme.hairline, lineWidth: 1))
      .contentShape(shape)
      .opacity(enabled ? 1 : 0.45)
      .scaleEffect(!reduced && bloom && configuration.isPressed ? 0.97 : 1)
      .onHover { hovering = $0 }
      .animation(reduced ? nil : theme.animation, value: configuration.isPressed)
      .animation(reduced ? nil : theme.animation, value: hovering)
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
    let fill = accented ? theme.primaryContainer : theme.surface
    content.padding(padding ?? 12)
      .background(fill, in: shape)
      .overlay(shape.strokeBorder(border ?? theme.hairline,
        lineWidth: border != nil || theme.style == .folio || theme.style == .retro ? 1 : 0))
  }
}
private struct ThemedField: ViewModifier {
  @Environment(\.theme) private var theme
  @Environment(\.isFocused) private var focused
  @Environment(\.colorSchemeContrast) private var contrast
  func body(content: Content) -> some View {
    let shape = RoundedRectangle(cornerRadius: theme.controlRadius, style: .continuous)
    content.background(theme.isNative ? theme.paper : theme.surfaceHigh, in: shape)
      .overlay(shape.strokeBorder(focused ? theme.primary : contrast == .increased ? theme.secondaryText : theme.hairline,
        lineWidth: focused ? 2 : 1))
  }
}
private struct ThemedChip: ViewModifier {
  let tint: Color?
  @Environment(\.theme) private var theme
  func body(content: Content) -> some View {
    let fill: Color = tint.map { $0.opacity(0.16) } ?? (theme.isNative ? Color.primary.opacity(0.08) : theme.secondaryContainer)
    content.padding(.horizontal, 7).padding(.vertical, 2)
      .background(fill, in: RoundedRectangle(cornerRadius: theme.style == .retro ? 2 : theme.style == .folio ? 4 : 999, style: .continuous))
  }
}
private struct ThemedCanvas: ViewModifier {
  @Environment(\.theme) private var theme
  func body(content: Content) -> some View {
    // Keep one structural path for editors, sheets, split views and their tasks.
    content.scrollContentBackground(theme.isNative ? .automatic : .hidden)
      .background(theme.isNative ? Color.clear : theme.canvas)
      .foregroundStyle(theme.text)
  }
}

/// Only floating controls get material. The control itself stays mounted.
private struct ControlSurface: ViewModifier {
  @Environment(\.theme) private var theme
  @Environment(\.accessibilityReduceTransparency) private var opaque
  func body(content: Content) -> some View {
    let shape = RoundedRectangle(cornerRadius: theme.cardRadius, style: .continuous)
    content.background {
      if theme.isNative && !opaque {
        Color.clear.glassEffect(.regular, in: shape)
      } else {
        shape.fill(theme.surface).overlay(shape.strokeBorder(theme.hairline, lineWidth: 1))
      }
    }
  }
}
extension View {
  func controlSurface() -> some View { modifier(ControlSurface()) }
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

