@preconcurrency import AVFoundation
import Foundation
import Speech

/// Apple's newer transcriber (SpeechAnalyzer and SpeechTranscriber) on this Mac. It writes
/// natural text, with punctuation and capitals, and transcribes a stretch of speech in a fraction
/// of a second. It uses the language model macOS already keeps for dictation; EditR never
/// downloads one.
actor AppleTranscriber {
  static let shared = AppleTranscriber()

  enum Failure: LocalizedError {
    case language
    case audio
    var errorDescription: String? {
      switch self {
      case .language: "Apple’s transcriber doesn’t have your language on this Mac. Choose another recogniser in Settings › Live & Voice."
      case .audio: "The audio couldn’t be prepared."
      }
    }
  }

  nonisolated static var isAvailable: Bool { SpeechTranscriber.isAvailable }

  private var locale: Locale?
  private var format: AVAudioFormat?

  /// Finds the language and the audio format it wants, once.
  func prepare() async throws {
    guard locale == nil else { return }
    guard let found = await SpeechTranscriber.supportedLocale(equivalentTo: Locale.current),
      await SpeechTranscriber.installedLocales.contains(where: { $0.identifier(.bcp47) == found.identifier(.bcp47) })
    else { throw Failure.language }
    let transcriber = SpeechTranscriber(locale: found, preset: .transcription)
    format = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [transcriber])
    locale = found
  }

  /// The text of one stretch of speech: 16 kHz mono samples from the voice detector.
  func text(_ samples: [Float]) async throws -> String {
    guard !samples.isEmpty else { return "" }
    try await prepare()
    guard let locale else { throw Failure.language }
    let transcriber = SpeechTranscriber(locale: locale, preset: .transcription)
    let analyzer = SpeechAnalyzer(modules: [transcriber])
    guard let buffer = Self.buffer(samples, as: format) else { throw Failure.audio }
    let collected = Task {
      var text = ""
      for try await result in transcriber.results { text = SpeechText.join(text, String(result.text.characters)) }
      return text
    }
    let (input, feed) = AsyncStream.makeStream(of: AnalyzerInput.self)
    feed.yield(AnalyzerInput(buffer: buffer))
    feed.finish()
    do {
      try await analyzer.start(inputSequence: input)
      try await analyzer.finalizeAndFinishThroughEndOfInput()
    } catch {
      collected.cancel()
      throw error
    }
    return try await collected.value
  }

  /// The samples in the format the transcriber wants.
  static func buffer(_ samples: [Float], as wanted: AVAudioFormat?) -> AVAudioPCMBuffer? {
    guard let source = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: Parakeet.sampleRate, channels: 1, interleaved: false),
      let buffer = AVAudioPCMBuffer(pcmFormat: source, frameCapacity: AVAudioFrameCount(samples.count)),
      let channel = buffer.floatChannelData?[0]
    else { return nil }
    samples.withUnsafeBufferPointer { channel.update(from: $0.baseAddress!, count: samples.count) }
    buffer.frameLength = AVAudioFrameCount(samples.count)
    guard let wanted, wanted != source, let converter = AVAudioConverter(from: source, to: wanted) else { return buffer }
    let capacity = AVAudioFrameCount(Double(samples.count) * wanted.sampleRate / source.sampleRate) + 64
    guard let out = AVAudioPCMBuffer(pcmFormat: wanted, frameCapacity: capacity) else { return nil }
    var given = false
    var error: NSError?
    converter.convert(to: out, error: &error) { _, status in
      if given {
        status.pointee = .endOfStream
        return nil
      }
      given = true
      status.pointee = .haveData
      return buffer
    }
    return error == nil ? out : nil
  }
}
