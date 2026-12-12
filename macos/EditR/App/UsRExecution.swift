import Foundation
import Vision
import CryptoKit

/// Fixed vocabulary only. Never pass prompts, window titles, images or model replies here.
@MainActor enum UsRDiagnostics {
  enum Event: String {
    case launch, lastWindow, quitRequested, terminated, hide, restore, start, finish, cancel, step, inference, retry, failure
  }

  static let file = ChatFiles.folder.deletingLastPathComponent().appendingPathComponent("ComputerUse.log")

  static func event(_ event: Event, _ id: UUID? = nil, milliseconds: Int = 0) {
    var info = mach_task_basic_info()
    var count = mach_msg_type_number_t(MemoryLayout.size(ofValue: info) / MemoryLayout<integer_t>.size)
    _ = withUnsafeMutablePointer(to: &info) {
      $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
        task_info(mach_task_self_, task_flavor_t(MACH_TASK_BASIC_INFO), $0, &count)
      }
    }
    let line = "\(Date.now.ISO8601Format()) pid=\(ProcessInfo.processInfo.processIdentifier) run=\(id?.uuidString ?? "-") \(event.rawValue) rssMiB=\(info.resident_size >> 20) ms=\(milliseconds)\n"
    let manager = FileManager.default
    do {
      try manager.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
      if !manager.fileExists(atPath: file.path) {
        guard manager.createFile(atPath: file.path, contents: nil, attributes: [.posixPermissions: 0o600]) else { return }
      }
      let handle = try FileHandle(forWritingTo: file)
      defer { try? handle.close() }
      if try handle.seekToEnd() >= 256 * 1024 { try handle.truncate(atOffset: 0) }
      try handle.write(contentsOf: Data(line.utf8))
    } catch { return }
  }
}

struct UsRExecution {
  let deadline = ContinuousClock.now.advanced(by: .seconds(300))
  private(set) var count = 0
  private var last: UsRDriver.Step?
  private var repeats = 0

  static func captureLimit(_ requested: Int, conserving: Bool, available: UInt64) -> Int {
    guard conserving else { return requested }
    if available < 2 << 30 { return min(requested, 768) }
    return min(requested, requested > 1280 ? 1600 : 1024)
  }

  mutating func advance(_ step: UsRDriver.Step) throws {
    try Task.checkCancellation()
    guard count < 50, ContinuousClock.now < deadline else {
      throw UsRScreen.Failure(message: "Reached the action or time limit. Check progress before continuing.")
    }
    repeats = last == step ? repeats + 1 : 1
    guard repeats <= 2 || step.kind == .scroll || step.kind == .scrollUntil || step.kind == .waitFor else {
      throw UsRScreen.Failure(message: "Repeated step. Check progress before continuing.")
    }
    last = step
    count += 1
  }
}

/// OCR runs locally on the same filtered image that the executor sees.
@MainActor final class UsRObserver {
  // Keep one exact frame fingerprint per lane. Never reuse coordinates across
  // moves or display changes, even if the compressed bytes match.
  private var previous: (digest: SHA256.Digest, bounds: CGRect, labels: [UsRTree.Candidate])?
  private var generation = 0

  func clear() {
    generation += 1
    previous = nil
  }

  func read(_ shot: UsRScreen.Shot) async -> [UsRTree.Candidate] {
    let digest = SHA256.hash(data: shot.jpeg)
    if let previous, previous.digest == digest, previous.bounds == shot.bounds { return previous.labels }
    clear()
    let ticket = generation
    let result = await Self.labels(shot)
    if ticket == generation, !Task.isCancelled { previous = (digest, shot.bounds, result) }
    return result
  }


  static func labels(_ shot: UsRScreen.Shot) async -> [UsRTree.Candidate] {
    await Task.detached(priority: .userInitiated) {
      autoreleasepool {
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = .accurate
        request.usesLanguageCorrection = false
        guard (try? VNImageRequestHandler(data: shot.jpeg).perform([request])) != nil else { return [] }
        let bounds = shot.bounds
        return (request.results ?? []).prefix(500).compactMap { observation in
          guard let match = observation.topCandidates(1).first, match.confidence >= 0.85 else { return nil }
          let box = observation.boundingBox
          let frame = CGRect(x: bounds.minX + box.minX * bounds.width, y: bounds.minY + (1 - box.maxY) * bounds.height,
                             width: box.width * bounds.width, height: box.height * bounds.height)
          return UsRTree.Candidate(names: [match.string], role: "OCR", frame: frame)
        }
      }
    }.value
  }
}
