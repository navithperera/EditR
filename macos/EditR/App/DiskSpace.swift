import Foundation

/// Free space on a disk, checked before big downloads and in Check Up.
enum DiskSpace {
  /// Room kept free after a download, so the Mac and EditR's history keep working.
  static let margin: Int64 = 2 << 30

  /// Bytes free on the disk holding `url` (or its nearest existing folder) for important use,
  /// which counts space macOS can purge. Nil when the disk can't be read.
  static func free(at url: URL) -> Int64? {
    var folder = url
    while !FileManager.default.fileExists(atPath: folder.path), folder.pathComponents.count > 1 {
      folder.deleteLastPathComponent()
    }
    let values = try? folder.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey])
    return values?.volumeAvailableCapacityForImportantUsage
  }

  /// Why a download of `bytes` can't start at `url`, such as "Holo 3.1 4B needs 3 GB, and
  /// 1.2 GB is free. Free up some space first.", or nil when there's room.
  static func shortfall(_ name: String, bytes: Int64, at url: URL) -> String? {
    guard let free = free(at: url) else { return nil }
    return shortfall(name, bytes: bytes, free: free)
  }
  static func shortfall(_ name: String, bytes: Int64, free: Int64) -> String? {
    guard bytes > 0, free < bytes + margin else { return nil }
    let format = { ByteCountFormatter.string(fromByteCount: $0, countStyle: .file) }
    return "\(name) needs \(format(bytes)), with \(format(margin)) to spare, and \(format(max(free, 0))) is free. Free up some space first."
  }

  /// Bytes in a size such as "645 MB" or "3.0 GB", as recommended models give it.
  static func bytes(_ size: String) -> Int64 {
    let parts = size.split(separator: " ")
    guard parts.count == 2, let number = Double(parts[0]) else { return 0 }
    let unit: Double = switch parts[1].uppercased() {
    case "KB": 1e3
    case "MB": 1e6
    case "GB": 1e9
    case "TB": 1e12
    default: 0
    }
    return Int64(number * unit)
  }
}
