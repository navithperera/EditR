import Foundation

/// The copy of Gemma that macOS converts for this Mac's Neural Engine and keeps in the owner's
/// cache folder, about 1.2 GB. Without it, the next load converts the model again. macOS keeps a
/// second, protected copy of its own, which EditR can't see: it is made again when macOS or the
/// helper changes, which is why the first load after an update is slow even with this one here.
enum GemmaCopy {
  static var cache: URL { FileManager.default.homeDirectoryForCurrentUser.appending(path: "Library/Caches/coreai-cache", directoryHint: .isDirectory) }
  /// macOS files copies by its own build number.
  static var build: String {
    var size = 0
    guard sysctlbyname("kern.osversion", nil, &size, nil, 0) == 0, size > 0 else { return "" }
    var text = [CChar](repeating: 0, count: size)
    guard sysctlbyname("kern.osversion", &text, &size, nil, 0) == 0 else { return "" }
    return String(decoding: text.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }, as: UTF8.self)
  }
  /// Less than this is a conversion that was cut short.
  static let whole: Int64 = 1_000_000_000

  /// The size of the copy this version of macOS can use, or nil when there isn't one.
  static func size(for helper: String, in cache: URL = cache, build: String = build, whole: Int64 = whole) -> Int64? {
    guard !helper.isEmpty, !build.isEmpty else { return nil }
    let folder = cache.appending(path: build + "/" + helper, directoryHint: .isDirectory)
    guard let files = FileManager.default.enumerator(at: folder, includingPropertiesForKeys: [.fileSizeKey, .isRegularFileKey]) else { return nil }
    var total: Int64 = 0
    for case let file as URL in files {
      let about = try? file.resourceValues(forKeys: [.fileSizeKey, .isRegularFileKey])
      if about?.isRegularFile == true { total += Int64(about?.fileSize ?? 0) }
    }
    return total >= whole ? total : nil
  }
  /// Deletes the helper's copies, with any an older macOS left. Other apps' copies stay.
  static func delete(for helper: String, in cache: URL = cache) throws {
    guard !helper.isEmpty, !helper.contains("/"), helper != ".", helper != ".." else { return }
    let builds = (try? FileManager.default.contentsOfDirectory(at: cache, includingPropertiesForKeys: nil)) ?? []
    // "sync" and "tmp" are macOS's own; a build's name starts with its number.
    for build in builds where build.lastPathComponent.first?.isNumber == true {
      let copy = build.appending(path: helper, directoryHint: .isDirectory)
      if FileManager.default.fileExists(atPath: copy.path) { try FileManager.default.removeItem(at: copy) }
    }
  }
}
