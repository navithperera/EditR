import SwiftUI

/// One local command per submission. No shell, PTY, startup scripts, child
/// processes or inherited environment. Detached readers only receive a pipe.
enum CodeTerminalCommand {
  static let limit = 65536
  static let tools = ["cat": "/bin/cat", "ls": "/bin/ls", "pwd": "/bin/pwd",
    "head": "/usr/bin/head", "tail": "/usr/bin/tail", "grep": "/usr/bin/grep",
    "wc": "/usr/bin/wc", "diff": "/usr/bin/diff"]

  // Pass paths as profile parameters. A missing sandbox or profile error
  // fails the command. Never retry without the sandbox.
  private static let profile = """
    (version 1)
    (deny default)
    (allow process-exec (literal (param "TOOL")))
    (allow file-read* (subpath (param "ROOT")) (literal (param "TOOL"))
     (subpath "/usr/lib") (subpath "/System/Library") (subpath "/usr/share/locale")
     (literal "/dev/null") (literal "/dev/urandom"))
    (allow sysctl-read)
    (allow file-read-metadata (literal "/"))
    (allow file-map-executable (literal (param "TOOL")) (subpath "/usr/lib") (subpath "/System/Library"))
    (import "dyld-support.sb")
    """

  static func arguments(_ line: String, root: String) throws -> [String] {
    guard !line.isEmpty, line.utf8.count <= 4096, line == printable(line) else {
      throw EngineFailure(message: "Enter one command up to 4 KB.")
    }
    var words: [String] = []
    var word = ""
    var quote: Character?
    for c in line {
      if c.isNewline { throw EngineFailure(message: "Run one line at a time.") }
      if let delimiter = quote {
        if c == delimiter { quote = nil } else { word.append(c) }
      } else if c == "\"" || c == "'" { quote = c }
      else if c.isWhitespace {
        if !word.isEmpty { words.append(word); word = "" }
      } else { word.append(c) }
    }
    if !word.isEmpty { words.append(word) }
    guard quote == nil else { throw EngineFailure(message: "Close the quotation marks.") }
    guard let name = words.first, let tool = tools[name] else {
      throw EngineFailure(message: "Choose a listed command. Shell syntax is unavailable.")
    }
    return ["-D", "ROOT=" + root, "-D", "TOOL=" + tool, "-p", profile, tool] + words.dropFirst()
  }

  /// Render plain text. Never interpret terminal controls, hyperlinks or
  /// clipboard sequences. Replace invisible direction overrides as well.
  static func printable(_ text: String) -> String {
    var clean = ""
    for scalar in text.unicodeScalars {
      if scalar == "\n" || scalar == "\t" || !CharacterSet.controlCharacters.contains(scalar) {
        clean.unicodeScalars.append(scalar)
      } else { clean.append("�") }
    }
    return clean
  }
}

struct CodeTerminal: View {
  let space: CodeWorkspace
  @ObservedObject var room: WavRRoom
  @AppStorage(CodeWorkspace.key) private var enabled = false
  @Environment(\.dismiss) private var dismiss
  @FocusState private var focused: Bool
  @State private var command = ""
  @State private var output = ""
  @State private var process: Process?
  @State private var timeout: Task<Void, Never>?
  private var active: Bool {
    enabled && room.live && room.workspace == space && !room.onAir && room.computerUse == .off
  }

  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      Label("Read-only terminal", systemImage: "terminal").editrFont(.title3, weight: .semibold)
      Text(verbatim: space.tree.path).textSelection(.enabled).lineLimit(2).truncationMode(.middle)
      Text("Run one command at a time in this worktree. Quote paths with spaces. No shell or network. Commands stop after 15 seconds or 64 KB of output.")
      Text(verbatim: CodeTerminalCommand.tools.keys.sorted().joined(separator: "   "))
        .font(.system(.body, design: .monospaced)).foregroundStyle(.secondary)
      ScrollView([.horizontal, .vertical]) {
        Text(verbatim: output).textSelection(.enabled).font(.system(.body, design: .monospaced))
      }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
      HStack {
        TextField("Command", text: $command).focused($focused).editrField()
          .onSubmit(run).disabled(process != nil)
        if process != nil {
          Button("Stop") { stop() }.keyboardShortcut(".", modifiers: .command)
        } else {
          Button("Run") { run() }.disabled(!active || command.isEmpty)
        }
        Button("Clear") { output = ""; command = "" }.disabled(process != nil)
        Button("Done") { stop(); dismiss() }.keyboardShortcut(.cancelAction)
      }
    }.padding(20).frame(width: 660, height: 460).editrCanvas()
      .onAppear { focused = true }
      .onChange(of: active) { if !active { stop(); dismiss() } }
      .onDisappear { stop() }
  }

  private func run() {
    guard active, CodeWorkspace.enabled, process == nil, room.folders == [space.folder],
      let config = Brain.shared.config, Brain.shared.vault?.id == space.vault,
      ChatFolders.resolved(space.folder) == space.tree.path,
      ChatFolders.refusal(space.folder, vaults: config.vaults.map(\.path)) == nil else {
      output = "Check that the same worktree is still open."
      return
    }
    let child = Process()
    let pipe = Pipe()
    do {
      child.executableURL = URL(fileURLWithPath: "/usr/bin/sandbox-exec")
      child.arguments = try CodeTerminalCommand.arguments(command, root: space.tree.path)
      child.environment = ["HOME": "/nonexistent", "LC_ALL": "C", "TERM": "dumb"]
      child.currentDirectoryURL = space.folder
      child.standardInput = FileHandle.nullDevice
      child.standardOutput = pipe
      child.standardError = pipe
      try child.run()
    } catch {
      output = error.localizedDescription
      return
    }
    output = "Running…"
    process = child
    timeout = Task {
      try? await Task.sleep(for: .seconds(15))
      if !Task.isCancelled, process === child { stop("Time limit reached.") }
    }
    Task {
      let result = await Task.detached {
        let reader = pipe.fileHandleForReading
        defer { try? reader.close() }
        var data = Data()
        do {
          while data.count <= CodeTerminalCommand.limit,
            let part = try reader.read(upToCount: 8192), !part.isEmpty {
            data.append(part)
          }
        } catch {
          if child.isRunning { child.terminate() }
          return "Couldn’t read command output."
        }
        let text = CodeTerminalCommand.printable(String(decoding: data.prefix(CodeTerminalCommand.limit), as: UTF8.self))
        if data.count > CodeTerminalCommand.limit {
          if child.isRunning { child.terminate() }
          return text + "\nOutput limit reached."
        }
        child.waitUntilExit()
        return text + "\nExit status \(child.terminationStatus)"
      }.value
      guard process === child else { return }
      stop(result)
    }
  }

  private func stop(_ message: String = "Stopped.") {
    timeout?.cancel()
    timeout = nil
    if let process, process.isRunning { process.terminate() }
    process = nil
    output = message
    focused = true
  }
}
