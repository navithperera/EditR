// editr-gemma: runs Gemma for Computer Use's Fast executor, on the Neural Engine.
//
// It is a process of its own for three reasons. Google's LiteRT-LM runtime is not signed by EditR,
// so loading it needs library validation off, which EditR itself keeps on. Its memory goes back to
// the Mac the moment it quits. And it shuts itself in before loading anything: no network, no other
// programs, and no writing outside the model's cache.
//
// It loads only the two libraries whose SHA-256 is pinned below, so nothing can take their place.
// It reads one JSON request per line on stdin and answers one line on stdout. It never logs what it
// is asked. When EditR goes away, stdin closes and it quits.
//
// The prompts are the ones the model was trained on, by Kamil Pyć's Skyfall (MIT):
// https://github.com/PycKamil/skyfall

import CryptoKit
import Foundation

struct Problem: Error { let message: String }

struct Request: Decodable {
  let id: Int
  /// "pick" chooses from `lines`; "ask" answers `text`, about `image` if there is one.
  let op: String
  var lines: [String]?
  var text: String?
  /// A JPEG, in base64.
  var image: String?
}
struct Reply: Encodable {
  var id: Int
  /// The chosen line, or nil for none of them.
  var pick: Int?
  /// How sure the model is, from 0 to 1.
  var p: Double?
  var text: String?
  var error: String?
}

// MARK: The runtime

/// The parts of LiteRT-LM's C interface used here. Every function returns 0 when it worked.
final class Runtime {
  typealias Handle = UnsafeMutableRawPointer
  typealias Out = UnsafeMutablePointer<UnsafeMutableRawPointer?>
  typealias Text = UnsafePointer<CChar>

  /// The libraries EditR downloads, by SHA-256. Keep in step with Gemma.swift.
  static let pins = [
    "liblitert-lm.dylib": "2cf700abd2b3ccce104a8728689c2e2e9ca2bdcbc530707f3ae6f132ad56c5a8",
    "libLiteRtDispatch_AppleCoreAI.dylib": "cbc11f6b32e828cf7664760e52b01db5e51fd0e012e2a0dfea034b26bb388f91",
  ]
  let library: Handle
  let engine: Handle

  init(folder: String, model: String, cache: String) throws {
    for (name, pin) in Self.pins {
      guard let data = try? Data(contentsOf: URL(fileURLWithPath: folder + "/" + name), options: .mappedIfSafe),
        SHA256.hash(data: data).map({ String(format: "%02x", $0) }).joined() == pin
      else { throw Problem(message: "\(name) isn't the version EditR checked. Download Gemma again.") }
    }
    guard let library = dlopen(folder + "/liblitert-lm.dylib", RTLD_NOW) else { throw Problem(message: "The runtime didn't load.") }
    self.library = library
    typealias Create = @convention(c) (Text, Text, Text, Text, Out) -> Int32
    typealias SetText = @convention(c) (Handle, Text) -> Int32
    typealias SetNumber = @convention(c) (Handle, Int32) -> Int32
    typealias Make = @convention(c) (Handle, Out) -> Int32
    func symbol<T>(_ name: String, as type: T.Type) throws -> T { try Self.symbol(library, name, as: type) }
    var settings: Handle?
    // Language on the Neural Engine, pictures on the GPU, sound (unused) on the CPU.
    try Self.check(symbol("engine_settings_create", as: Create.self)(model, "npu", "gpu", "cpu", &settings), library, "settings")
    guard let settings else { throw Problem(message: "The runtime made no settings.") }
    try Self.check(symbol("engine_settings_set_litert_dispatch_lib_dir", as: SetText.self)(settings, folder), library, "libraries")
    try Self.check(symbol("engine_settings_set_cache_dir", as: SetText.self)(settings, cache), library, "cache")
    try Self.check(symbol("engine_settings_set_max_num_tokens", as: SetNumber.self)(settings, 4096), library, "tokens")
    var engine: Handle?
    try Self.check(symbol("engine_create", as: Make.self)(settings, &engine), library, "engine")
    guard let engine else { throw Problem(message: "The runtime made no engine.") }
    self.engine = engine
  }

  private static func symbol<T>(_ library: Handle, _ name: String, as type: T.Type) throws -> T {
    guard let address = dlsym(library, "litert_lm_" + name) else { throw Problem(message: "The runtime has no \(name).") }
    return unsafeBitCast(address, to: type)
  }
  private static func check(_ status: Int32, _ library: Handle, _ step: String) throws {
    guard status != 0 else { return }
    // The runtime's own message can quote the prompt, so only the step and number are passed on.
    throw Problem(message: "Gemma stopped at \(step) (\(status)).")
  }
  func symbol<T>(_ name: String, as type: T.Type) throws -> T { try Self.symbol(library, name, as: type) }
  func check(_ status: Int32, _ step: String) throws { try Self.check(status, library, step) }
  func make(_ name: String) throws -> Handle {
    var handle: Handle?
    try check(symbol(name, as: (@convention(c) (Out) -> Int32).self)(&handle), name)
    guard let handle else { throw Problem(message: "The runtime made no \(name).") }
    return handle
  }
  func delete(_ name: String, _ handle: Handle?) {
    if let handle, let free = try? symbol(name, as: (@convention(c) (Handle) -> Int32).self) { _ = free(handle) }
  }
  /// Settings for a session that always takes the likeliest token. The caller deletes them.
  func sessionConfig(tokens: Int32, template: Bool) throws -> Handle {
    typealias Create = @convention(c) (Int32, Out) -> Int32
    typealias SetNumber = @convention(c) (Handle, Int32) -> Int32
    typealias SetFloat = @convention(c) (Handle, Float) -> Int32
    typealias SetFlag = @convention(c) (Handle, Bool) -> Int32
    typealias SetHandle = @convention(c) (Handle, Handle) -> Int32
    var made: Handle?
    try check(symbol("sampler_params_create", as: Create.self)(0, &made), "sampler")
    guard let sampler = made else { throw Problem(message: "The runtime made no sampler.") }
    defer { delete("sampler_params_delete", sampler) }
    try check(symbol("sampler_params_set_top_k", as: SetNumber.self)(sampler, 1), "sampler")
    try check(symbol("sampler_params_set_temperature", as: SetFloat.self)(sampler, 0), "sampler")
    let config = try make("session_config_create")
    if !template { try check(symbol("session_config_set_apply_prompt_template", as: SetFlag.self)(config, false), "session") }
    try check(symbol("session_config_set_sampler_params", as: SetHandle.self)(config, sampler), "session")
    try check(symbol("session_config_set_max_output_tokens", as: SetNumber.self)(config, tokens), "session")
    return config
  }
}

/// Text the model has read, which can be copied and scored without reading it again.
final class Session {
  let runtime: Runtime
  let handle: Runtime.Handle
  init(_ runtime: Runtime) throws {
    typealias Create = @convention(c) (Runtime.Handle, Runtime.Handle, Runtime.Out) -> Int32
    self.runtime = runtime
    let config = try runtime.sessionConfig(tokens: 1, template: false)
    defer { runtime.delete("session_config_delete", config) }
    var made: Runtime.Handle?
    try runtime.check(runtime.symbol("engine_create_session", as: Create.self)(runtime.engine, config, &made), "session")
    guard let made else { throw Problem(message: "The runtime made no session.") }
    handle = made
  }
  init(copying other: Session) throws {
    typealias Clone = @convention(c) (Runtime.Handle, Runtime.Out) -> Int32
    runtime = other.runtime
    var made: Runtime.Handle?
    try runtime.check(runtime.symbol("session_clone", as: Clone.self)(other.handle, &made), "copy")
    guard let made else { throw Problem(message: "The runtime made no copy.") }
    handle = made
  }
  deinit { runtime.delete("session_delete", handle) }

  func read(_ text: String) throws {
    typealias Create = @convention(c) (Int32, UnsafeRawPointer?, Int, Runtime.Out) -> Int32
    typealias Prefill = @convention(c) (Runtime.Handle, Runtime.Out, Int) -> Int32
    var input: Runtime.Handle?
    let bytes = Array(text.utf8)
    try bytes.withUnsafeBytes { try runtime.check(runtime.symbol("input_data_create", as: Create.self)(0, $0.baseAddress, bytes.count, &input), "input") }
    defer { runtime.delete("input_data_delete", input) }
    try runtime.check(runtime.symbol("session_run_prefill", as: Prefill.self)(handle, &input, 1), "reading")
  }

  /// How likely each of `answers` is to come next, as probabilities that add up to 1.
  func score(_ answers: [String]) throws -> [Double] {
    typealias Score = @convention(c) (Runtime.Handle, UnsafePointer<UnsafePointer<CChar>?>?, Int, Bool, Runtime.Out) -> Int32
    typealias Count = @convention(c) (Runtime.Handle, UnsafeMutablePointer<UInt>) -> Int32
    typealias Has = @convention(c) (Runtime.Handle, UInt, UnsafeMutablePointer<Bool>) -> Int32
    typealias Get = @convention(c) (Runtime.Handle, UInt, UnsafeMutablePointer<Float>) -> Int32
    let texts: [UnsafePointer<CChar>?] = answers.map { UnsafePointer(strdup($0)) }
    defer { texts.forEach { free(UnsafeMutableRawPointer(mutating: $0)) } }
    var made: Runtime.Handle?
    try texts.withUnsafeBufferPointer {
      try runtime.check(runtime.symbol("session_run_text_scoring", as: Score.self)(handle, $0.baseAddress, $0.count, false, &made), "scoring")
    }
    guard let responses = made else { throw Problem(message: "The runtime gave no scores.") }
    defer { runtime.delete("responses_delete", responses) }
    var count: UInt = 0
    try runtime.check(runtime.symbol("responses_get_num_candidates", as: Count.self)(responses, &count), "scores")
    // Every answer must have a score: a gap would shift the ones after it onto the wrong control.
    guard Int(count) == answers.count else { throw Problem(message: "The runtime left out a score.") }
    let scores = try (0..<count).map { index -> Double in
      var has = false
      var score: Float = 0
      try runtime.check(runtime.symbol("responses_has_score_at", as: Has.self)(responses, index, &has), "scores")
      try runtime.check(runtime.symbol("responses_get_score_at", as: Get.self)(responses, index, &score), "scores")
      guard has, score.isFinite else { throw Problem(message: "The runtime left out a score.") }
      return Double(score)
    }
    let top = scores.max() ?? 0
    let total = scores.map { exp($0 - top) }.reduce(0, +)
    return scores.map { exp($0 - top) / total }
  }
}

/// One question about a picture, answered in a few sentences.
final class Conversation {
  /// What the runtime streams back, from its own thread.
  private final class Stream: @unchecked Sendable {
    let runtime: Runtime
    private let condition = NSCondition()
    private var text = ""
    private var finished = false
    private var failed = false
    init(_ runtime: Runtime) { self.runtime = runtime }
    func take(_ chunk: Runtime.Handle?) {
      typealias GetText = @convention(c) (Runtime.Handle, UnsafeMutablePointer<UnsafePointer<CChar>?>) -> Int32
      typealias GetFlag = @convention(c) (Runtime.Handle, UnsafeMutablePointer<Bool>) -> Int32
      condition.lock()
      defer { condition.broadcast(); condition.unlock() }
      guard let chunk, let getError = try? runtime.symbol("stream_chunk_get_error", as: GetText.self),
        let getText = try? runtime.symbol("stream_chunk_get_text", as: GetText.self),
        let isFinal = try? runtime.symbol("stream_chunk_is_final", as: GetFlag.self)
      else { finished = true; failed = true; return }
      var pointer: UnsafePointer<CChar>?
      if getError(chunk, &pointer) == 0, pointer != nil { finished = true; failed = true; return }
      pointer = nil
      if getText(chunk, &pointer) == 0, let pointer { text += Self.words(String(cString: pointer)) }
      var last = false
      _ = isFinal(chunk, &last)
      if last { finished = true }
    }
    func wait() -> String? {
      condition.lock()
      defer { condition.unlock() }
      while !finished { condition.wait() }
      return failed ? nil : text
    }
    /// A chunk is a message in JSON, or plain words.
    static func words(_ chunk: String) -> String {
      guard let message = try? JSONSerialization.jsonObject(with: Data(chunk.utf8)) as? [String: Any] else { return chunk }
      if let text = message["content"] as? String { return text }
      return ((message["content"] as? [[String: Any]]) ?? []).compactMap { $0["text"] as? String }.joined()
    }
  }

  static func ask(_ runtime: Runtime, text: String, image: String?, tokens: Int32) throws -> String {
    typealias SetFlag = @convention(c) (Runtime.Handle, Bool) -> Int32
    typealias SetNumber = @convention(c) (Runtime.Handle, Int32) -> Int32
    typealias SetHandle = @convention(c) (Runtime.Handle, Runtime.Handle) -> Int32
    typealias Create = @convention(c) (Runtime.Handle, Runtime.Handle, Runtime.Out) -> Int32
    typealias Callback = @convention(c) (UnsafeMutableRawPointer?, UnsafeMutableRawPointer?) -> Void
    typealias Send = @convention(c) (Runtime.Handle, Runtime.Text, Runtime.Text, Runtime.Handle, Callback, UnsafeMutableRawPointer) -> Int32
    let thinking = try runtime.make("thinking_config_create")
    defer { runtime.delete("thinking_config_delete", thinking) }
    try runtime.check(runtime.symbol("thinking_config_set_enable_thinking", as: SetFlag.self)(thinking, false), "thinking")
    try runtime.check(runtime.symbol("thinking_config_set_thinking_token_budget", as: SetNumber.self)(thinking, 0), "thinking")
    let session = try runtime.sessionConfig(tokens: tokens, template: true)
    defer { runtime.delete("session_config_delete", session) }
    let config = try runtime.make("conversation_config_create")
    defer { runtime.delete("conversation_config_delete", config) }
    try runtime.check(runtime.symbol("conversation_config_set_session_config", as: SetHandle.self)(config, session), "conversation")
    try runtime.check(runtime.symbol("conversation_config_set_thinking_config", as: SetHandle.self)(config, thinking), "conversation")
    var made: Runtime.Handle?
    try runtime.check(runtime.symbol("conversation_create", as: Create.self)(runtime.engine, config, &made), "conversation")
    guard let conversation = made else { throw Problem(message: "The runtime made no conversation.") }
    let options = try runtime.make("conversation_optional_args_create")
    defer { runtime.delete("conversation_optional_args_delete", options) }
    try runtime.check(runtime.symbol("conversation_optional_args_set_max_output_tokens", as: SetNumber.self)(options, tokens), "conversation")
    let picture = image.map { [["type": "image", "blob": $0]] } ?? []
    let message = try JSONSerialization.data(withJSONObject: ["role": "user", "content": picture + [["type": "text", "text": text]]], options: [.sortedKeys])
    let stream = Stream(runtime)
    // Released only once the conversation is gone: the runtime may call back after sending returns.
    let box = Unmanaged.passRetained(stream)
    defer {
      runtime.delete("conversation_delete", conversation)
      box.release()
    }
    try runtime.check(
      runtime.symbol("conversation_send_message_stream", as: Send.self)(
        conversation, String(decoding: message, as: UTF8.self), "{}", options,
        { context, chunk in
          guard let context else { return }
          Unmanaged<Stream>.fromOpaque(context).takeUnretainedValue().take(chunk)
        }, box.toOpaque()), "the question")
    guard let answer = stream.wait() else { throw Problem(message: "Gemma stopped before it answered.") }
    return answer
  }
}

// MARK: Choosing a control

final class Picker {
  /// The ids the model was trained to answer with: A to Z, then a to z without n, which starts "none".
  static let ids = (65...90).map(letter) + (97...122).filter { $0 != 110 }.map(letter)
  private static func letter(_ code: Int) -> String { String(UnicodeScalar(UInt8(code))) }

  let runtime: Runtime
  /// The lists read most recently, so another step on the same screen doesn't read it again. Two:
  /// a list and the same one in another order.
  private var read: [(lines: [String], session: Session)] = []
  init(_ runtime: Runtime) { self.runtime = runtime }

  func pick(_ task: String, from lines: [String]) throws -> (Int?, Double) {
    guard !lines.isEmpty, lines.count <= Self.ids.count else { throw Problem(message: "That's too many controls.") }
    let session: Session
    if let known = read.first(where: { $0.lines == lines }) {
      session = known.session
    } else {
      session = try Session(runtime)
      let list = zip(Self.ids, lines).map { "\($0) \($1)" }.joined(separator: "\n")
      try session.read(
        "<|turn>system\nYou pick the UI element for the next step of a task. Elements of the frontmost screen, one per line as id role \"label\":\n"
          + list + "\nIf no listed element fits the task, answer none.\nReply with only the element id (a single letter), or none.<turn|>\n<|turn>user\n")
      read = [(lines, session)] + read.prefix(1)
    }
    let copy = try Session(copying: session)
    try copy.read(task + "<turn|>\n<|turn>model\n")
    let scores = try copy.score(Array(Self.ids.prefix(lines.count)) + ["none"])
    guard let best = scores.indices.max(by: { scores[$0] < scores[$1] }) else { return (nil, 0) }
    return (best == lines.count ? nil : best, scores[best])
  }
}

// MARK: Running

/// No network, no other programs, no screen, and no writing outside the model's cache and the
/// folders macOS compiles models and GPU programs in.
func shutIn(cache: String) throws {
  typealias Sandbox = @convention(c) (UnsafePointer<CChar>, UInt64, UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>?) -> Int32
  guard !cache.contains("\""), !cache.contains("\\"), let address = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "sandbox_init") else {
    throw Problem(message: "Gemma's sandbox isn't available.")
  }
  let profile = """
    (version 1)
    (allow default)
    (deny network*)
    (deny process-exec*)
    (deny process-fork)
    (deny appleevent-send)
    (deny mach-lookup (global-name "com.apple.windowserver.active") (global-name "com.apple.tccd") (global-name "com.apple.tccd.system"))
    (deny file-write*)
    (allow file-write* (subpath "\(cache)") (subpath "\(NSTemporaryDirectory().realPath)") (subpath "\(cacheFolder)")
      (subpath "\(NSHomeDirectory().realPath)/Library/Caches/coreai-cache") (literal "/dev/null"))
    """
  guard unsafeBitCast(address, to: Sandbox.self)(profile, 0, nil) == 0 else { throw Problem(message: "Gemma's sandbox didn't start.") }
}
extension String {
  /// Without symbolic links, as the sandbox compares paths.
  var realPath: String {
    guard let path = realpath(self, nil) else { return self }
    defer { free(path) }
    return String(cString: path)
  }
}
/// Temporary files go in a folder of the helper's own, where EditR has put a RAM disk while the
/// model loads (GemmaScratch.swift). Without it they'd go to the SSD, so it doesn't run at all.
typealias NameFolder = @convention(c) (UnsafePointer<CChar>) -> Bool
let ownFolder = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "_set_user_dir_suffix").map { unsafeBitCast($0, to: NameFolder.self)("editr-gemma") } ?? false
/// Where macOS keeps compiled GPU programs for this user.
let cacheFolder: String = {
  var buffer = [CChar](repeating: 0, count: Int(PATH_MAX))
  guard confstr(_CS_DARWIN_USER_CACHE_DIR, &buffer, buffer.count) > 0 else { return NSTemporaryDirectory().realPath }
  return String(decoding: buffer.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }, as: UTF8.self).realPath
}()

// Answers go to the real stdout; anything the runtime prints goes nowhere.
let output = FileHandle(fileDescriptor: dup(STDOUT_FILENO))
let nowhere = open("/dev/null", O_WRONLY)
dup2(nowhere, STDOUT_FILENO)
dup2(nowhere, STDERR_FILENO)
func answer(_ reply: Reply) {
  guard let data = try? JSONEncoder().encode(reply) else { return }
  try? output.write(contentsOf: data + Data("\n".utf8))
}
func words(_ error: any Error) -> String { (error as? Problem)?.message ?? "Gemma stopped." }

let arguments = CommandLine.arguments
guard arguments.count == 4 else { exit(64) }
let picker: Picker
do {
  guard ProcessInfo.processInfo.isOperatingSystemAtLeast(.init(majorVersion: 27, minorVersion: 0, patchVersion: 0)) else {
    throw Problem(message: "Gemma needs macOS 27.")
  }
  guard ownFolder else { throw Problem(message: "This version of macOS gave Gemma no temporary folder of its own.") }
  try FileManager.default.createDirectory(atPath: arguments[3], withIntermediateDirectories: true)
  let cache = arguments[3].realPath
  try shutIn(cache: cache)
  picker = Picker(try Runtime(folder: arguments[1].realPath, model: arguments[2].realPath, cache: cache))
  answer(Reply(id: 0))
} catch {
  answer(Reply(id: 0, error: words(error)))
  exit(1)
}
while let line = readLine() {
  guard let request = try? JSONDecoder().decode(Request.self, from: Data(line.utf8)) else { continue }
  autoreleasepool {
    do {
      switch request.op {
      case "pick":
        let (pick, p) = try picker.pick(request.text ?? "", from: request.lines ?? [])
        answer(Reply(id: request.id, pick: pick, p: p))
      case "ask":
        answer(Reply(id: request.id, text: try Conversation.ask(picker.runtime, text: request.text ?? "", image: request.image, tokens: 300)))
      default:
        throw Problem(message: "Unknown request.")
      }
    } catch {
      answer(Reply(id: request.id, error: words(error)))
    }
  }
}
// Skips the runtime's own teardown: macOS takes everything back at once.
_exit(0)
