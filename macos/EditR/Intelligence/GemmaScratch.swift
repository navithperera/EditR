import Foundation

/// Memory in place of the SSD for the files macOS writes each time Gemma loads. Its graphics
/// framework unpacks about 963 MB into the helper's temporary folder and deletes it again; on a RAM
/// disk that reached the SSD as 0 to 3 MB (23 December 2026). The disk is gone once Gemma is ready.
enum GemmaScratch {
  /// `editr-gemma` asks macOS for a temporary folder of this name, so only its files land here.
  static let name = "editr-gemma"
  /// The files, plus room to spare. Memory is used only as it fills.
  static let bytes = 1_100 << 20

  static var folder: URL? {
    var buffer = [CChar](repeating: 0, count: Int(PATH_MAX))
    guard confstr(_CS_DARWIN_USER_TEMP_DIR, &buffer, buffer.count) > 0 else { return nil }
    let path = String(decoding: buffer.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }, as: UTF8.self)
    return URL(fileURLWithPath: path, isDirectory: true)
      .appending(path: name + "/com.apple.MetalPerformanceShadersGraph", directoryHint: .isDirectory)
  }

  /// Puts an empty RAM disk at `folder` and returns its device.
  static func attach(at folder: URL) throws -> String {
    detachLeftover(at: folder)
    let failure = EngineFailure(message: "EditR couldn't make room in memory for Gemma's temporary files, so it didn't load it. Try again.")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let (status, said) = try run("/usr/bin/hdiutil", ["attach", "-nomount", "-nobrowse", "ram://\(bytes / 512)"])
    guard status == 0, let device = said.split(whereSeparator: \.isWhitespace).first.map(String.init), device.wholeMatch(of: /\/dev\/disk\d+/) != nil else { throw failure }
    do {
      guard try run("/sbin/newfs_hfs", ["-v", "EditR", device.replacing("/dev/disk", with: "/dev/rdisk")]).status == 0,
        try run("/sbin/mount", ["-t", "hfs", "-o", "nobrowse", device, folder.path]).status == 0, self.device(at: folder) == device
      else { throw failure }
    } catch {
      detach(device, from: folder)
      throw error
    }
    return device
  }
  static func detach(_ device: String, from folder: URL) {
    if self.device(at: folder) == device { unmount(folder.path, MNT_FORCE) }
    _ = try? run("/usr/bin/hdiutil", ["detach", device, "-force"])
  }
  /// One left by an EditR that quit while Gemma was loading.
  private static func detachLeftover(at folder: URL) {
    if let device = device(at: folder) { detach(device, from: folder) }
  }
  /// What is mounted exactly there, if anything.
  static func device(at folder: URL) -> String? {
    var about = statfs()
    guard statfs(folder.path, &about) == 0 else { return nil }
    func text<T>(_ value: T) -> String { withUnsafeBytes(of: value) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) } }
    // Foundation drops the /private that the system's own path has.
    guard let real = realpath(folder.path, nil) else { return nil }
    defer { free(real) }
    guard text(about.f_mntonname) == String(cString: real) else { return nil }
    let device = text(about.f_mntfromname)
    return device.wholeMatch(of: /\/dev\/disk\d+/) == nil ? nil : device
  }

  private static func run(_ tool: String, _ arguments: [String]) throws -> (status: Int32, said: String) {
    let process = Process()
    let output = Pipe()
    process.executableURL = URL(fileURLWithPath: tool)
    process.arguments = arguments
    process.standardInput = FileHandle.nullDevice
    process.standardOutput = output
    process.standardError = FileHandle.nullDevice
    try process.run()
    let said = output.fileHandleForReading.readDataToEndOfFile()
    process.waitUntilExit()
    return (process.terminationStatus, String(decoding: said, as: UTF8.self))
  }
}
