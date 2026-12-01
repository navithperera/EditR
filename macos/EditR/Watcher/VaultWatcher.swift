import CoreServices
import Foundation

final class VaultWatcher {
  private var stream: FSEventStreamRef?
  private let queue = DispatchQueue(label: "com.editr.vault-events")
  private final class Callback {
    let notify: @Sendable () -> Void
    init(_ notify: @escaping @Sendable () -> Void) { self.notify = notify }
  }

  func start(path: String, change: @escaping @Sendable () -> Void) {
    stop()
    let callback = Callback(change)
    var context = FSEventStreamContext(
      version: 0, info: Unmanaged.passUnretained(callback).toOpaque(),
      retain: { ptr in
        _ = Unmanaged<Callback>.fromOpaque(ptr!).retain()
        return ptr
      },
      release: { ptr in Unmanaged<Callback>.fromOpaque(ptr!).release() }, copyDescription: nil)
    let flags = FSEventStreamCreateFlags(
      kFSEventStreamCreateFlagWatchRoot | kFSEventStreamCreateFlagNoDefer)
    stream = FSEventStreamCreate(
      nil,
      { _, pointer, _, _, _, _ in
        if let pointer { Unmanaged<Callback>.fromOpaque(pointer).takeUnretainedValue().notify() }
      }, &context, [path] as CFArray, FSEventStreamEventId(kFSEventStreamEventIdSinceNow), 0.4,
      flags)
    guard let stream else { return }
    FSEventStreamSetDispatchQueue(stream, queue)
    if !FSEventStreamStart(stream) { stop() }
  }
  func stop() {
    if let stream {
      FSEventStreamStop(stream)
      FSEventStreamInvalidate(stream)
      FSEventStreamRelease(stream)
    }
    stream = nil
  }
  deinit { stop() }
}
