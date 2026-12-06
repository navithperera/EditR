@preconcurrency import AVFoundation
import Foundation

/// Which speech recogniser Live voice and dictation use, from Settings.
enum SpeechEngine: String, CaseIterable, Sendable {
  /// Apple's speech recognition, on this Mac when the language allows.
  case apple
  /// A Parakeet model already on this Mac, such as the one FluidVoice downloads.
  case parakeet

  static let key = "speechEngine"
  static let folderKey = "parakeetFolder"
  /// The chosen engine, falling back to Apple's when no Parakeet model is on this Mac.
  static var saved: SpeechEngine {
    let chosen = SpeechEngine(rawValue: UserDefaults.standard.string(forKey: key) ?? "") ?? .apple
    return chosen == .parakeet && parakeetFolder == nil ? .apple : chosen
  }
  /// The Parakeet model to use: the one chosen in Settings, else the newest on this Mac.
  static var parakeetFolder: URL? {
    if let path = UserDefaults.standard.string(forKey: folderKey) {
      let url = URL(fileURLWithPath: path, isDirectory: true)
      if Parakeet.isModel(url) { return url }
    }
    return Parakeet.installed().first
  }
  var title: String {
    switch self {
    case .apple: "Apple speech recognition"
    case .parakeet: "Parakeet (on this Mac)"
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
    /// What was said, once the owner pauses.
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
    // A pause, or 30 seconds without one, ends it.
    if quietSamples >= Int(Parakeet.sampleRate * pause) || heard.count >= Int(Parakeet.sampleRate * 30) {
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
