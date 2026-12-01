import SwiftUI

extension Color {
  init(atlasRGB rgb: Int) {
    self.init(
      red: Double(rgb >> 16 & 255) / 255, green: Double(rgb >> 8 & 255) / 255,
      blue: Double(rgb & 255) / 255)
  }
}
/// Colours and names for the four memory types, shared by the atlas, legend and lists.
/// Native uses system colours, which adapt to Daylight, Dusk and Midnight; Folio and Bloom
/// use their own palettes.
enum MemoryKind {
  static let all = ["profile", "project", "knowledge", "journal"]
  /// The style in use, set by the window so drawings without an environment follow it too.
  nonisolated(unsafe) static var theme = Theme()
  static func color(_ type: String) -> Color { theme.kind(type) }
  static func systemColor(_ type: String) -> Color {
    switch type {
    case "profile": .pink
    case "project": .orange
    case "knowledge": .blue
    case "journal": .purple
    default: .gray
    }
  }
  static func name(_ type: String) -> String {
    switch type {
    case "profile": "Profile"
    case "project": "Projects"
    case "knowledge": "Knowledge"
    case "journal": "Journal"
    default: type.capitalized
    }
  }
  static func order(_ type: String) -> String {
    all.firstIndex(of: type).map { "\($0)" } ?? "9" + type
  }
}
/// The accent for controls, darkened when it is too light to read as button text on a light
/// background, such as a pale yellow. The atlas keeps the colour as chosen.
func readableAccent(_ rgb: Int, dark: Bool) -> Color {
  let r = Double(rgb >> 16 & 255) / 255, g = Double(rgb >> 8 & 255) / 255, b = Double(rgb & 255) / 255
  let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b
  guard !dark, luminance > 0.55 else { return Color(atlasRGB: rgb) }
  let k = 0.55 / luminance * 0.8
  return Color(red: r * k, green: g * k, blue: b * k)
}
/// The accent colour setting: an sRGB value, or -1 to follow the Mac's accent colour.
let systemAccent = -1

struct WindowTheme: ViewModifier {
  @AppStorage("appearance") private var appearance = "System"
  @AppStorage("accentRGB") private var accent = systemAccent
  @AppStorage("style") private var style = EditRStyle.native.rawValue
  @AppStorage("folioSansHeadings") private var sansHeadings = false
  @Environment(\.colorScheme) private var scheme
  func body(content: Content) -> some View {
    let dusk = appearance == "Dusk"
    let dark = dusk || appearance == "Midnight" || (appearance == "System" && scheme == .dark)
    let theme = Theme(style: EditRStyle(rawValue: style) ?? .native, dark: dark, sansHeadings: sansHeadings, accentRGB: accent, dusk: dusk)
    MemoryKind.theme = theme
    return content
      .environment(\.theme, theme)
      .tint(theme.isNative && accent == systemAccent ? nil : theme.primary)
      .font(theme.isNative ? nil : theme.font(.body))
      .preferredColorScheme(
        appearance == "System" ? nil : appearance == "Daylight" ? .light : .dark)
  }
}
struct AppearanceControls: View {
  @AppStorage("appearance") private var appearance = "System"
  @AppStorage("accentRGB") private var accent = systemAccent
  @AppStorage("style") private var style = EditRStyle.native.rawValue
  @AppStorage("folioSansHeadings") private var sansHeadings = false
  var body: some View {
    Picker("Style", selection: $style) {
      ForEach(EditRStyle.allCases) { Text($0.title).tag($0.rawValue) }
    }.pickerStyle(.segmented)
    StylePreviews(selection: $style)
    if style == EditRStyle.folio.rawValue {
      Picker("Headings", selection: $sansHeadings) {
        Text("Serif").tag(false)
        Text("Sans").tag(true)
      }.pickerStyle(.segmented)
    }
    Picker("Appearance", selection: $appearance) {
      ForEach(["System", "Daylight", "Dusk", "Midnight"], id: \.self) {
        Text($0).tag($0)
      }
    }.pickerStyle(.segmented)
    LabeledContent(style == EditRStyle.folio.rawValue ? "Accent colour (Folio uses terracotta)" : style == EditRStyle.bloom.rawValue ? "Seed colour" : "Accent colour") {
      HStack {
        if accent != systemAccent {
          Button("Use My Mac's") { accent = systemAccent }
            .help("Follow the accent colour chosen in System Settings › Appearance")
        }
        ColorPicker("", selection: accentBinding, supportsOpacity: false).labelsHidden()
      }
    }.disabled(style == EditRStyle.folio.rawValue)
  }
  private var accentBinding: Binding<Color> {
      Binding(
        get: { accent == systemAccent ? Color(nsColor: .controlAccentColor) : Color(atlasRGB: accent) },
        set: {
          if let c = NSColor($0).usingColorSpace(.sRGB) {
            accent =
              Int((c.redComponent * 255).rounded()) << 16 | Int((c.greenComponent * 255).rounded())
              << 8 | Int((c.blueComponent * 255).rounded())
          }
        })
  }
}

/// A small sample of each style to choose from.
struct StylePreviews: View {
  @Binding var selection: String
  @Environment(\.colorScheme) private var scheme
  @Environment(\.theme) private var current
  var body: some View {
    HStack(spacing: 12) {
      ForEach(EditRStyle.allCases) { style in
        let theme = Theme(style: style, dark: scheme == .dark)
        Button {
          selection = style.rawValue
        } label: {
          VStack(alignment: .leading, spacing: 6) {
            Text(style.title).font(theme.font(.title3)).foregroundStyle(theme.text)
            Text("Memories").font(theme.eyebrow).textCase(.uppercase).tracking(theme.eyebrowTracking)
              .foregroundStyle(theme.secondaryText)
            HStack(spacing: 6) {
              Capsule().fill(theme.primary).frame(width: 34, height: 10)
              Capsule().fill(theme.secondaryContainer).frame(width: 24, height: 10)
              Circle().fill(theme.tertiary).frame(width: 10, height: 10)
            }
          }
          .padding(12)
          .frame(maxWidth: .infinity, alignment: .leading)
          .background(theme.isNative ? AnyShapeStyle(.background.secondary) : AnyShapeStyle(theme.canvas),
            in: RoundedRectangle(cornerRadius: theme.cardRadius, style: .continuous))
          .overlay(
            RoundedRectangle(cornerRadius: theme.cardRadius, style: .continuous)
              .strokeBorder(selection == style.rawValue ? current.primary : theme.hairline, lineWidth: selection == style.rawValue ? 2 : 1))
        }
        .buttonStyle(.plain)
        .help(style.summary)
        .accessibilityLabel("\(style.title) style")
        .accessibilityAddTraits(selection == style.rawValue ? .isSelected : [])
      }
    }
  }
}
