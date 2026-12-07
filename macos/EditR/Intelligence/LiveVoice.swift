@preconcurrency import AVFoundation
@preconcurrency import Speech

/// What Live voice does with replies, from Settings.
enum LiveReplies: String, CaseIterable, Sendable {
  /// Read aloud and shown in the bubble at the top of the screen.
  case both
  /// Read aloud only.
  case aloud
  /// Shown in the bubble at the top of the screen only, silently, so EditR can stay behind other windows.
  case bubble

  static let key = "liveReplies"
  static var saved: LiveReplies {
    if let raw = UserDefaults.standard.string(forKey: key), let replies = LiveReplies(rawValue: raw) { return replies }
    // Before this setting, a switch only turned reading aloud off.
    return UserDefaults.standard.object(forKey: "liveReadsReplies") as? Bool == false ? .bubble : .both
  }
  var title: String {
    switch self {
    case .both: "Read aloud and show in the bubble"
    case .aloud: "Read aloud"
    case .bubble: "Show in the bubble, silently"
    }
  }
}

/// Live voice for a chat: EditR listens until the owner ends it, sends each thing they say
/// when they pause, and reads replies aloud or shows them in the bubble at the top of the screen. While Computer Use
/// runs, what they say reaches the working AI mid-task (see `UsRSession.hear`), and "stop",
/// "pause" and "continue" act at once. Speech is recognised on this Mac, by Apple's recogniser
/// or a Parakeet model already on the Mac. Talking over EditR stops it reading (`interrupts`).
@MainActor final class LiveVoice: NSObject, ObservableObject {
  static let shared = LiveVoice()

  @Published private(set) var on = false
  /// What the owner is saying now, before they pause.
  @Published private(set) var heard = ""
  /// The microphone's level, 0 to 1, for the meter.
  @Published private(set) var level: Float = 0
  @Published private(set) var speaking = false
  /// The Parakeet model is loading, the first time after EditR opens.
  @Published private(set) var loading = false
  /// The latest reply, for the top bubble.
  @Published private(set) var lastReply: (sender: String, text: String)?
  @Published private(set) var engineInUse = SpeechEngine.apple
  /// Listening paused by the owner; Live stays on.
  @Published var muted = false {
    didSet {
      activity?.listening = !muted
      if engineInUse == .apple {
        if muted { restartRequest(listen: false) } else if on { restartRequest(listen: true) }
      }
      if muted { heard = "" }
    }
  }
  @Published var issue = ""
  /// The chat Live sends to and speaks for.
  private(set) weak var room: WavRRoom?

  /// Seconds of quiet that end what the owner is saying.
  static let pause: Double = 1.1
  /// Settings: replies are read aloud.
  static var readsReplies: Bool { LiveReplies.saved != .bubble }
  /// Settings: talking over a reply stops it, and stops the AI writing.
  static var interrupts: Bool { UserDefaults.standard.object(forKey: "liveInterrupts") as? Bool ?? true }

  private var engine: AVAudioEngine?
  private var recognizer: SFSpeechRecognizer?
  private var request: SFSpeechAudioBufferRecognitionRequest?
  private var task: SFSpeechRecognitionTask?
  private var quiet: Task<Void, Never>?
  private let feed = Feed()
  private var activity: VoiceActivity?
  private var parakeet: URL?
  private let voice = AVSpeechSynthesizer()
  private var spoken: [String] = []
  /// Counts what the owner says, so a late transcript of an earlier one is ignored.
  private var utterance = 0
  private var ignoring = false
  private var transcribingPartial = false
  /// Apple's transcript of the current request, kept whole when it starts over after a pause.
  private var appleHeard = HeardText()
  /// Parakeet's transcript of what the owner is saying, piece by piece.
  private let pieces = SpeechPieces()

  /// The recognition request, shared with the audio thread.
  private final class Feed: @unchecked Sendable {
    private let lock = NSLock()
    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var activity: VoiceActivity?
    func set(_ request: SFSpeechAudioBufferRecognitionRequest?) {
      lock.lock()
      self.request = request
      lock.unlock()
    }
    func set(activity: VoiceActivity?) {
      lock.lock()
      self.activity = activity
      lock.unlock()
    }
    func append(_ buffer: AVAudioPCMBuffer) {
      lock.lock()
      let request = request
      let activity = activity
      lock.unlock()
      request?.append(buffer)
      activity?.process(buffer)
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
    let chosen = SpeechEngine.saved
    if chosen == .apple {
      guard await SpeechPermission.request() == .authorized else {
        issue = "Allow speech recognition for EditR in System Settings › Privacy & Security."
        return
      }
    }
    guard await AVCaptureDevice.requestAccess(for: .audio) else {
      issue = "Allow the microphone for EditR in System Settings › Privacy & Security."
      return
    }
    var recognizer: SFSpeechRecognizer?
    if chosen == .apple {
      guard let apple = SFSpeechRecognizer(), apple.isAvailable else {
        issue = "Speech recognition isn't available for your language right now."
        return
      }
      recognizer = apple
    }
    let activity = VoiceActivity(pause: Self.pause) { event in
      Task { @MainActor in LiveVoice.shared.voiceEvent(event) }
    }
    let engine = AVAudioEngine()
    let input = engine.inputNode
    let feed = feed
    feed.set(activity: activity)
    input.installTap(onBus: 0, bufferSize: 1024, format: input.outputFormat(forBus: 0)) { @Sendable buffer, _ in
      feed.append(buffer)
    }
    engine.prepare()
    do { try engine.start() } catch {
      input.removeTap(onBus: 0)
      feed.set(activity: nil)
      issue = "The microphone couldn't start: \(error.localizedDescription)"
      return
    }
    self.engine = engine
    self.recognizer = recognizer
    self.activity = activity
    self.room = room
    engineInUse = chosen
    parakeet = chosen == .parakeet ? SpeechEngine.parakeetFolder : nil
    lastReply = nil
    on = true
    muted = false
    UsRSession.shared.onUnheard = { [weak room] words in room?.say(words, spoken: true) }
    if chosen == .apple { restartRequest(listen: true) }
    if let folder = parakeet { loadParakeet(folder) }
    LiveBubble.shared.watch()
  }

  func stop() {
    guard on else { return }
    defer { HandsFree.shared.liveEnded() }
    quiet?.cancel()
    restartRequest(listen: false)
    engine?.stop()
    engine?.inputNode.removeTap(onBus: 0)
    engine = nil
    feed.set(activity: nil)
    activity = nil
    voice.stopSpeaking(at: .immediate)
    spoken = []
    speaking = false
    loading = false
    on = false
    heard = ""
    level = 0
    room = nil
    LiveBubble.shared.watch()
  }

  /// The first time takes a few seconds; later ones are instant.
  private func loadParakeet(_ folder: URL) {
    loading = true
    Task {
      do { try await ParakeetService.shared.load(folder) } catch {
        issue = "Parakeet couldn't load: \(error.localizedDescription)"
      }
      loading = false
    }
  }

  // MARK: Listening

  private func voiceEvent(_ event: VoiceActivity.Event) {
    guard on else { return }
    switch event {
    case .level(let heardLevel):
      level = muted || (speaking && !Self.interrupts) ? 0 : heardLevel
    case .started:
      utterance += 1
      ignoring = false
      pieces.reset()
      guard speaking else { return }
      // The owner is talking over EditR.
      if Self.interrupts { interruptSpeaking() } else { ignoring = true }
    case .partial(let samples):
      guard engineInUse == .parakeet, !ignoring, !transcribingPartial, let folder = parakeet else { return }
      transcribingPartial = true
      let current = utterance
      Task {
        let text = (try? await ParakeetService.shared.text(samples, folder: folder)) ?? ""
        transcribingPartial = false
        if current == utterance, on, !text.isEmpty { heard = SpeechText.join(pieces.known, text) }
      }
    case .segment(let samples):
      // A long talk: this piece is kept, and the rest follows.
      guard engineInUse == .parakeet, !ignoring, let folder = parakeet else { return }
      pieces.add(samples, folder: folder)
    case .ended(let samples):
      guard engineInUse == .parakeet, !ignoring, let folder = parakeet else { return }
      let current = utterance
      let all = pieces.add(samples, folder: folder)
      Task {
        let text = await all.value
        if let failure = pieces.failure, current == utterance { issue = "Parakeet couldn't transcribe: \(failure)" }
        guard on else { return }
        if current == utterance { heard = "" }
        if !text.isEmpty { route(text) }
      }
    }
  }

  /// Apple's recogniser: ends the current recognition and, when listening, starts a fresh one for
  /// the next thing the owner says. Each utterance gets its own request, so none runs into the
  /// time limit.
  private func restartRequest(listen: Bool) {
    task?.cancel()
    request?.endAudio()
    feed.set(nil)
    task = nil
    request = nil
    appleHeard = HeardText()
    if engineInUse == .apple { heard = "" }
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
    if let text { heard = appleHeard.update(text) }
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

  /// An answer to a Computer Use approval, when what was said is only that.
  static func approvalAnswer(_ said: String, canAllowForChat: Bool) -> UsRSession.Answer? {
    let words = said.lowercased().filter { $0.isLetter || $0 == " " }.split(separator: " ").joined(separator: " ")
    switch words {
    case "allow", "yes", "yes please", "yeah", "yep", "ok", "okay", "sure", "allow it", "allow once", "allow this", "do it",
      "go ahead", "approve", "yes allow":
      return .once
    case "allow in this chat", "allow for this chat", "always", "always allow", "allow always", "allow all", "yes always":
      return canAllowForChat ? .chat : .once
    case "deny", "no", "nope", "dont", "don't", "deny it", "no thanks", "cancel", "dont do it", "don't do it":
      return .deny
    default: return nil
    }
  }

  private func route(_ said: String) {
    let usr = UsRSession.shared
    // An approval is waiting: "allow" or "deny" answers it, hands-free.
    if let pending = usr.pending {
      let forChat: Bool
      if case .confirm = pending.kind { forChat = false } else { forChat = true }
      if let answer = Self.approvalAnswer(said, canAllowForChat: forChat) {
        usr.respond(answer)
        return
      }
    }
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

  /// Reads a reply aloud, shortened for listening, and shows it in the bubble at the top of the screen.
  func replied(_ room: WavRRoom, sender: String, message: String, named: Bool) {
    guard on, self.room === room else { return }
    let text = Self.forSpeech(message)
    guard !text.isEmpty else { return }
    lastReply = (sender, message)
    guard Self.readsReplies else { return }
    say(named ? "\(sender): \(text)" : text)
  }

  private func say(_ text: String) {
    spoken.append(text)
    speaking = true
    // Apple's recogniser stops while EditR speaks; the voice detector keeps listening, harder,
    // for the owner talking over it.
    restartRequest(listen: false)
    activity?.hold(true)
    voice.speak(AVSpeechUtterance(string: text))
  }

  /// Stops reading aloud: the top bubble's button, or the owner talking over EditR.
  func interruptSpeaking() {
    guard speaking else { return }
    spoken = []
    voice.stopSpeaking(at: .immediate)
  }

  fileprivate func finishedSpeaking() {
    spoken.removeFirst(min(1, spoken.count))
    guard spoken.isEmpty else { return }
    speaking = false
    activity?.hold(false)
    // A moment for the room to go quiet before listening again.
    Task {
      try? await Task.sleep(for: .milliseconds(250))
      if !speaking { restartRequest(listen: true) }
    }
  }
  fileprivate func cancelledSpeaking() {
    spoken = []
    speaking = false
    activity?.hold(false)
    restartRequest(listen: true)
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

extension LiveVoice: AVSpeechSynthesizerDelegate {
  // macOS may call these on any thread, so they hop to the main actor themselves.
  nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
    Task { @MainActor in LiveVoice.shared.finishedSpeaking() }
  }
  nonisolated func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didCancel utterance: AVSpeechUtterance) {
    Task { @MainActor in LiveVoice.shared.cancelledSpeaking() }
  }
}
