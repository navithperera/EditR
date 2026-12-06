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

/// Speech to text for MixR messages. It listens only while switched on, asks macOS for the
/// microphone and speech permissions first, and recognises on this Mac: with Apple's recogniser
/// when the language allows, or a Parakeet model already on the Mac when Settings chooses it.
@MainActor final class Dictation: ObservableObject {
  @Published private(set) var listening = false
  /// What has been heard since listening started.
  @Published private(set) var text = ""
  @Published var issue = ""
  private var engine: AVAudioEngine?
  private var request: SFSpeechAudioBufferRecognitionRequest?
  private var task: SFSpeechRecognitionTask?
  /// Parakeet: what was said before the current pause, and the one being said.
  private var said = ""
  private var utterance = 0
  private var transcribingPartial = false
  private var activity: VoiceActivity?

  /// The recognition request, handed to the audio thread.
  private final class Feed: @unchecked Sendable {
    let request: SFSpeechAudioBufferRecognitionRequest
    init(_ request: SFSpeechAudioBufferRecognitionRequest) { self.request = request }
  }

  func toggle() {
    if listening { stop() } else { Task { await start() } }
  }

  func start() async {
    issue = ""
    if SpeechEngine.saved == .parakeet, let folder = SpeechEngine.parakeetFolder {
      await startParakeet(folder)
      return
    }
    let speech = await SpeechPermission.request()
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
    let request = SFSpeechAudioBufferRecognitionRequest()
    request.shouldReportPartialResults = true
    // Keep speech on this Mac when the language supports it.
    if recognizer.supportsOnDeviceRecognition { request.requiresOnDeviceRecognition = true }
    let engine = AVAudioEngine()
    let input = engine.inputNode
    let feed = Feed(request)
    input.installTap(onBus: 0, bufferSize: 1024, format: input.outputFormat(forBus: 0)) { @Sendable buffer, _ in
      feed.request.append(buffer)
    }
    engine.prepare()
    do { try engine.start() } catch {
      input.removeTap(onBus: 0)
      issue = "The microphone couldn't start: \(error.localizedDescription)"
      return
    }
    self.engine = engine
    self.request = request
    text = ""
    listening = true
    task = recognizer.recognitionTask(with: request) { @Sendable [weak self] result, error in
      let heard = result?.bestTranscription.formattedString
      let done = (result?.isFinal ?? false) || error != nil
      Task { @MainActor in
        guard let self else { return }
        if let heard { self.text = heard }
        if done { self.stop() }
      }
    }
  }

  private func startParakeet(_ folder: URL) async {
    guard await AVCaptureDevice.requestAccess(for: .audio) else {
      issue = "Allow the microphone for EditR in System Settings › Privacy & Security."
      return
    }
    let activity = VoiceActivity(pause: 0.8) { [weak self] event in
      Task { @MainActor in self?.heard(event, folder: folder) }
    }
    let engine = AVAudioEngine()
    let input = engine.inputNode
    input.installTap(onBus: 0, bufferSize: 1024, format: input.outputFormat(forBus: 0)) { @Sendable buffer, _ in
      activity.process(buffer)
    }
    engine.prepare()
    do { try engine.start() } catch {
      input.removeTap(onBus: 0)
      issue = "The microphone couldn't start: \(error.localizedDescription)"
      return
    }
    self.engine = engine
    self.activity = activity
    said = ""
    text = ""
    listening = true
    // Loading takes a few seconds the first time; speech meanwhile is kept and transcribed after.
    Task { try? await ParakeetService.shared.load(folder) }
  }

  private func heard(_ event: VoiceActivity.Event, folder: URL) {
    switch event {
    case .started:
      utterance += 1
    case .partial(let samples):
      guard listening, !transcribingPartial else { return }
      transcribingPartial = true
      let current = utterance
      Task {
        let partial = (try? await ParakeetService.shared.text(samples, folder: folder)) ?? ""
        transcribingPartial = false
        if listening, current == utterance, !partial.isEmpty { text = Self.join(said, partial) }
      }
    case .ended(let samples):
      // Also the words still being said when the owner pressed stop.
      Task {
        do {
          let done = try await ParakeetService.shared.text(samples, folder: folder)
          said = Self.join(said, done)
          text = said
        } catch {
          issue = "Parakeet couldn't transcribe: \(error.localizedDescription)"
        }
      }
    case .level: break
    }
  }

  static func join(_ before: String, _ after: String) -> String {
    let after = after.trimmingCharacters(in: .whitespacesAndNewlines)
    return before.isEmpty ? after : after.isEmpty ? before : before + " " + after
  }

  func stop() {
    guard listening else { return }
    engine?.stop()
    engine?.inputNode.removeTap(onBus: 0)
    activity?.flush()
    activity = nil
    request?.endAudio()
    task?.finish()
    engine = nil
    request = nil
    task = nil
    listening = false
  }
}
