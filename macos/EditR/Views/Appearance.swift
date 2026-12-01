import SwiftUI

extension Color {
  init(atlasRGB rgb: Int) {
    self.init(
      red: Double(rgb >> 16 & 255) / 255, green: Double(rgb >> 8 & 255) / 255,
      blue: Double(rgb & 255) / 255)
  }
}
/// Colours and names for the four memory types, shared by the atlas, legend and lists.
/// System colours adapt to Daylight, Dusk and Midnight. None matches the default teal accent.
enum MemoryKind {
  static let all = ["profile", "project", "knowledge", "journal"]
  static func color(_ type: String) -> Color {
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
struct WindowTheme: ViewModifier {
  @AppStorage("appearance") private var appearance = "System"
  @AppStorage("accentRGB") private var accent = 0x288680
  @Environment(\.colorScheme) private var scheme
  func body(content: Content) -> some View {
    content.tint(readableAccent(accent, dark: appearance == "Midnight" || (appearance == "System" && scheme == .dark)))
      .preferredColorScheme(
        appearance == "System" ? nil : appearance == "Midnight" ? .dark : .light)
  }
}
struct AppearanceControls: View {
  @AppStorage("appearance") private var appearance = "System"
  @AppStorage("accentRGB") private var accent = 0x288680
  var body: some View {
    Picker("Appearance", selection: $appearance) {
      ForEach(["System", "Daylight", "Dusk", "Midnight"], id: \.self) { Text($0) }
    }.pickerStyle(.segmented)
    ColorPicker(
      "Accent colour",
      selection: Binding(
        get: { Color(atlasRGB: accent) },
        set: {
          if let c = NSColor($0).usingColorSpace(.sRGB) {
            accent =
              Int((c.redComponent * 255).rounded()) << 16 | Int((c.greenComponent * 255).rounded())
              << 8 | Int((c.blueComponent * 255).rounded())
          }
        }), supportsOpacity: false)
  }
}
