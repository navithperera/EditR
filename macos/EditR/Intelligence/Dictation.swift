@preconcurrency import AVFoundation
@preconcurrency import Speech

/// Speech to text for MixR messages. It listens only while switched on, asks macOS for the
/// microphone and speech permissions first, and recognises on this Mac when the language allows.
@MainActor final class Dictation: ObservableObject {
  @Published private(set) var listening = false
  /// What has been heard since listening started.
  @Published private(set) var text = ""
  @Published var issue = ""
  private var engine: AVAudioEngine?
  private var request: SFSpeechAudioBufferRecognitionRequest?
  private var task: SFSpeechRecognitionTask?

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

  func stop() {
    guard listening else { return }
    engine?.stop()
    engine?.inputNode.removeTap(onBus: 0)
    request?.endAudio()
    task?.finish()
    engine = nil
    request = nil
    task = nil
    listening = false
  }
}
