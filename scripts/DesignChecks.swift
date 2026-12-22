import SwiftUI

/// Run with scripts/design-checks.sh in a signed-in macOS desktop session.
/// Uses the production appearance modifier and editor, without starting app services.
@main @MainActor struct DesignChecks {
  final class Probe: ObservableObject {
    @Published var draft = String(repeating: "A line of unsaved text.\n", count: 250)
    var starts = 0
    var ticks = 0
  }
  struct Fixture: View {
    @ObservedObject var probe: Probe
    var body: some View {
      MarkdownInput(value: $probe.draft, size: 14, monospaced: true)
        .task {
          probe.starts += 1
          while !Task.isCancelled {
            probe.ticks += 1
            try? await Task.sleep(for: .milliseconds(10))
          }
        }
        .editrField().editrCard().editrCanvas()
        .modifier(WindowTheme())
    }
  }
  static func editor(in view: NSView) -> NSTextView? {
    if let text = view as? NSTextView { return text }
    for child in view.subviews {
      if let text = editor(in: child) { return text }
    }
    return nil
  }
  static func checkContrast() {
    func luminance(_ color: Color) -> Double {
      let rgb = NSColor(color).usingColorSpace(.sRGB)!
      func channel(_ c: Double) -> Double {
        c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4)
      }
      return 0.2126 * channel(rgb.redComponent) + 0.7152 * channel(rgb.greenComponent) + 0.0722 * channel(rgb.blueComponent)
    }
    func check(_ ink: Color, _ paper: Color) {
      let x = luminance(ink), y = luminance(paper)
      let ratio = (max(x,y) + 0.05) / (min(x,y) + 0.05)
      precondition(ratio >= 4.5, "Insufficient contrast \(ratio) for \(ink) on \(paper)")
    }
    for dark in [false, true] {
      for rgb in [0x000000, 0xffffff, 0xffff00, 0xff0000, 0x00ff00, 0x0000ff, 0x176F61, 0xff00ff] {
        check(readableAccent(rgb, dark: dark), Color(atlasRGB: dark ? 0x292929 : 0xf5f5f5))
        for style in [EditRStyle.folio, .bloom, .retro] {
          let theme = Theme(style: style, dark: dark, accentRGB: rgb)
          check(theme.primary, theme.canvas)
          check(theme.onPrimary, theme.primary)
          check(theme.onPrimaryContainer, theme.primaryContainer)
          check(theme.secondaryText, theme.surface)
          check(theme.text, theme.surfaceHigh)
        }
      }
    }
    print("Passed 256 palette contrast checks")
  }
  /// Only mount the overview and visual components. No vault or live chat services.
  static func gallery() throws {
    let output = URL(fileURLWithPath: "build/design", isDirectory: true)
    let fonts = URL(fileURLWithPath: "macos/EditR/Fonts", isDirectory: true)
    for url in try FileManager.default.contentsOfDirectory(at: fonts, includingPropertiesForKeys: nil)
      where url.pathExtension == "ttf" {
      CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
    }
    let brain = Brain()
    brain.config = .init(vaults: [.init(id: "demo", name: "Field notes", path: "/Example", is_cloud_synced: false)],
                         active_vault_id: "demo", write_mode: "approval", lock_memory_files: false,
                         shadow_git_enabled: true, enable_menu_bar_utility: false)
    brain.notes = ["project", "knowledge", "profile", "journal", "knowledge", "project"].enumerated().map { i, kind in
      NoteRow(path: "\(kind)/\(i).md", title: "Note \(i)", type: kind, updated: "", summary: "", tags: "")
    }
    brain.proposals = [.init(proposal_id: "1", target_path: "project/0.md", action: "edit",
                             source_ai: "Assistant", reason: "Update", title: "Studio plans")]
    let defaults = UserDefaults.standard
    let window = NSWindow(contentRect: .zero, styleMask: [.titled], backing: .buffered, defer: false)
    func mount<V: View>(_ view: V, width: CGFloat, height: CGFloat) {
      window.contentView = NSHostingView(rootView: view.editrCanvas()
        .background(Color(nsColor: .windowBackgroundColor))
        .environmentObject(brain).modifier(WindowTheme()).environment(\.scenePhase, .active))
      window.setContentSize(.init(width: width, height: height))
      window.center()
      window.orderBack(nil)
    }
    func frame(after delay: Double) -> NSBitmapImageRep {
      RunLoop.main.run(until: Date().addingTimeInterval(delay))
      let view = window.contentView!
      let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds)!
      view.cacheDisplay(in: view.bounds, to: bitmap)
      return bitmap
    }
    defaults.set(0x176F61, forKey: "accentRGB")
    mount(Overview(go: { _ in }), width: 720, height: 640)
    for dark in [false, true] {
      window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
      defaults.set(dark ? "Midnight" : "Daylight", forKey: "appearance")
      defaults.set(dark, forKey: "homeTiles")
      for style in EditRStyle.allCases {
        defaults.set(style.rawValue, forKey: "style")
        let name = "\(style.rawValue)-\(dark ? "tiles" : "list").png"
        try frame(after: 0.4).representation(using: .png, properties: [:])!.write(to: output.appendingPathComponent(name))
      }
    }
    // Sliders by purpose in every style: Solo's effort with its scale, an amount and a rate.
    mount(VStack(alignment: .leading, spacing: 18) {
      StyledSlider(value: .constant(3), range: 0...4, step: 1, label: "Effort", valueLabel: "High",
                   marks: ["Min", "Low", "Med", "High", "Max"])
      StyledSlider(value: .constant(0.6), range: 0...1, purpose: .amount, label: "Length")
      StyledSlider(value: .constant(1.3), range: 0.5...2, purpose: .rate, origin: 1, label: "Speed")
    }.padding(20).frame(width: 300), width: 300, height: 170)
    for dark in [false, true] {
      window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
      defaults.set(dark ? "Midnight" : "Daylight", forKey: "appearance")
      for style in EditRStyle.allCases {
        defaults.set(style.rawValue, forKey: "style")
        let name = "sliders-\(style.rawValue)-\(dark ? "dark" : "light").png"
        try frame(after: 0.3).representation(using: .png, properties: [:])!.write(to: output.appendingPathComponent(name))
      }
    }
    // Usage bars: a quarter, two thirds, and near the limit.
    mount(VStack(spacing: 14) {
      UsageBar(used: 0.25)
      UsageBar(used: 0.66)
      UsageBar(used: 0.95)
    }.padding(20), width: 320, height: 120)
    for dark in [false, true] {
      window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
      defaults.set(dark ? "Midnight" : "Daylight", forKey: "appearance")
      for style in EditRStyle.allCases {
        defaults.set(style.rawValue, forKey: "style")
        try frame(after: 0.3).representation(using: .png, properties: [:])!
          .write(to: output.appendingPathComponent("usage-\(style.rawValue)-\(dark ? "dark" : "light").png"))
      }
    }
    // The voice controls and thinking marks: Live off and on, dictation idle, and thinking.
    mount(HStack(spacing: 18) {
      LiveMark(on: false)
      LiveMark(on: true, level: 0.6)
      DictationMark(listening: false)
      ThinkingMark(tint: nil)
    }.padding(20), width: 360, height: 80)
    for dark in [false, true] {
      window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
      defaults.set(dark ? "Midnight" : "Daylight", forKey: "appearance")
      for style in EditRStyle.allCases {
        defaults.set(style.rawValue, forKey: "style")
        try frame(after: 0.3).representation(using: .png, properties: [:])!
          .write(to: output.appendingPathComponent("voice-\(style.rawValue)-\(dark ? "dark" : "light").png"))
      }
    }
    // Their motion: twelve frames a style, about a second and a half, in Daylight.
    window.appearance = NSAppearance(named: .aqua)
    defaults.set("Daylight", forKey: "appearance")
    window.orderFront(nil)
    for style in EditRStyle.allCases where style != .native {
      defaults.set(style.rawValue, forKey: "style")
      let url = output.appendingPathComponent("voice-\(style.rawValue).gif")
      let gif = CGImageDestinationCreateWithURL(url as CFURL, "com.compuserve.gif" as CFString, 12, nil)!
      CGImageDestinationSetProperties(gif, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]] as CFDictionary)
      for i in 0..<12 {
        CGImageDestinationAddImage(gif, frame(after: i == 0 ? 0.4 : 0.125).cgImage!,
          [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFDelayTime: 0.125]] as CFDictionary)
      }
      precondition(CGImageDestinationFinalize(gif))
    }
    window.orderBack(nil)
    defaults.set("retro", forKey: "style")
    mount(VStack(spacing: 24) {
      StylePreviews(selection: .constant("retro"))
      HStack(spacing: 16) {
        PixelReader()
        ProgressView("Searching")
        Spacer()
        PixelActivity(writing: true)
        Text("Writing")
      }
    }.padding(20), width: 520, height: 210)
    window.orderFront(nil)
    let url = output.appendingPathComponent("retro-motion.gif")
    let gif = CGImageDestinationCreateWithURL(url as CFURL, "com.compuserve.gif" as CFString, 8, nil)!
    CGImageDestinationSetProperties(gif, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]] as CFDictionary)
    for i in 0..<8 {
      CGImageDestinationAddImage(gif, frame(after: i == 0 ? 0.4 : 0.12).cgImage!,
        [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFDelayTime: 0.125]] as CFDictionary)
    }
    precondition(CGImageDestinationFinalize(gif))
    window.orderOut(nil)
    let columns = EditRStyle.allCases.map { style in
      """
      <section><h2>\(style.title)</h2>
      <img src="\(style.rawValue)-list.png" alt="\(style.title) Daylight list">
      <img src="\(style.rawValue)-tiles.png" alt="\(style.title) Midnight tiles"></section>
      """
    }.joined()
    let page = """
    <!doctype html><html lang="en"><meta charset="utf-8"><title>EditR appearance comparison</title>
    <style>body{font:15px system-ui;margin:3%;background:#eae8e2;color:#191919}
    main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,320px),1fr));gap:12px}
    img{display:block;width:100%;margin-bottom:12px}h2{font-size:17px}</style>
    <h1>EditR · Home</h1><p>Daylight lists and Midnight tiles with the same six sample memories.</p>
    <main>\(columns)</main><h2>Retro activity</h2>
    <img style="max-width:520px" src="retro-motion.gif" alt="Pixel search and writing indicators"></html>
    """
    try page.write(to: output.appendingPathComponent("styles.html"), atomically: false, encoding: .utf8)
  }

  static func main() {
    precondition(ProcessInfo.processInfo.environment["CFFIXED_USER_HOME"] == ProcessInfo.processInfo.environment["EDITR_HOOKS_HOME"])
    precondition(ChatFolders.resolved(FileManager.default.homeDirectoryForCurrentUser)
      == ChatFolders.resolved(URL(fileURLWithPath: ProcessInfo.processInfo.environment["EDITR_HOOKS_HOME"]!)))
    let app = NSApplication.shared
    app.setActivationPolicy(.accessory)
    if CommandLine.arguments.contains("--gallery") { try! gallery() }
    checkContrast()
    let defaults = UserDefaults.standard
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 620, height: 400),
                          styleMask: [.titled, .resizable], backing: .buffered, defer: false)
    let probe = Probe()
    let host = NSHostingView(rootView: Fixture(probe: probe))
    window.contentView = host
    window.orderBack(nil)
    func settle(_ seconds: Double) { RunLoop.main.run(until: Date().addingTimeInterval(seconds)) }
    defaults.set(-1, forKey: "accentRGB")
    defaults.set("native", forKey: "style")
    settle(0.3)
    let text = editor(in: host)!
    precondition(window.makeFirstResponder(text))
    text.insertText("Draft", replacementRange: NSRange(location: 0, length: 0))
    settle(0.1)
    let draft = probe.draft
    precondition(draft.hasPrefix("Draft"))
    let selection = NSRange(location: 2400, length: 8)
    text.setSelectedRange(selection)
    for dark in [false, true] {
      let appearance = dark ? "Midnight" : "Daylight"
      defaults.set(appearance, forKey: "appearance")
      window.setContentSize(dark ? NSSize(width: 450, height: 300) : NSSize(width: 740, height: 420))
      settle(0.3)
      text.scrollRangeToVisible(selection)
      settle(0.1)
      let origin = text.visibleRect.origin
      let frame = window.frame
      let ticks = probe.ticks
      for delay in [0.25, 0.035] {
        for style in ["folio", "bloom", "retro", "native", "bloom", "folio", "retro", "bloom", "native", "retro", "folio", "native"] {
          defaults.set(style, forKey: "style")
          settle(delay)
          precondition(editor(in: host) === text && window.firstResponder === text)
          precondition(text.string == draft && text.selectedRange() == selection)
          precondition(abs(text.visibleRect.origin.y - origin.y) <= 1)
          precondition(window.frame == frame && defaults.string(forKey: "appearance") == appearance)
          precondition(probe.starts == 1 && text.undoManager?.canUndo == true)
          if delay > 0.2 {
            let expected = Theme(style: EditRStyle(rawValue: style)!, dark: dark)
            precondition(text.backgroundColor == NSColor(expected.paper))
          }
        }
      }
      precondition(probe.ticks > ticks)
    }
    text.undoManager?.undo()
    precondition(!text.string.hasPrefix("Draft"))
    text.undoManager?.redo()
    precondition(text.string == draft)
    print("Passed 48 style switches, editor identity, draft, focus, selection, scroll, frame, task and undo/redo")

    let card = QuestionCard(questions: [.init(title: "Which audience?", multiple: true, options: [
      .init(label: "Team", detail: "Use internal terms", recommended: true),
      .init(label: "Public", detail: "Explain technical terms", recommended: false)
    ])])
    let controls = NSHostingView(rootView: VStack {
      QuestionForm(card: card) { _ in preconditionFailure("Unexpected answer") }
      ChatPicker(rows: [.init(title: "/meeting", detail: "Write a summary")], selection: 0,
        pick: { _ in preconditionFailure("Unexpected selection") }, edit: { _ in }, empty: "", commands: true)
    }.padding().editrCanvas().modifier(WindowTheme()))
    window.contentView = controls
    func names(_ object: Any, depth: Int = 0) -> [String] {
      guard depth < 20, let element = object as? NSAccessibilityProtocol else { return [] }
      let children = element.accessibilityChildren() ?? []
      return [element.accessibilityLabel() ?? "", element.accessibilityTitle() ?? ""]
        + children.flatMap { names($0, depth: depth + 1) }
    }
    let inspectLabels = AXIsProcessTrusted()
    for style in EditRStyle.allCases {
      defaults.set(style.rawValue, forKey: "style")
      for dark in [false, true] {
        defaults.set(dark ? "Midnight" : "Daylight", forKey: "appearance")
        window.setContentSize(.init(width: dark ? 460 : 720, height: 560))
        settle(0.3)
        controls.layoutSubtreeIfNeeded()
        precondition(controls.fittingSize.height <= controls.bounds.height)
        let bitmap = controls.bitmapImageRepForCachingDisplay(in: controls.bounds)!
        controls.cacheDisplay(in: controls.bounds, to: bitmap)
        precondition(bitmap.pixelsWide > 0 && bitmap.pixelsHigh > 0)
        if CommandLine.arguments.contains("--controls") {
          let file = "build/design/controls-\(style.rawValue)-\(dark ? "dark" : "light").png"
          try! bitmap.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: file))
        }
        guard inspectLabels else { continue }
        let labels = names(controls).joined(separator: " ")
        for name in ["Team", "Public", "Other", "Skip", "Send answer", "/meeting", "New Snippet"] {
          precondition(labels.contains(name), "Missing accessible control \(name) in \(style) \(labels)")
        }
      }
    }
    print("Rendered the question form and picker in eight style and appearance combinations")
    if inspectLabels {
      print("Passed question and picker accessibility labels in eight style and appearance combinations")
    } else {
      print("Blocked: Accessibility permission unavailable for the label checks.")
      if CommandLine.arguments.contains("--require-accessibility") { exit(2) }
    }
  }
}
