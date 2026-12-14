import SwiftUI
import UniformTypeIdentifiers
import CoreText

extension Color {
  init(atlasRGB rgb: Int) {
    self.init(
      red: Double(rgb >> 16 & 255) / 255, green: Double(rgb >> 8 & 255) / 255,
      blue: Double(rgb & 255) / 255)
  }
}
/// Colours and names for the four memory types, shared by the atlas, legend and lists.
/// Native uses system colours, which adapt to Daylight and Midnight; Folio and Bloom
/// use their own palettes.
enum MemoryKind {
  static let all = ["profile", "project", "knowledge", "journal"]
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
/// Keep the stored seed unchanged. Adjust only the rendered accent for light and dark ink.
func readableAccent(_ rgb: Int, dark: Bool) -> Color {
  let r = Double(rgb >> 16 & 255) / 255, g = Double(rgb >> 8 & 255) / 255, b = Double(rgb & 255) / 255
  func linear(_ c: Double) -> Double {
    c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4)
  }
  let y = 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
  guard dark ? y < 0.36 : y > 0.14 else { return Color(atlasRGB: rgb) }
  // Mix in linear sRGB so the resulting luminance is predictable even for saturated seeds.
  let fraction = dark ? (0.36 - y) / (1 - y) : (y - 0.14) / y
  func adjusted(_ c: Double) -> Double {
    let v = linear(c) * (1 - fraction) + (dark ? fraction : 0)
    return v <= 0.0031308 ? 12.92 * v : 1.055 * pow(v, 1 / 2.4) - 0.055
  }
  return Color(.sRGB, red: adjusted(r), green: adjusted(g), blue: adjusted(b))
}
/// The accent colour setting: an sRGB value, or -1 to follow the Mac's accent colour.
let systemAccent = -1

struct WindowTheme: ViewModifier {
  private var fonts = FontChoices()
  @AppStorage("appearance") private var appearance = "System"
  @AppStorage("accentRGB") private var accent = systemAccent
  @AppStorage("bloomRGB") private var bloom = systemAccent
  @AppStorage("style") private var style = EditRStyle.native.rawValue
  @AppStorage("folioSansHeadings") private var sansHeadings = false
  @Environment(\.colorScheme) private var scheme
  @Environment(\.colorSchemeContrast) private var contrast
  @Environment(\.accessibilityReduceMotion) private var reduced
  func body(content: Content) -> some View {
    let dark = appearance == "Midnight" || (appearance == "System" && scheme == .dark)
    let selected = EditRStyle(rawValue: style) ?? .native
    let theme = Theme(style: selected, dark: dark, sansHeadings: sansHeadings, accentRGB: accent,
                      bloomRGB: bloom, increasedContrast: contrast == .increased, customFont: fonts.selection(for: selected).wrappedValue)
    return content
      .progressViewStyle(EditRProgressStyle())
      .environment(\.theme, theme)
      .tint(theme.isNative && accent == systemAccent ? nil : theme.primary)
      .font(theme.isNative && theme.customFont.isEmpty ? nil : theme.font(.body))
      .animation(reduced ? nil : .easeOut(duration: 0.16), value: style)
      .preferredColorScheme(
        appearance == "System" ? nil : appearance == "Daylight" ? .light : .dark)
  }
}
struct AppearanceControls: View {
  @AppStorage("appearance") private var appearance = "System"
  @AppStorage("accentRGB") private var nativeAccent = systemAccent
  @AppStorage("bloomRGB") private var bloomSeed = systemAccent
  @AppStorage("style") private var style = EditRStyle.native.rawValue
  @AppStorage("folioSansHeadings") private var sansHeadings = false
  /// Bloom and Native each keep their own colour.
  private var accent: Int {
    get { style == EditRStyle.bloom.rawValue ? bloomSeed : nativeAccent }
    nonmutating set { if style == EditRStyle.bloom.rawValue { bloomSeed = newValue } else { nativeAccent = newValue } }
  }
  var body: some View {
    StylePreviews(selection: $style)
    Picker("Appearance", selection: $appearance) {
      ForEach(["System", "Daylight", "Midnight"], id: \.self) { Text($0).tag($0) }
    }.pickerStyle(.segmented)
    if style == EditRStyle.folio.rawValue {
      Picker("Headings", selection: $sansHeadings) {
        Text("Serif").tag(false)
        Text("Sans").tag(true)
      }.pickerStyle(.segmented)
    } else if style != EditRStyle.retro.rawValue {
      LabeledContent(style == EditRStyle.bloom.rawValue ? "Seed colour" : "Accent colour") {
        HStack {
          if accent != systemAccent {
            Button("Use System Colour") { accent = systemAccent }
          }
          ColorPicker("Accent colour", selection: accentBinding, supportsOpacity: false).labelsHidden()
        }
      }
    }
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
  private var fonts = FontChoices()
  @Binding var selection: String
  @Environment(\.colorScheme) private var scheme
  @Environment(\.theme) private var current
  var body: some View {
    HStack(spacing: 8) {
      ForEach(EditRStyle.allCases) { style in
        let theme = Theme(style: style, dark: scheme == .dark, sansHeadings: current.sansHeadings, accentRGB: current.accentRGB, bloomRGB: current.bloomRGB, customFont: fonts.selection(for: style).wrappedValue)
        Button {
          selection = style.rawValue
        } label: {
          VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 2) {
              Text(style.title).font(theme.font(.title3)).foregroundStyle(theme.text)
              Spacer(minLength: 0)
              if selection == style.rawValue {
                Image(systemName: "checkmark").foregroundStyle(theme.primary).font(.caption.bold())
              }
            }
            Text("Memories").font(theme.eyebrow).textCase(.uppercase).tracking(theme.eyebrowTracking)
              .foregroundStyle(theme.secondaryText)
            if style == .retro {
              PixelSpectrum().frame(width: 72, height: 10)
            } else {
              HStack(spacing: 5) {
              Capsule().fill(theme.swatch).frame(width: 34, height: 10)
              Capsule().fill(theme.secondaryContainer).frame(width: 24, height: 10)
              Circle().fill(theme.tertiary).frame(width: 10, height: 10)
              }
            }
          }
          .padding(10)
          .frame(maxWidth: .infinity, minHeight: 84, alignment: .leading)
          .background(theme.isNative ? AnyShapeStyle(.background.secondary) : AnyShapeStyle(theme.canvas),
            in: RoundedRectangle(cornerRadius: theme.cardRadius, style: .continuous))
          .overlay(
            RoundedRectangle(cornerRadius: theme.cardRadius, style: .continuous)
              .strokeBorder(selection == style.rawValue ? theme.swatch : theme.hairline, lineWidth: selection == style.rawValue ? 2 : 1))
        }
        .buttonStyle(.plain)
        .help(style.summary)
        .accessibilityLabel("\(style.title) style")
        .accessibilityAddTraits(selection == style.rawValue ? .isSelected : [])
      }
    }
  }
}

/// Preserve a distinct interface choice for each style. Editor and code fonts are independent.
private struct FontChoices: DynamicProperty {
  @AppStorage("nativeInterfaceFont") private var native = ""
  @AppStorage("folioInterfaceFont") private var folio = ""
  @AppStorage("retroInterfaceFont") private var retro = ""
  @AppStorage("bloomInterfaceFont") private var bloom = ""

  func selection(for style: EditRStyle) -> Binding<String> {
    switch style {
    case .native: $native
    case .folio: $folio
    case .bloom: $bloom
    case .retro: $retro
    }
  }
}

struct FontSettings: View {
  @Environment(\.theme) private var theme
  private var choices = FontChoices()
  @State private var families: [String] = []
  @State private var error = ""

  var body: some View {
    let selection = choices.selection(for: theme.style)
    Section("Fonts") {
      HStack {
        Picker("\(theme.style.title) interface", selection: selection) {
          Text("Style default").tag("")
          if !selection.wrappedValue.isEmpty && !families.contains(selection.wrappedValue) {
            Text(selection.wrappedValue).tag(selection.wrappedValue)
          }
          Divider()
          ForEach(families, id: \.self) { Text($0).tag($0) }
        }
        Button("Add Font…") {
          let panel = NSOpenPanel()
          panel.allowedContentTypes = [.init(filenameExtension: "ttf"), .init(filenameExtension: "otf")].compactMap { $0 }
          panel.message = "Choose a TrueType or OpenType font to copy into EditR on this Mac."
          guard panel.runModal() == .OK, let url = panel.url else { return }
          do {
            let family = try UserFonts.add(url)
            families = Array(Set(families + [family])).sorted()
            selection.wrappedValue = family
            self.error = ""
          } catch { self.error = error.localizedDescription }
        }
      }
      if !error.isEmpty { Label(error, systemImage: "exclamationmark.triangle").textSelection(.enabled) }
    }
    .onAppear { families = NSFontManager.shared.availableFontFamilies.sorted() }
  }
}

/// App-private copies stay outside vaults. Only EditR registers these fonts, per process.
enum UserFonts {
  static var directory: URL {
    let root = ProcessInfo.processInfo.environment["EDITR_SUPPORT_DIR"].map { URL(fileURLWithPath: $0) }
      ?? FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("EditR")
    return root.appendingPathComponent("Fonts", isDirectory: true)
  }

  static func registerSaved() {
    let files = try? FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)
    for url in files ?? [] where ["ttf", "otf"].contains(url.pathExtension.lowercased()) {
      CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
    }
  }

  static func add(_ source: URL) throws -> String {
    guard ["ttf", "otf"].contains(source.pathExtension.lowercased()),
          let descriptors = CTFontManagerCreateFontDescriptorsFromURL(source as CFURL) as? [CTFontDescriptor],
          let face = descriptors.first,
          let family = CTFontDescriptorCopyAttribute(face, kCTFontFamilyNameAttribute) as? String,
          let name = CTFontDescriptorCopyAttribute(face, kCTFontNameAttribute) as? String
    else { throw EngineFailure(message: "Choose a readable TrueType or OpenType font.") }
    if NSFont(name: name, size: 13) != nil { return family }
    let manager = FileManager.default
    try manager.createDirectory(at: directory, withIntermediateDirectories: true)
    let url = directory.appendingPathComponent(UUID().uuidString).appendingPathExtension(source.pathExtension)
    try manager.copyItem(at: source, to: url)
    guard CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil) else {
      try? manager.removeItem(at: url)
      throw EngineFailure(message: "EditR couldn’t load this font. Try another file.")
    }
    return family
  }
}
