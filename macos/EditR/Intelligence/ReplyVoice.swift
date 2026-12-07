@preconcurrency import AVFoundation
import AppKit

/// The voice Live reads replies in: an Apple voice, the most natural installed one unless the
/// owner chose another, or a speech model served on this Mac (such as Kokoro) through an
/// OpenAI-style `/v1/audio/speech` endpoint.
enum ReplyVoice {
  enum Engine: String, CaseIterable, Sendable {
    case apple, server
    var title: String {
      switch self {
      case .apple: "An Apple voice"
      case .server: "A speech model on this Mac"
      }
    }
  }

  static let engineKey = "replyVoiceEngine"
  static let voiceKey = "replyVoice"
  static let rateKey = "replyVoiceRate"
  static let serverKey = "replyVoiceServer"
  static let serverModelKey = "replyVoiceServerModel"
  static let serverVoiceKey = "replyVoiceServerVoice"
  /// Kokoro-FastAPI's defaults; mlx-audio and Ollama serve the same endpoint elsewhere.
  static let defaultServer = "http://127.0.0.1:8880/v1"
  static let defaultServerModel = "kokoro"
  static let defaultServerVoice = "af_heart"

  static var engine: Engine { Engine(rawValue: UserDefaults.standard.string(forKey: engineKey) ?? "") ?? .apple }
  /// How fast it speaks, from 0.8 (slower) to 1.3 (faster) times the usual pace.
  static var rate: Double {
    let saved = UserDefaults.standard.double(forKey: rateKey)
    return saved == 0 ? 1 : min(max(saved, 0.8), 1.3)
  }

  // MARK: Apple voices

  /// The Apple voices for the owner's language, most natural first: Personal Voice, Premium,
  /// Enhanced, then the compact ones.
  static func voices(language: String = Locale.preferredLanguages.first ?? "en-US") -> [AVSpeechSynthesisVoice] {
    let prefix = String(language.prefix(2))
    return AVSpeechSynthesisVoice.speechVoices()
      .filter { $0.language.hasPrefix(prefix) && !$0.voiceTraits.contains(.isNoveltyVoice) }
      .sorted {
        (rank($0), $0.language == language ? 0 : 1, $0.name) < (rank($1), $1.language == language ? 0 : 1, $1.name)
      }
  }
  /// Lower is more natural.
  static func rank(_ voice: AVSpeechSynthesisVoice) -> Int {
    if voice.voiceTraits.contains(.isPersonalVoice) { return 0 }
    switch voice.quality {
    case .premium: return 1
    case .enhanced: return 2
    default: return 3
    }
  }
  /// The chosen voice, else the most natural one installed.
  static var appleVoice: AVSpeechSynthesisVoice? {
    if let id = UserDefaults.standard.string(forKey: voiceKey), !id.isEmpty, let voice = AVSpeechSynthesisVoice(identifier: id) {
      return voice
    }
    return voices().first
  }
  /// Whether only the compact, robotic-sounding voices are installed.
  static var onlyCompact: Bool { voices().allSatisfy { rank($0) == 3 } }
  static func label(_ voice: AVSpeechSynthesisVoice) -> String {
    let kind =
      switch rank(voice) {
      case 0: "Personal Voice"
      case 1: "Premium"
      case 2: "Enhanced"
      default: "Compact"
      }
    let region = Locale.current.localizedString(forIdentifier: voice.language) ?? voice.language
    return "\(voice.name) (\(kind), \(region))"
  }
  static func utterance(_ text: String) -> AVSpeechUtterance {
    let utterance = AVSpeechUtterance(string: text)
    utterance.voice = appleVoice
    utterance.rate = Float(Double(AVSpeechUtteranceDefaultSpeechRate) * rate)
    utterance.prefersAssistiveTechnologySettings = false
    return utterance
  }
  /// Asks macOS to let EditR speak in the owner's Personal Voice. macOS answers on a background
  /// queue, so the callback isn't tied to the main actor.
  nonisolated static func allowPersonalVoice() async {
    await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
      AVSpeechSynthesizer.requestPersonalVoiceAuthorization { @Sendable _ in done.resume() }
    }
  }
  /// Where macOS downloads Premium and Enhanced voices: Accessibility › Spoken Content.
  @MainActor static func openVoiceDownloads() {
    if let url = URL(string: "x-apple.systempreferences:com.apple.Accessibility-Settings.extension?SpokenContent") {
      NSWorkspace.shared.open(url)
    }
  }

  // MARK: A speech model on this Mac

  struct Server: Sendable, Equatable {
    var address: String
    var model: String
    var voice: String
    static var saved: Server {
      let defaults = UserDefaults.standard
      func value(_ key: String, _ fallback: String) -> String {
        let saved = defaults.string(forKey: key)?.trimmingCharacters(in: .whitespaces) ?? ""
        return saved.isEmpty ? fallback : saved
      }
      return Server(
        address: value(serverKey, defaultServer), model: value(serverModelKey, defaultServerModel), voice: value(serverVoiceKey, defaultServerVoice))
    }
    /// The endpoint, from an address with or without `/v1` or the full path.
    var endpoint: URL? {
      var base = address.trimmingCharacters(in: CharacterSet(charactersIn: " /"))
      if base.hasSuffix("/audio/speech") { return URL(string: base) }
      if !base.hasSuffix("/v1") { base += "/v1" }
      return URL(string: base + "/audio/speech")
    }
    /// Only addresses on this Mac: replies never leave it.
    var isLocal: Bool {
      guard let host = endpoint?.host()?.lowercased() else { return false }
      return ["127.0.0.1", "localhost", "::1", "[::1]"].contains(host)
    }

    /// The spoken reply, as audio.
    func audio(_ text: String, rate: Double) async throws -> Data {
      guard let endpoint, isLocal else { throw EngineFailure(message: "The speech model's address must be on this Mac, such as \(ReplyVoice.defaultServer).") }
      var request = URLRequest(url: endpoint)
      request.httpMethod = "POST"
      request.timeoutInterval = 60
      request.setValue("application/json", forHTTPHeaderField: "Content-Type")
      let body: [String: Any] = ["model": model, "input": text, "voice": voice, "response_format": "wav", "speed": rate]
      request.httpBody = try JSONSerialization.data(withJSONObject: body)
      let (data, response) = try await URLSession.shared.data(for: request)
      guard (response as? HTTPURLResponse)?.statusCode == 200, !data.isEmpty else {
        let detail = String(decoding: data.prefix(200), as: UTF8.self)
        throw EngineFailure(message: "The speech model didn't answer" + (detail.isEmpty ? "." : ": \(detail)"))
      }
      return data
    }
  }
}

/// Plays a sample of the chosen voice in Settings.
@MainActor final class VoicePreview: NSObject, ObservableObject {
  static let shared = VoicePreview()
  static let sample = "Hi, I'm EditR. Here's how your replies will sound when Live reads them aloud."
  @Published private(set) var playing = false
  @Published var issue = ""
  private let synthesizer = AVSpeechSynthesizer()
  private var player: AVAudioPlayer?

  func play() {
    stop()
    issue = ""
    playing = true
    switch ReplyVoice.engine {
    case .apple:
      synthesizer.speak(ReplyVoice.utterance(Self.sample))
      Task {
        try? await Task.sleep(for: .seconds(1))
        while synthesizer.isSpeaking { try? await Task.sleep(for: .milliseconds(200)) }
        playing = false
      }
    case .server:
      Task {
        do {
          let data = try await ReplyVoice.Server.saved.audio(Self.sample, rate: ReplyVoice.rate)
          let player = try AVAudioPlayer(data: data)
          self.player = player
          player.play()
          try? await Task.sleep(for: .seconds(player.duration))
        } catch {
          issue = error.localizedDescription
        }
        playing = false
      }
    }
  }
  func stop() {
    synthesizer.stopSpeaking(at: .immediate)
    player?.stop()
    player = nil
    playing = false
  }
}
