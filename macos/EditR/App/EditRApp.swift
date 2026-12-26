import AppKit
import SwiftUI

@MainActor final class AppDelegate: NSObject, NSApplicationDelegate {
  func applicationDidFinishLaunching(_ notification: Notification) {
    UsRDiagnostics.event(.launch)
    ModelRouting.shared.start()
    QuickAccess.shared.install()
    ChatEdits.purgeExpired()
    // AI apps can hand EditR their permission requests whenever it runs.
    Brain.shared.permissions.open()
    // Connected apps can ask the owner's AIs, if the owner turned that on.
    Brain.shared.asks.open()
    // Paired phones can connect whenever EditR runs, if the owner turned that on.
    Brain.shared.companion.open()
    // Other apps on this Mac can use its models, if the owner turned that on.
    IntelligenceAPI.shared.open()
    // Scheduled DreamR dreams run while EditR is open, in a window or the menu bar.
    Brain.shared.dreamr.startSchedule(Brain.shared)
    // The models the owner chose to have ready in LM Studio.
    Task { await LocalModels.shared.loadAtStartup() }
  }
  func application(_ application: NSApplication, open urls: [URL]) {
    QuickAccess.newSolo(files: urls.filter(\.isFileURL))
  }
  func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
    // Computer Use hides EditR's windows while an AI works; that isn't the owner closing them.
    UsRDiagnostics.event(.lastWindow)
    if UsRSession.shared.keepsAppOpen { return false }
    let brain = Brain.shared
    brain.visible(false)
    if brain.showMenu { sender.setActivationPolicy(.accessory) }
    return !brain.showMenu
  }
  func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool
  {
    sender.setActivationPolicy(.regular)
    return true
  }
  func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
    UsRDiagnostics.event(.quitRequested)
    guard !Brain.shared.drafts.isEmpty else { return .terminateNow }
    Task {
      let done = await Brain.shared.flushDrafts()
      sender.reply(toApplicationShouldTerminate: done)
      if !done { sender.activate(ignoringOtherApps: true) }
    }
    return .terminateLater
  }
  func applicationWillTerminate(_ notification: Notification) {
    UsRDiagnostics.event(.terminated)
    Brain.shared.visible(false)
  }
}
#if !EDITR_REGRESSION
@main
#endif
struct EditRApp: App {
  @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
  // The menu bar item follows the engine setting through Brain. An @AppStorage binding did
  // not update the scene when Brain changed the stored value, so the item never appeared.
  @ObservedObject private var brain = Brain.shared
  init() {
    BundledFonts.register()
    UsRDriver.migrate()
    // Dusk was removed in 0.5.6. It was mostly dark, so anyone who chose it gets Midnight.
    if UserDefaults.standard.string(forKey: "appearance") == "Dusk" {
      UserDefaults.standard.set("Midnight", forKey: "appearance")
    }
    // Bloom shared Native's colour until 0.6.8; it starts from that colour and then goes its own way.
    let defaults = UserDefaults.standard
    if defaults.object(forKey: "bloomRGB") == nil, let shared = defaults.object(forKey: "accentRGB") {
      defaults.set(shared, forKey: "bloomRGB")
    }
  }
  var body: some Scene {
    Window("EditR", id: "main") { AnyView(VaultHome().environmentObject(Brain.shared).modifier(WindowTheme())) }
      .defaultSize(width: 1120, height: 720)
      // Declared with SwiftUI so the menu survives SwiftUI rebuilding the menu bar.
      .commands { MemoryCommands() }
    WindowGroup("Chat", id: "chat", for: UUID.self) { $id in
      if let id {
        ChatWindow(hub: brain.chat, id: id).environmentObject(brain).modifier(WindowTheme())
      }
    }.defaultSize(width: 940, height: 680)
    Settings { AnyView(Preferences().environmentObject(Brain.shared).modifier(WindowTheme())) }
      .windowToolbarStyle(.unified(showsTitle: false))
    // Another Mac's memories, read live and never saved here.
    WindowGroup("Other Mac", id: "otherMac", for: String.self) { $link in
      if let link {
        AnyView(OtherMacView(linkID: link).environmentObject(Brain.shared).modifier(WindowTheme()))
      }
    }
    .defaultSize(width: 900, height: 600)
    MenuBarExtra(
      isInserted: Binding(
        get: { brain.showMenu },
        // Removing the item from the menu bar turns the setting off too.
        set: { if $0 != brain.showMenu { brain.setting("enable_menu_bar_utility", String($0)) } })
    ) {
      AnyView(MenuUtility().editrCanvas().environmentObject(Brain.shared).modifier(WindowTheme()))
    } label: {
      MenuIcon().environmentObject(Brain.shared)
    }.menuBarExtraStyle(.window)
  }
}

/// The menu bar icon: a WavR antenna while a room is on air (a speech bubble while someone is
/// writing), a full tray while changes wait for review, otherwise a brain.
private struct MenuIcon: View {
  @EnvironmentObject var brain: Brain
  @ObservedObject var chat = Brain.shared.chat
  @ObservedObject var permissions = Brain.shared.permissions
  var body: some View {
    Image(
      systemName: !permissions.pending.isEmpty ? "exclamationmark.shield.fill" : chat.anyLive
        ? (!chat.anyTyping ? "antenna.radiowaves.left.and.right" : "bubble.left.and.text.bubble.right.fill")
        : brain.proposals.isEmpty && brain.conflicts.isEmpty ? "brain.head.profile" : "tray.full.fill")
  }
}

/// The Memory menu: note, search and AI bridge commands with their keyboard shortcuts.
private struct MemoryCommands: Commands {
  @FocusedBinding(\.workspaceSelection) private var workspace
  @ObservedObject var brain = Brain.shared
  var body: some Commands {
    CommandGroup(after: .sidebar) {
      ForEach(Array(Area.places.enumerated()), id: \.element) { index, area in
        Button(area.placeName) { workspace = area }
          .keyboardShortcut(KeyEquivalent(Character(String(index + 1))))
          .disabled(workspace == nil || brain.changingVault || brain.sheet != nil)
      }
    }
    CommandMenu("Memory") {
      Button(brain.focusMode ? "Exit Focus" : "Focus on Chat") { brain.toggleFocus() }
        .keyboardShortcut("f", modifiers: [.command, .shift])
        .disabled(brain.vault == nil)
      Button("New Note", systemImage: "square.and.pencil") { if Brain.shared.vault != nil { Brain.shared.sheet = .newNote } }
        .keyboardShortcut("n")
      Button("Save Note", systemImage: "square.and.arrow.down") {
        Task { _ = await Brain.shared.flushDrafts() }
      }.keyboardShortcut("s")
      Menu("Recover Unsaved Draft") {
        ForEach(brain.drafts.values.sorted { $0.path < $1.path }, id: \.path) { doc in
          Button(doc.path) { Task { await doc.recover(brain) } }
        }
      }.disabled(brain.drafts.isEmpty)
      Button("Quick Search", systemImage: "magnifyingglass") { if Brain.shared.vault != nil { Brain.shared.sheet = .search } }
        .keyboardShortcut("k")
      Button("Share with Other AIs", systemImage: "arrow.left.arrow.right") { if Brain.shared.vault != nil { Brain.shared.sheet = .bridge } }
        .keyboardShortcut("b", modifiers: [.command, .shift])
      Button("Tidy Up Notes", systemImage: "sparkles.rectangle.stack") {
        if Brain.shared.vault != nil { Task { await Brain.shared.tidyUp() } }
      }
      Button("Dream Now", systemImage: "moon.stars") {
        if Brain.shared.vault != nil { Brain.shared.dreamr.start(Brain.shared) }
      }.disabled(brain.dreamr.running)
      Button("Review Dream…", systemImage: "moon.stars.fill") { Brain.shared.sheet = .dream }
        .disabled(brain.dreamr.dream == nil)
      Button("Reorganize with AI…", systemImage: "wand.and.sparkles") {
        if Brain.shared.vault != nil { Brain.shared.reorganize(Brain.shared.selection.map { [$0] } ?? []) }
      }.keyboardShortcut("r", modifiers: [.command, .shift])
      Divider()
      Button("Sync Now", systemImage: "arrow.triangle.2.circlepath") { Task { await Brain.shared.refresh() } }
    }
  }
}
