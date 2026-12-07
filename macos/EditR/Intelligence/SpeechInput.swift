@preconcurrency import AVFoundation
import Foundation

/// Which speech recogniser Live voice and dictation use, from Settings.
enum SpeechEngine: String, CaseIterable, Sendable {
  /// Apple's newer transcriber (SpeechAnalyzer), on this Mac: natural punctuation and capitals,
  /// and quick. The default where it supports the language.
  case analyzer
  /// Apple's older recogniser, on this Mac when the language allows.
  case apple
  /// A Parakeet model already on this Mac, such as the one FluidVoice downloads.
  case parakeet

  static let key = "speechEngine"
  static let folderKey = "parakeetFolder"
  /// The chosen engine: Apple's transcriber unless the owner chose another, falling back to
  /// Apple's older recogniser when the chosen one can't run here.
  static var saved: SpeechEngine {
    let chosen = SpeechEngine(rawValue: UserDefaults.standard.string(forKey: key) ?? "") ?? .analyzer
    switch chosen {
    case .parakeet: return parakeetFolder == nil ? .apple : .parakeet
    case .analyzer: return AppleTranscriber.isAvailable ? .analyzer : .apple
    case .apple: return .apple
    }
  }
  /// The Parakeet model to use: the one chosen in Settings, else the newest on this Mac.
  static var parakeetFolder: URL? {
    if let path = UserDefaults.standard.string(forKey: folderKey) {
      let url = URL(fileURLWithPath: path, isDirectory: true)
      if Parakeet.isModel(url) { return url }
    }
    return Parakeet.installed().first
  }
  /// How the saved engine hears: in stretches of speech, or nil for Apple's older recogniser,
  /// which listens continuously.
  static var pieces: SpeechModel? {
    switch saved {
    case .analyzer: .analyzer
    case .parakeet: parakeetFolder.map(SpeechModel.parakeet)
    case .apple: nil
    }
  }
  var title: String {
    switch self {
    case .analyzer: "Apple’s transcriber (recommended)"
    case .apple: "Apple’s older recogniser"
    case .parakeet: "Parakeet (on this Mac)"
    }
  }
  /// Its short name, for messages.
  var name: String {
    switch self {
    case .analyzer: "Apple’s transcriber"
    case .apple: "Apple’s recogniser"
    case .parakeet: "Parakeet"
    }
  }
}

/// A recogniser that transcribes whole stretches of speech, which the voice detector cuts.
enum SpeechModel: Sendable, Equatable {
  case analyzer
  case parakeet(URL)

  /// Gets it ready, so the first words aren't slow.
  func load() async throws {
    switch self {
    case .analyzer: try await AppleTranscriber.shared.prepare()
    case .parakeet(let folder): try await ParakeetService.shared.load(folder)
    }
  }
  func text(_ samples: [Float]) async throws -> String {
    switch self {
    case .analyzer: try await AppleTranscriber.shared.text(samples)
    case .parakeet(let folder): try await ParakeetService.shared.text(samples, folder: folder)
    }
  }
}

/// Runs the Parakeet model off the main thread, loading it once.
actor ParakeetService {
  static let shared = ParakeetService()
  private var model: Parakeet?
  private var folder: URL?

  func load(_ folder: URL) throws {
    guard model == nil || self.folder != folder else { return }
    model = try Parakeet(folder: folder)
    self.folder = folder
  }
  func text(_ samples: [Float], folder: URL) throws -> String {
    try load(folder)
    return try model?.transcribe(samples) ?? ""
  }
}

/// Notices speech in the microphone: when it starts, what's been said so far, and when it ends.
/// It turns each buffer into 16 kHz mono for Parakeet, keeps a little audio from before speech
/// starts so first words aren't lost, and follows the room's noise so a quiet room and a noisy
/// one both work. While EditR speaks it listens for the owner talking over it (`holding`).
final class VoiceActivity: @unchecked Sendable {
  enum Event: Sendable {
    case level(Float)
    case started
    /// Everything said so far, about once a second, for a running transcript.
    case partial([Float])
    /// A long stretch of speech while the owner keeps talking, cut where they breathe, so each
    /// piece fits one Parakeet pass. The rest follows in later pieces and `ended`.
    case segment([Float])
    /// What was said (since the last piece), once the owner pauses.
    case ended([Float])
  }

  /// Seconds of quiet that end what the owner is saying.
  let pause: Double
  private let send: @Sendable (Event) -> Void
  private let lock = NSLock()
  private var converter: AVAudioConverter?
  private let format = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: Parakeet.sampleRate, channels: 1, interleaved: false)!
  private var floor: Float = 0.15
  private var loudRun = 0
  private var quietSamples = 0
  private var speaking = false
  private var heard: [Float] = []
  private var before: [Float] = []
  private var sincePartial = 0
  private var holdingSince: Date?
  private var listensNow = true
  /// Off while muted: nothing is heard.
  var listening: Bool {
    get {
      lock.lock()
      defer { lock.unlock() }
      return listensNow
    }
    set {
      lock.lock()
      listensNow = newValue
      lock.unlock()
    }
  }

  init(pause: Double = 1.1, send: @escaping @Sendable (Event) -> Void) {
    self.pause = pause
    self.send = send
  }

  /// While EditR speaks: only clearly louder speech counts, after a moment for the room's level
  /// to settle with EditR's voice in it.
  func hold(_ on: Bool) {
    lock.lock()
    // Ending the hold keeps anything the owner has started saying: they may be talking over EditR.
    holdingSince = on ? Date() : nil
    lock.unlock()
  }

  /// One microphone buffer, from the audio thread.
  func process(_ buffer: AVAudioPCMBuffer) {
    guard let samples = convert(buffer), !samples.isEmpty else { return }
    let level = Self.level(samples)
    send(.level(level))
    lock.lock()
    defer { lock.unlock() }
    guard listensNow else {
      speaking = false
      heard = []
      return
    }
    let holding = holdingSince != nil
    let settling = holdingSince.map { Date().timeIntervalSince($0) < 0.6 } ?? false
    let margin: Float = holding ? 0.3 : 0.18
    if !speaking {
      // The room's level follows quiet stretches; while EditR speaks it follows its voice.
      floor += (level - floor) * (settling ? 0.25 : holding ? 0.05 : 0.03)
      before.append(contentsOf: samples)
      if before.count > Int(Parakeet.sampleRate * 0.35) { before.removeFirst(before.count - Int(Parakeet.sampleRate * 0.35)) }
      loudRun = level > max(floor + margin, 0.32) && !settling ? loudRun + 1 : 0
      // About 120 ms of speech starts an utterance.
      if loudRun * samples.count >= Int(Parakeet.sampleRate * 0.12) {
        speaking = true
        heard = before
        before = []
        quietSamples = 0
        sincePartial = 0
        send(.started)
      }
      return
    }
    heard.append(contentsOf: samples)
    sincePartial += samples.count
    quietSamples = level < floor + margin * 0.6 ? quietSamples + samples.count : 0
    if sincePartial >= Int(Parakeet.sampleRate) {
      sincePartial = 0
      send(.partial(heard))
    }
    // Past 13 seconds, the next breath (or 14.5 seconds) cuts a piece off; talking goes on.
    if quietSamples < Int(Parakeet.sampleRate * pause),
      heard.count >= Int(Parakeet.sampleRate * 14.5) || (heard.count >= Int(Parakeet.sampleRate * 13) && level < floor + margin)
    {
      let piece = heard
      heard = []
      sincePartial = 0
      send(.segment(piece))
      return
    }
    // A pause ends it.
    if quietSamples >= Int(Parakeet.sampleRate * pause) {
      speaking = false
      let said = heard
      heard = []
      loudRun = 0
      send(.ended(said))
    }
  }

  /// Ends what the owner is saying now, if anything, as if they had paused.
  func flush() {
    lock.lock()
    let said = speaking ? heard : []
    speaking = false
    heard = []
    loudRun = 0
    lock.unlock()
    if !said.isEmpty { send(.ended(said)) }
  }

  private func convert(_ buffer: AVAudioPCMBuffer) -> [Float]? {
    if converter == nil || converter?.inputFormat != buffer.format {
      converter = AVAudioConverter(from: buffer.format, to: format)
    }
    guard let converter else { return nil }
    let capacity = AVAudioFrameCount(Double(buffer.frameLength) * format.sampleRate / buffer.format.sampleRate) + 32
    guard let out = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: capacity) else { return nil }
    var given = false
    var error: NSError?
    converter.convert(to: out, error: &error) { _, status in
      if given {
        status.pointee = .noDataNow
        return nil
      }
      given = true
      status.pointee = .haveData
      return buffer
    }
    guard error == nil, let data = out.floatChannelData?[0] else { return nil }
    return Array(UnsafeBufferPointer(start: data, count: Int(out.frameLength)))
  }

  /// Loudness from 0 (about −50 dB) to 1 (about −10 dB).
  static func level(_ samples: [Float]) -> Float {
    guard !samples.isEmpty else { return 0 }
    var sum: Float = 0
    for sample in samples { sum += sample * sample }
    let rms = (sum / Float(samples.count)).squareRoot()
    return min(1, max(0, (20 * log10(max(rms, 1e-6)) + 50) / 40))
  }
}

/// Text from speech, kept whole across the recognisers' quirks.
enum SpeechText {
  static func join(_ before: String, _ after: String) -> String {
    let after = after.trimmingCharacters(in: .whitespacesAndNewlines)
    return before.isEmpty ? after : after.isEmpty ? before : before + " " + after
  }
}

/// Apple's recogniser on this Mac starts its transcript over after a short pause, mid-request.
/// This keeps what came before, so a long message isn't cut to its last few seconds.
struct HeardText {
  private var kept = ""
  private var last = ""
  var text: String { SpeechText.join(kept, last) }

  mutating func update(_ new: String) -> String {
    let new = new.trimmingCharacters(in: .whitespacesAndNewlines)
    if Self.startedOver(from: last, to: new) { kept = SpeechText.join(kept, last) }
    last = new
    return text
  }

  /// A revision keeps its start and rarely shrinks much; a fresh transcript does neither.
  static func startedOver(from last: String, to new: String) -> Bool {
    guard !last.isEmpty, !new.isEmpty, new.count < last.count else { return false }
    func firstWord(_ text: String) -> String {
      String(text.lowercased().prefix { $0.isLetter || $0.isNumber || $0 == "'" })
    }
    return firstWord(new) != firstWord(last) || new.count * 2 < last.count
  }
}

/// The transcripts of one stretch of speech, piece by piece and in order, so a long one
/// is held whole however the pieces' work interleaves.
@MainActor final class SpeechPieces {
  private var chain: Task<String, Never>?
  private var generation = 0
  /// Everything transcribed so far.
  private(set) var known = ""
  private(set) var failure: String?

  func reset() {
    generation += 1
    chain = nil
    known = ""
    failure = nil
  }

  /// Adds a piece; the task gives all the text so far, this piece included.
  @discardableResult func add(_ samples: [Float], model: SpeechModel) -> Task<String, Never> {
    let previous = chain
    let current = generation
    let task = Task { @MainActor in
      let before = await previous?.value ?? ""
      var text = ""
      do { text = try await model.text(samples) } catch {
        if current == self.generation { self.failure = error.localizedDescription }
      }
      let all = SpeechText.join(before, text)
      if current == self.generation { self.known = all }
      return all
    }
    chain = task
    return task
  }
}
