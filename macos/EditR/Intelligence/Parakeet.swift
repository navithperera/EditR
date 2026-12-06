import CoreML
import Foundation

/// NVIDIA's Parakeet TDT speech recognition, run on this Mac from a Core ML build in four parts
/// (Preprocessor, Encoder, Decoder, JointDecision), such as the one FluidVoice and other
/// FluidAudio apps download. EditR doesn't download it; it uses a copy already on the Mac.
///
/// Audio is 16 kHz mono, up to 15 seconds per pass. The joint model already picks each step's
/// token and how many frames to move on, so decoding is a short greedy loop.
final class Parakeet: @unchecked Sendable {
  static let sampleRate: Double = 16_000
  /// The most audio one pass takes: the preprocessor's limit.
  static let maxSamples = 240_000
  /// Mel frames the encoder takes.
  static let melFrames = 1501
  /// Token ids at or above this are the blank ("nothing said here"); the joint model's vocabulary
  /// ends at 1023.
  static let blank: Int32 = 1024
  /// The most tokens on one frame before moving on, so decoding always finishes.
  static let maxSymbolsPerFrame = 10

  // MARK: Finding a model on this Mac

  /// Where FluidAudio apps keep their models.
  static var modelsFolder: URL {
    FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/FluidAudio/Models", isDirectory: true)
  }
  static func isModel(_ folder: URL) -> Bool {
    ["Preprocessor", "Encoder", "Decoder", "JointDecision"].allSatisfy {
      FileManager.default.fileExists(atPath: folder.appendingPathComponent($0 + ".mlmodelc").path)
    } && FileManager.default.fileExists(atPath: folder.appendingPathComponent("parakeet_vocab.json").path)
  }
  /// Parakeet models already on this Mac, newest version first.
  static func installed() -> [URL] {
    let names = (try? FileManager.default.contentsOfDirectory(atPath: modelsFolder.path)) ?? []
    return names.filter { $0.lowercased().contains("parakeet") }.sorted(by: >)
      .map { modelsFolder.appendingPathComponent($0, isDirectory: true) }.filter(isModel)
  }
  /// "Parakeet TDT 0.6B v2" from "parakeet-tdt-0.6b-v2-coreml".
  static func displayName(_ folder: URL) -> String {
    folder.lastPathComponent.replacingOccurrences(of: "-coreml", with: "").split(separator: "-").map { part in
      let text = String(part)
      if text == "tdt" { return "TDT" }
      if text.hasSuffix("b"), Double(text.dropLast()) != nil { return text.uppercased() }
      return text == "parakeet" ? "Parakeet" : text
    }.joined(separator: " ")
  }

  // MARK: Running it

  struct Failure: LocalizedError {
    let message: String
    var errorDescription: String? { message }
  }

  private let preprocessor: MLModel
  private let encoder: MLModel
  private let decoder: MLModel
  private let joint: MLModel
  private let vocabulary: [Int32: String]

  init(folder: URL) throws {
    guard Self.isModel(folder) else { throw Failure(message: "No Parakeet model in \(folder.lastPathComponent).") }
    let configuration = MLModelConfiguration()
    configuration.computeUnits = .all
    func load(_ name: String) throws -> MLModel {
      try MLModel(contentsOf: folder.appendingPathComponent(name + ".mlmodelc"), configuration: configuration)
    }
    preprocessor = try load("Preprocessor")
    encoder = try load("Encoder")
    decoder = try load("Decoder")
    joint = try load("JointDecision")
    let data = try Data(contentsOf: folder.appendingPathComponent("parakeet_vocab.json"))
    let raw = try JSONDecoder().decode([String: String].self, from: data)
    vocabulary = Dictionary(uniqueKeysWithValues: raw.compactMap { key, value in Int32(key).map { ($0, value) } })
  }

  /// Text for 16 kHz mono audio, in 15-second passes.
  func transcribe(_ samples: [Float]) throws -> String {
    var parts: [String] = []
    var start = 0
    while start < samples.count {
      let end = min(samples.count, start + Self.maxSamples)
      // Less than a tenth of a second has nothing to say.
      if end - start >= 1600 { parts.append(try pass(Array(samples[start..<end]))) }
      start = end
    }
    return parts.filter { !$0.isEmpty }.joined(separator: " ")
  }

  private func pass(_ samples: [Float]) throws -> String {
    // Audio to mel frames.
    let audio = try MLMultiArray(shape: [1, NSNumber(value: samples.count)], dataType: .float32)
    samples.withUnsafeBufferPointer { source in
      audio.dataPointer.assumingMemoryBound(to: Float.self).update(from: source.baseAddress!, count: samples.count)
    }
    let mel = try preprocessor.prediction(from: MLDictionaryFeatureProvider(dictionary: [
      "audio_signal": audio, "audio_length": try Self.int32([Int32(samples.count)]),
    ]))
    guard let melArray = mel.featureValue(for: "mel")?.multiArrayValue, let melLength = mel.featureValue(for: "mel_length")?.multiArrayValue
    else { throw Failure(message: "Parakeet's preprocessor gave no frames.") }

    // The encoder takes a fixed 1501 frames: the rest stay zero, and the length says how many count.
    let padded = try MLMultiArray(shape: [1, 128, NSNumber(value: Self.melFrames)], dataType: .float32)
    let paddedPointer = padded.dataPointer.assumingMemoryBound(to: Float.self)
    paddedPointer.initialize(repeating: 0, count: padded.count)
    let frames = min(melArray.shape[2].intValue, Self.melFrames)
    for bin in 0..<128 {
      for frame in 0..<frames {
        paddedPointer[bin * Self.melFrames + frame] = Self.float(melArray, [0, bin, frame])
      }
    }
    let encoded = try encoder.prediction(from: MLDictionaryFeatureProvider(dictionary: [
      "mel": padded, "mel_length": try Self.int32([min(melLength[0].int32Value, Int32(Self.melFrames))]),
    ]))
    guard let encoderArray = encoded.featureValue(for: "encoder")?.multiArrayValue,
      let encoderLength = encoded.featureValue(for: "encoder_length")?.multiArrayValue
    else { throw Failure(message: "Parakeet's encoder gave no output.") }
    let width = encoderArray.shape[1].intValue
    let steps = min(Int(encoderLength[0].int32Value), encoderArray.shape[2].intValue)

    // Greedy TDT decoding: the joint model names a token (or blank) and how far to move on.
    var hidden = try Self.zeros([2, 1, 640])
    var cell = try Self.zeros([2, 1, 640])
    var (decoded, nextHidden, nextCell) = try decode(Self.blank, hidden, cell)
    hidden = nextHidden
    cell = nextCell
    var tokens: [Int32] = []
    let frame = try MLMultiArray(shape: [1, NSNumber(value: width), 1], dataType: .float32)
    let framePointer = frame.dataPointer.assumingMemoryBound(to: Float.self)
    var time = 0
    var onThisFrame = 0
    while time < steps {
      for index in 0..<width { framePointer[index] = Self.float(encoderArray, [0, index, time]) }
      let decision = try joint.prediction(from: MLDictionaryFeatureProvider(dictionary: [
        "encoder_step": frame, "decoder_step": decoded,
      ]))
      guard let token = decision.featureValue(for: "token_id")?.multiArrayValue?[0].int32Value,
        let duration = decision.featureValue(for: "duration")?.multiArrayValue?[0].intValue
      else { throw Failure(message: "Parakeet's joint model gave no decision.") }
      var advance = max(0, duration)
      if token < Self.blank {
        tokens.append(token)
        (decoded, nextHidden, nextCell) = try decode(token, hidden, cell)
        hidden = nextHidden
        cell = nextCell
        onThisFrame += 1
        if advance == 0, onThisFrame >= Self.maxSymbolsPerFrame { advance = 1 }
      } else if advance == 0 {
        advance = 1
      }
      if advance > 0 { onThisFrame = 0 }
      time += advance
    }
    return Self.text(tokens, vocabulary)
  }

  private func decode(_ token: Int32, _ hidden: MLMultiArray, _ cell: MLMultiArray) throws -> (MLMultiArray, MLMultiArray, MLMultiArray) {
    let target = try MLMultiArray(shape: [1, 1], dataType: .int32)
    target[0] = NSNumber(value: token)
    let out = try decoder.prediction(from: MLDictionaryFeatureProvider(dictionary: [
      "targets": target, "target_length": try Self.int32([1]), "h_in": hidden, "c_in": cell,
    ]))
    guard let decoded = out.featureValue(for: "decoder")?.multiArrayValue, let h = out.featureValue(for: "h_out")?.multiArrayValue,
      let c = out.featureValue(for: "c_out")?.multiArrayValue
    else { throw Failure(message: "Parakeet's decoder gave no output.") }
    return (decoded, h, c)
  }

  /// Word pieces to text: "▁" starts a word.
  static func text(_ tokens: [Int32], _ vocabulary: [Int32: String]) -> String {
    tokens.compactMap { vocabulary[$0] }.filter { $0 != "<unk>" }.joined()
      .replacingOccurrences(of: "▁", with: " ").trimmingCharacters(in: .whitespaces)
  }

  private static func int32(_ values: [Int32]) throws -> MLMultiArray {
    let array = try MLMultiArray(shape: [NSNumber(value: values.count)], dataType: .int32)
    for (index, value) in values.enumerated() { array[index] = NSNumber(value: value) }
    return array
  }
  private static func zeros(_ shape: [Int]) throws -> MLMultiArray {
    let array = try MLMultiArray(shape: shape.map { NSNumber(value: $0) }, dataType: .float32)
    array.dataPointer.assumingMemoryBound(to: Float.self).initialize(repeating: 0, count: array.count)
    return array
  }
  /// One value of a Float32 or Float16 array, by its strides.
  private static func float(_ array: MLMultiArray, _ index: [Int]) -> Float {
    var offset = 0
    for (axis, position) in index.enumerated() { offset += position * array.strides[axis].intValue }
    switch array.dataType {
    case .float16: return Float(array.dataPointer.assumingMemoryBound(to: Float16.self)[offset])
    case .double: return Float(array.dataPointer.assumingMemoryBound(to: Double.self)[offset])
    default: return array.dataPointer.assumingMemoryBound(to: Float.self)[offset]
    }
  }
}
