@preconcurrency import AVFoundation
@preconcurrency import Speech

/// Live voice for a chat: EditR listens until the owner ends it, sends each thing they say
/// when they pause, and reads replies aloud. While Computer Use runs, what they say reaches the
/// working AI mid-task (see `UsRSession.hear`), and "stop", "pause" and "continue" act at once.
/// Speech is recognised on this Mac when the language allows, and the microphone is ignored
/// while EditR speaks, so it doesn't hear itself.
@MainActor final class LiveVoice: NSObject, ObservableObject {
  static let shared = LiveVoice()

  @Published private(set) var on = false
  /// What the owner is saying now, before they pause.
  @Published private(set) var heard = ""
  /// The microphone's level, 0 to 1, for the meter.
  @Published private(set) var level: Float = 0
  @Published private(set) var speaking = false
  /// Listening paused by the owner; Live stays on.
  @Published var muted = false {
    didSet { if muted { restartRequest(listen: false) } else if on { restartRequest(listen: true) } }
  }
  @Published var issue = ""
  /// The chat Live sends to and speaks for.
  private(set) weak var room: WavRRoom?

  /// Seconds of quiet that end what the owner is saying.
  static let pause: Double = 1.1
  /// Settings: read replies aloud.
  static var readsReplies: Bool { UserDefaults.standard.object(forKey: "liveReadsReplies") as? Bool ?? true }

  private var engine: AVAudioEngine?
  private var recognizer: SFSpeechRecognizer?
  private var request: SFSpeechAudioBufferRecognitionRequest?
  private var task: SFSpeechRecognitionTask?
  private var quiet: Task<Void, Never>?
  private let feed = Feed()
  private let voice = AVSpeechSynthesizer()
  private var spoken: [String] = []

  /// The recognition request and level, shared with the audio thread.
  private final class Feed: @unchecked Sendable {
    private let lock = NSLock()
    private var request: SFSpeechAudioBufferRecognitionRequest?
    func set(_ request: SFSpeechAudioBufferRecognitionRequest?) {
      lock.lock()
      self.request = request
      lock.unlock()
    }
    func append(_ buffer: AVAudioPCMBuffer) {
      lock.lock()
      let request = request
      lock.unlock()
      request?.append(buffer)
    }
  }

  override init() {
    super.init()
    voice.delegate = self
  }

  func toggle(_ room: WavRRoom) {
    if on, self.room === room { stop() } else { Task { await start(room) } }
  }

  func start(_ room: WavRRoom) async {
    stop()
    issue = ""
    let speech = await withCheckedContinuation { (done: CheckedContinuation<SFSpeechRecognizerAuthorizationStatus, Never>) in
      SFSpeechRecognizer.requestAuthorization { done.resume(returning: $0) }
    }
    guard speech == .authorized else {
      issue = "Allow speech recognition for EditR in System Settings › Privacy & Security."
      return
    }
    guard await AVCaptureDevice.requestAccess(for: .audio) else {
      issue = "Allow the microphone for EditR in System Settings › Privacy & Security."
      return
    }
    guard let recognizer = SFSpeechRecognizer(), recognizer.isAvailable else {
      issue = "Speech recognition isn't available for your language right now."
      return
    }
    let engine = AVAudioEngine()
    let input = engine.inputNode
    let feed = feed
    input.installTap(onBus: 0, bufferSize: 1024, format: input.outputFormat(forBus: 0)) { @Sendable buffer, _ in
      feed.append(buffer)
      let level = Self.level(of: buffer)
      Task { @MainActor in LiveVoice.shared.show(level: level) }
    }
    engine.prepare()
    do { try engine.start() } catch {
      input.removeTap(onBus: 0)
      issue = "The microphone couldn't start: \(error.localizedDescription)"
      return
    }
    self.engine = engine
    self.recognizer = recognizer
    self.room = room
    on = true
    muted = false
    UsRSession.shared.onUnheard = { [weak room] words in room?.say(words) }
    restartRequest(listen: true)
  }

  func stop() {
    guard on else { return }
    quiet?.cancel()
    restartRequest(listen: false)
    engine?.stop()
    engine?.inputNode.removeTap(onBus: 0)
    engine = nil
    voice.stopSpeaking(at: .immediate)
    spoken = []
    on = false
    heard = ""
    level = 0
    room = nil
  }

  // MARK: Listening

  /// Ends the current recognition and, when listening, starts a fresh one for the next thing
  /// the owner says. Each utterance gets its own request, so none runs into the time limit.
  private func restartRequest(listen: Bool) {
    task?.cancel()
    request?.endAudio()
    feed.set(nil)
    task = nil
    request = nil
    heard = ""
    guard listen, on, !muted, !speaking, let recognizer else { return }
    let request = SFSpeechAudioBufferRecognitionRequest()
    request.shouldReportPartialResults = true
    if recognizer.supportsOnDeviceRecognition { request.requiresOnDeviceRecognition = true }
    request.addsPunctuation = true
    self.request = request
    feed.set(request)
    task = recognizer.recognitionTask(with: request) { @Sendable result, error in
      let text = result?.bestTranscription.formattedString
      let final = result?.isFinal ?? false
      let failed = error != nil
      Task { @MainActor in LiveVoice.shared.recognized(text, final: final, failed: failed, from: request) }
    }
  }

  private func recognized(_ text: String?, final: Bool, failed: Bool, from source: SFSpeechAudioBufferRecognitionRequest) {
    guard source === request else { return }
    if let text { heard = text }
    quiet?.cancel()
    if final || failed {
      finish()
      return
    }
    // The owner paused: what they said is done.
    quiet = Task {
      try? await Task.sleep(for: .seconds(Self.pause))
      guard !Task.isCancelled else { return }
      finish()
    }
  }

  private func finish() {
    let said = heard.trimmingCharacters(in: .whitespacesAndNewlines)
    restartRequest(listen: true)
    guard !said.isEmpty else { return }
    route(said)
  }

  private func show(level heardLevel: Float) {
    guard on else { return }
    level = speaking || muted ? 0 : heardLevel
  }
  nonisolated private static func level(of buffer: AVAudioPCMBuffer) -> Float {
    guard let samples = buffer.floatChannelData?[0], buffer.frameLength > 0 else { return 0 }
    var sum: Float = 0
    for index in 0..<Int(buffer.frameLength) { sum += samples[index] * samples[index] }
    let rms = (sum / Float(buffer.frameLength)).squareRoot()
    return min(1, max(0, (20 * log10(max(rms, 1e-6)) + 50) / 40))
  }

  // MARK: What the owner said

  /// A spoken command for Computer Use, when what was said is only that.
  enum Command: Equatable { case stop, pause, resume }
  static func command(_ said: String, busy: Bool, paused: Bool) -> Command? {
    guard busy else { return nil }
    let words = said.lowercased().filter { $0.isLetter || $0 == " " }.split(separator: " ").joined(separator: " ")
    switch words {
    case "stop", "stop it", "stop now", "stop computer use", "cancel", "stop stop": return .stop
    case "pause", "wait", "hold on", "pause it", "hang on": return .pause
    case "continue", "resume", "go on", "keep going", "carry on", "go ahead": return paused ? .resume : nil
    default: return nil
    }
  }

  private func route(_ said: String) {
    let usr = UsRSession.shared
    switch Self.command(said, busy: usr.isBusy, paused: usr.paused) {
    case .stop?:
      usr.stop("You said stop.")
      say("Stopped.")
    case .pause?:
      usr.pause()
      say("Paused. Say continue when you're ready.")
    case .resume?:
      usr.resume()
    case nil:
      room?.sayLive(said)
    }
  }

  // MARK: Speaking

  /// Reads a reply aloud, shortened for listening.
  func replied(_ room: WavRRoom, sender: String, message: String, named: Bool) {
    guard on, self.room === room, Self.readsReplies else { return }
    let text = Self.forSpeech(message)
    guard !text.isEmpty else { return }
    say(named ? "\(sender): \(text)" : text)
  }

  private func say(_ text: String) {
    spoken.append(text)
    speaking = true
    restartRequest(listen: false)
    voice.speak(AVSpeechUtterance(string: text))
  }

  /// A reply as something to listen to: no code, links or Markdown, and only the first few
  /// sentences when it's long, since the rest is in the chat.
  static func forSpeech(_ message: String, limit: Int = 320) -> String {
    var text = message
    // Code blocks are read as "code", not symbol by symbol.
    while let open = text.range(of: "```") {
      let rest = text[open.upperBound...]
      let close = rest.range(of: "```")
      text.replaceSubrange(open.lowerBound..<(close?.upperBound ?? text.endIndex), with: " (code in the chat) ")
    }
    text = text.replacingOccurrences(of: #"\[([^\]]+)\]\([^)]+\)"#, with: "$1", options: .regularExpression)
    text = text.replacingOccurrences(of: #"https?://\S+"#, with: "a link", options: .regularExpression)
    text = text.replacingOccurrences(of: #"[*_`#>|]+"#, with: "", options: .regularExpression)
    text = text.replacingOccurrences(of: #"\s+"#, with: " ", options: .regularExpression).trimmingCharacters(in: .whitespaces)
    guard text.count > limit else { return text }
    var cut = ""
    text.enumerateSubstrings(in: text.startIndex..., options: .bySentences) { sentence, _, _, stop in
      guard let sentence else { return }
      if cut.count + sentence.count > limit, !cut.isEmpty {
        stop = true
        return
      }
      cut += sentence
    }
    if cut.count > limit { cut = String(cut.prefix(limit)) + "…" }
    return cut.trimmingCharacters(in: .whitespaces) + " The rest is in the chat."
  }
}

extension LiveVoice: @preconcurrency AVSpeechSynthesizerDelegate {
  func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
    spoken.removeFirst(min(1, spoken.count))
    guard spoken.isEmpty else { return }
    speaking = false
    // A moment for the room to go quiet before listening again.
    Task {
      try? await Task.sleep(for: .milliseconds(250))
      if !speaking { restartRequest(listen: true) }
    }
  }
  func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
    spoken = []
    speaking = false
    restartRequest(listen: true)
  }
}
