@preconcurrency import AVFoundation
@preconcurrency import Speech

/// Asks macOS for speech recognition. macOS answers on a background queue, so the callback
/// must not be tied to the main actor: a closure made on the main actor traps there.
enum SpeechPermission {
  nonisolated static func request() async -> SFSpeechRecognizerAuthorizationStatus {
    await withCheckedContinuation { (done: CheckedContinuation<SFSpeechRecognizerAuthorizationStatus, Never>) in
      SFSpeechRecognizer.requestAuthorization { @Sendable status in done.resume(returning: status) }
    }
  }
}

/// Speech to text for MixR messages. It listens until switched off and keeps everything said,
/// however long and however many pauses. It asks macOS for the microphone and speech permissions
/// first, and recognises on this Mac: with Apple's transcriber, its older recogniser, or a
/// Parakeet model already on the Mac, as Settings chooses.
@MainActor final class Dictation: ObservableObject {
  @Published private(set) var listening = false
  /// What has been heard since listening started.
  @Published private(set) var text = ""
  /// The microphone's level while listening, for the meter in the dictation button. It lives
  /// apart so only the meter redraws as it changes, not everything that watches dictation.
  let meter = LevelMeter()
  @Published var issue = ""
  private var engine: AVAudioEngine?
  private let feed = Feed()

  // Apple's recogniser: each request ends after a pause or about a minute, so finished ones
  // are kept in `said` and a new request carries on.
  private var recognizer: SFSpeechRecognizer?
  private var request: SFSpeechAudioBufferRecognitionRequest?
  private var task: SFSpeechRecognitionTask?
  private var heard = HeardText()
  private var said = ""

  // Apple's transcriber or Parakeet, a stretch of speech at a time.
  private var activity: VoiceActivity?
  private let pieces = SpeechPieces()
  private var transcribingPartial = false
  private var utterance = 0

  /// The recognition request, shared with the audio thread.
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

  func toggle() {
    if listening { stop() } else { Task { await start() } }
  }

  func start() async {
    issue = ""
    // Apple's recognisers need the speech permission; Parakeet doesn't.
    if SpeechEngine.saved != .parakeet {
      guard await SpeechPermission.request() == .authorized else {
        issue = "Allow speech recognition for EditR in System Settings › Privacy & Security."
        return
      }
    }
    if let model = SpeechEngine.pieces {
      await startPieces(model)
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
    let feed = feed
    guard startMicrophone({ buffer in feed.append(buffer) }) else { return }
    self.recognizer = recognizer
    said = ""
    text = ""
    listening = true
    nextRequest()
  }

  /// Starts the microphone, handing each buffer to `take` on the audio thread.
  private func startMicrophone(_ take: @escaping @Sendable (AVAudioPCMBuffer) -> Void) -> Bool {
    let engine = AVAudioEngine()
    let input = engine.inputNode
    let meter = Meter()
    input.installTap(onBus: 0, bufferSize: 1024, format: input.outputFormat(forBus: 0)) { @Sendable [weak self] buffer, _ in
      take(buffer)
      // Every other buffer is plenty for a meter, and keeps the main thread quiet.
      guard meter.due(), let data = buffer.floatChannelData?[0] else { return }
      let level = VoiceActivity.level(Array(UnsafeBufferPointer(start: data, count: Int(buffer.frameLength))))
      Task { @MainActor in if let self, self.listening { self.meter.level = level } }
    }
    engine.prepare()
    do { try engine.start() } catch {
      input.removeTap(onBus: 0)
      issue = "The microphone couldn't start: \(error.localizedDescription)"
      return false
    }
    self.engine = engine
    return true
  }

  // MARK: Apple's recogniser

  private func nextRequest() {
    guard listening, let recognizer else { return }
    let request = SFSpeechAudioBufferRecognitionRequest()
    request.shouldReportPartialResults = true
    request.addsPunctuation = true
    // Keep speech on this Mac when the language supports it.
    if recognizer.supportsOnDeviceRecognition { request.requiresOnDeviceRecognition = true }
    heard = HeardText()
    self.request = request
    feed.set(request)
    task = recognizer.recognitionTask(with: request) { @Sendable [weak self] result, error in
      let words = result?.bestTranscription.formattedString
      let done = (result?.isFinal ?? false) || error != nil
      Task { @MainActor in self?.recognized(words, done: done, from: request) }
    }
  }

  private func recognized(_ words: String?, done: Bool, from source: SFSpeechAudioBufferRecognitionRequest) {
    guard source === request else { return }
    if let words { text = SpeechText.join(said, heard.update(words)) }
    guard done else { return }
    // This request is over; keep what it heard and carry on listening.
    said = SpeechText.join(said, heard.text)
    text = said
    task = nil
    request = nil
    feed.set(nil)
    nextRequest()
  }

  // MARK: Apple's transcriber or Parakeet

  private func startPieces(_ model: SpeechModel) async {
    guard await AVCaptureDevice.requestAccess(for: .audio) else {
      issue = "Allow the microphone for EditR in System Settings › Privacy & Security."
      return
    }
    let activity = VoiceActivity(pause: 0.8) { [weak self] event in
      Task { @MainActor in self?.heard(event, model: model) }
    }
    activity.gate = VoiceActivity.Gate.usual.adjusted()
    guard startMicrophone({ buffer in activity.process(buffer) }) else { return }
    self.activity = activity
    pieces.reset()
    text = ""
    listening = true
    // Loading takes a few seconds the first time; speech meanwhile is kept and transcribed after.
    Task { try? await model.load() }
  }

  private func heard(_ event: VoiceActivity.Event, model: SpeechModel) {
    switch event {
    case .started:
      utterance += 1
    case .partial(let samples):
      guard listening, !transcribingPartial else { return }
      transcribingPartial = true
      let current = utterance
      Task {
        let partial = (try? await model.text(samples)) ?? ""
        transcribingPartial = false
        if listening, current == utterance, !partial.isEmpty { text = SpeechText.join(pieces.known, partial) }
      }
    case .segment(let samples), .ended(let samples):
      // Also the words still being said when the owner pressed stop.
      let all = pieces.add(samples, model: model)
      Task {
        text = await all.value
        if let failure = pieces.failure { issue = "\(SpeechEngine.saved.name) couldn't transcribe: \(failure)" }
      }
    case .level, .dropped: break
    }
  }

  func finalWords() async -> String {
    await Task.yield()
    let final = await pieces.finalText()
    return (final ?? text).trimmingCharacters(in: .whitespacesAndNewlines)
  }

  // MARK: Ending

  func stop() {
    guard listening else { return }
    engine?.stop()
    engine?.inputNode.removeTap(onBus: 0)
    engine = nil
    activity?.flush()
    activity = nil
    feed.set(nil)
    // Apple's last words: what's been heard is already in `text`.
    task?.cancel()
    request?.endAudio()
    task = nil
    request = nil
    recognizer = nil
    listening = false
    meter.level = 0
  }

  /// Counts buffers on the audio thread, so the meter updates on every other one.
  private final class Meter: @unchecked Sendable {
    private let lock = NSLock()
    private var count = 0
    func due() -> Bool {
      lock.lock()
      defer { lock.unlock() }
      count += 1
      return count % 2 == 0
    }
  }
}

/// A microphone level, 0 to 1, published on its own for a meter.
@MainActor final class LevelMeter: ObservableObject {
  @Published var level: Float = 0
}
