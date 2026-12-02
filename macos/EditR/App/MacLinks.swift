import Combine
import CryptoKit
import Foundation
import Network
import Security

/// Another Mac this Mac connected to: its name, the key it showed when pairing, and where to
/// find it. Kept in Application Support, like paired phones.
struct LinkedMac: Codable, Identifiable, Equatable {
  /// The id the other Mac gave this Mac when pairing.
  let id: String
  var name: String
  /// SHA-256 of the other Mac's TLS certificate, pinned when pairing.
  let fingerprint: String
  var hosts: [String]
  var port: UInt16
  let paired: Date
}

/// One connection to another Mac: TLS 1.3 with this Mac's own key, trusting only the other Mac's
/// pinned key (or, while pairing, recording the key it shows), and numbered JSON requests over
/// a WebSocket, as phones use.
final class MacConnection: @unchecked Sendable {
  private let connection: NWConnection
  private let queue = DispatchQueue(label: "editr.maclink")
  private var waiting: [Int: CheckedContinuation<JSON, Error>] = [:]
  private var next = 1
  private var ready: CheckedContinuation<Void, Error>?
  /// The key the other Mac showed.
  private(set) var seen = ""
  var onClose: (@Sendable () -> Void)?

  init(host: String, port: UInt16, identity: SecIdentity, pin: String?) {
    let tls = NWProtocolTLS.Options()
    let sec = tls.securityProtocolOptions
    sec_protocol_options_set_local_identity(sec, sec_identity_create(identity)!)
    sec_protocol_options_set_min_tls_protocol_version(sec, .TLSv13)
    let box = Seen()
    sec_protocol_options_set_verify_block(
      sec,
      { _, trust, complete in
        let chain = SecTrustCopyCertificateChain(sec_trust_copy_ref(trust).takeRetainedValue()) as? [SecCertificate]
        let fp = chain?.first.map(CompanionServer.fingerprint) ?? ""
        box.value = fp
        complete(pin == nil || fp == pin)
      }, queue)
    let parameters = NWParameters(tls: tls)
    let ws = NWProtocolWebSocket.Options()
    ws.autoReplyPing = true
    ws.maximumMessageSize = 16 << 20
    parameters.defaultProtocolStack.applicationProtocols.insert(ws, at: 0)
    // Network.framework's WebSocket client needs a URL to build its upgrade request; with a bare
    // host and port it aborts the connection after TLS.
    let name = host.contains(":") && !host.hasPrefix("[") ? "[\(host)]" : host
    var parts = URLComponents()
    parts.scheme = "wss"
    parts.host = name
    parts.port = Int(port)
    parts.path = "/"
    let url = parts.url ?? URL(string: "wss://127.0.0.1:\(port)/")!
    connection = NWConnection(to: .url(url), using: parameters)
    seenBox = box
  }
  private final class Seen: @unchecked Sendable { var value = "" }
  private let seenBox: Seen

  /// Connect, or fail after `seconds`.
  func open(seconds: Double = 8) async throws {
    try await withCheckedThrowingContinuation { (c: CheckedContinuation<Void, Error>) in
      queue.async {
        self.ready = c
        self.connection.stateUpdateHandler = { state in
          switch state {
          case .ready:
            self.seen = self.seenBox.value
            self.ready?.resume()
            self.ready = nil
            self.receive()
          case .failed(let error), .waiting(let error):
            self.seen = self.seenBox.value
            self.ready?.resume(throwing: error)
            self.ready = nil
            if case .failed = state { self.closed() }
          case .cancelled:
            self.ready?.resume(throwing: CancellationError())
            self.ready = nil
            self.closed()
          default: break
          }
        }
        self.connection.start(queue: self.queue)
        self.queue.asyncAfter(deadline: .now() + seconds) {
          if let c = self.ready {
            self.ready = nil
            c.resume(throwing: EngineFailure(message: "The other Mac didn't answer."))
            self.connection.cancel()
          }
        }
      }
    }
  }

  func close() { connection.cancel() }

  private func closed() {
    for (_, c) in waiting { c.resume(throwing: EngineFailure(message: "Lost the connection to the other Mac.")) }
    waiting.removeAll()
    onClose?()
  }

  private func receive() {
    connection.receiveMessage { data, _, _, error in
      if error != nil { return self.connection.cancel() }
      if let data, let message = try? JSONDecoder().decode(JSON.self, from: data), message["event"] == nil,
        let id = message["id"]?.int, let c = self.waiting.removeValue(forKey: id)
      {
        if let error = message["error"]?.string { c.resume(throwing: EngineFailure(message: error)) }
        else { c.resume(returning: message["result"] ?? .null) }
      }
      self.receive()
    }
  }

  /// One request; the other Mac's answer, or its error.
  func call(_ method: String, _ params: JSON = [:], seconds: Double = 60) async throws -> JSON {
    try await withCheckedThrowingContinuation { (c: CheckedContinuation<JSON, Error>) in
      queue.async {
        let id = self.next
        self.next += 1
        self.waiting[id] = c
        let body: JSON = ["id": JSON(id), "method": .string(method), "params": params]
        let meta = NWProtocolWebSocket.Metadata(opcode: .text)
        self.connection.send(
          content: body.data(), contentContext: .init(identifier: "editr", metadata: [meta]), isComplete: true,
          completion: .contentProcessed { error in
            if let error, let c = self.queue.sync(execute: { self.waiting.removeValue(forKey: id) }) {
              c.resume(throwing: error)
            }
          })
        self.queue.asyncAfter(deadline: .now() + seconds) {
          if let c = self.waiting.removeValue(forKey: id) {
            c.resume(throwing: EngineFailure(message: "The other Mac took too long to answer."))
          }
        }
      }
    }
  }
}

/// The other Macs this Mac is linked to, and connecting to a new one.
@MainActor final class MacLinks: ObservableObject {
  @Published private(set) var links: [LinkedMac] = []
  @Published private(set) var online: Set<String> = []
  /// Macs advertising EditR on this network, other than this one: name → (host, port).
  @Published private(set) var nearby: [String: (host: String, port: UInt16)] = [:]
  private var connections: [String: MacConnection] = [:]
  private var browser: NWBrowser?

  private static var file: URL { CompanionServer.folder.appendingPathComponent("links.json") }

  init() {
    let decoder = JSONDecoder()
    decoder.dateDecodingStrategy = .iso8601
    links = (try? decoder.decode([LinkedMac].self, from: Data(contentsOf: Self.file))) ?? []
    // scripts/mac-link-e2e.sh shares a linked Mac with AIs without opening its window.
    if let id = UserDefaults.standard.string(forKey: "shareLinkedMac"), links.contains(where: { $0.id == id }) {
      share(id)
    }
  }
  private func save() {
    let encoder = JSONEncoder()
    encoder.dateEncodingStrategy = .iso8601
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
    try? FileManager.default.createDirectory(at: CompanionServer.folder, withIntermediateDirectories: true)
    try? encoder.encode(links).write(to: Self.file, options: [.atomic, .completeFileProtection])
    try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: Self.file.path)
  }

  /// The key this Mac uses to sign when pairing (the protocol asks every device for one).
  private static func answerKey() throws -> String {
    let file = CompanionServer.folder.appendingPathComponent("answer.key")
    let key: P256.Signing.PrivateKey
    if let data = try? Data(contentsOf: file), let k = try? P256.Signing.PrivateKey(rawRepresentation: data) {
      key = k
    } else {
      key = P256.Signing.PrivateKey()
      try FileManager.default.createDirectory(at: CompanionServer.folder, withIntermediateDirectories: true)
      try key.rawRepresentation.write(to: file, options: [.atomic, .completeFileProtection])
      try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file.path)
    }
    return key.publicKey.x963Representation.base64EncodedString()
  }

  // MARK: Finding Macs

  func browse() {
    guard browser == nil else { return }
    let b = NWBrowser(for: .bonjour(type: "_editr._tcp", domain: nil), using: NWParameters())
    b.browseResultsChangedHandler = { results, _ in
      MainActor.assumeIsolated {
        let me = Host.current().localizedName ?? ""
        var found: [String: (String, UInt16)] = [:]
        for result in results {
          guard case .service(let name, _, _, _) = result.endpoint, name != me else { continue }
          found[name] = (name, CompanionServer.port)
        }
        Brain.shared.macLinks.nearby = found.mapValues { (host: $0.0, port: $0.1) }
      }
    }
    b.start(queue: .main)
    browser = b
  }
  func stopBrowsing() {
    browser?.cancel()
    browser = nil
  }

  // MARK: Pairing

  /// Pair with a Mac named `name` (as Bonjour lists it) or at an address, using its 8-digit code.
  /// `showNumber` gets the number both Macs show; this returns once the other Mac's owner
  /// confirms it.
  func pair(name: String?, address: String?, code: String, showNumber: @escaping @MainActor (String) -> Void) async throws {
    let (identity, mine) = try await Brain.shared.companion.ownIdentity()
    let host = address?.trimmingCharacters(in: .whitespaces).nilIfEmpty ?? name.map { "\($0).local" } ?? ""
    let target = name.map { $0.replacingOccurrences(of: " ", with: "-") + ".local" }
    var hosts = [host]
    if let target, !hosts.contains(target) { hosts.append(target) }
    let connection = MacConnection(host: bonjourHost(name) ?? host, port: CompanionServer.port, identity: identity, pin: nil)
    defer { connection.close() }
    try await connection.open()
    let theirs = connection.seen
    guard !theirs.isEmpty else { throw EngineFailure(message: "The other Mac showed no key.") }
    showNumber(CompanionServer.pairingNumber(mac: theirs, phone: mine))
    let result = try await connection.call(
      "pair",
      [
        "code": .string(code.filter(\.isNumber)), "name": JSON(Host.current().localizedName ?? "Mac"), "model": "Mac",
        "kind": "mac", "answerKey": .string(try Self.answerKey()),
      ], seconds: 300)
    let device = result["device"]
    let link = LinkedMac(
      id: device?["id"]?.string ?? UUID().uuidString, name: result["mac"]?.string ?? name ?? host, fingerprint: theirs,
      hosts: hosts.filter { !$0.isEmpty }, port: CompanionServer.port, paired: .now)
    links.removeAll { $0.fingerprint == theirs }
    links.append(link)
    save()
  }
  /// Bonjour service names are the Mac's name; connect through its service when it's nearby.
  private func bonjourHost(_ name: String?) -> String? {
    guard let name, nearby[name] != nil else { return nil }
    return name.replacingOccurrences(of: " ", with: "-").replacingOccurrences(of: "’", with: "") + ".local"
  }

  // MARK: AIs on this Mac

  /// The linked Mac whose memories AIs connected to this Mac may read, while its window is open.
  @Published private(set) var sharing: String?
  /// The port `editr-engine mcp` asks (see linked.rs), open only while a Mac is shared.
  nonisolated static let portName = "com.editr.linked"
  private var port: CFMessagePort?
  private var source: CFRunLoopSource?
  private enum Ticket {
    case pending
    case done(JSON)
    case failed(String)
  }
  private var tickets: [String: Ticket] = [:]

  /// Share a linked Mac's memories with AIs here, or stop (`closing`: only if that Mac is the one shared).
  func share(_ id: String?, closing: String? = nil) {
    if let closing {
      if sharing == closing { sharing = nil }
    } else {
      sharing = id
    }
    if sharing == nil { closePort() } else { openPort() }
  }

  private func openPort() {
    guard port == nil else { return }
    var context = CFMessagePortContext(
      version: 0, info: Unmanaged.passUnretained(self).toOpaque(), retain: nil, release: nil, copyDescription: nil)
    var existing = DarwinBoolean(false)
    let callback: CFMessagePortCallBack = { _, _, packet, info in
      guard let packet, let info else { return nil }
      let links = Unmanaged<MacLinks>.fromOpaque(info).takeUnretainedValue()
      let bytes = packet as Data
      let reply = MainActor.assumeIsolated { links.receive(bytes) }
      return Unmanaged.passRetained(reply as CFData)
    }
    guard let local = CFMessagePortCreateLocal(nil, Self.portName as CFString, callback, &context, &existing),
      !existing.boolValue, let loop = CFMessagePortCreateRunLoopSource(nil, local, 0)
    else { return }
    port = local
    source = loop
    CFRunLoopAddSource(CFRunLoopGetMain(), loop, .commonModes)
  }
  private func closePort() {
    if let source { CFRunLoopRemoveSource(CFRunLoopGetMain(), source, .commonModes) }
    if let port { CFMessagePortInvalidate(port) }
    source = nil
    port = nil
    tickets = [:]
  }

  /// One request from an AI's `editr-engine mcp`: start a read on the shared Mac, or ask whether
  /// it's done. Reads only; the other Mac answers at the AI's level here, or lower.
  private func receive(_ bytes: Data) -> Data {
    func reply(_ value: JSON) -> Data { value.data() }
    guard let request = try? JSONDecoder().decode(JSON.self, from: bytes) else { return reply(["error": "Invalid request"]) }
    switch request["action"]?.string {
    case "start":
      guard let id = sharing, let link = links.first(where: { $0.id == id }) else {
        return reply(["error": "No other Mac is shared now."])
      }
      let method = request["method"]?.string ?? ""
      guard ["map", "search", "notes.read"].contains(method) else { return reply(["error": "Only reading is allowed."]) }
      let level = request["level"]?.string ?? "normal"
      var params: [String: JSON] = [:]
      if case .object(let o) = request["params"] ?? [:] { params = o.filter { $0.value != .null } }
      params["cap"] = .string(["normal", "personal", "private"].contains(level) ? level : "normal")
      if tickets.count > 50 { tickets = tickets.filter { if case .pending = $0.value { true } else { false } } }
      let ticket = UUID().uuidString
      tickets[ticket] = .pending
      Task {
        do {
          let result = try await call(link, method, .object(params), seconds: 25)
          tickets[ticket] = .done(result)
        } catch {
          tickets[ticket] = .failed(error.localizedDescription)
        }
      }
      return reply([
        "ticket": .string(ticket), "device": .string(link.name), "this": JSON(Host.current().localizedName ?? "this Mac"),
      ])
    case "poll":
      let ticket = request["ticket"]?.string ?? ""
      switch tickets[ticket] {
      case .pending: return reply(["pending": true])
      case .done(let result):
        tickets[ticket] = nil
        return reply(["result": result])
      case .failed(let message):
        tickets[ticket] = nil
        return reply(["error": .string(message)])
      case nil: return reply(["error": "That request ended."])
      }
    default:
      return reply(["error": "Unknown request"])
    }
  }

  func forget(_ link: LinkedMac) {
    share(nil, closing: link.id)
    connections.removeValue(forKey: link.id)?.close()
    online.remove(link.id)
    links.removeAll { $0.id == link.id }
    save()
  }

  // MARK: Talking to a linked Mac

  /// A connection to a linked Mac, opened on first use and reused. Tries each known address,
  /// and learns new ones (such as Tailscale's) from the other Mac.
  func connection(_ link: LinkedMac) async throws -> MacConnection {
    if let c = connections[link.id] { return c }
    let (identity, _) = try await Brain.shared.companion.ownIdentity()
    var last: Error = EngineFailure(message: "Can't reach \(link.name).")
    for host in link.hosts {
      let c = MacConnection(host: host, port: link.port, identity: identity, pin: link.fingerprint)
      do {
        try await c.open(seconds: 6)
        let id = link.id
        c.onClose = { Task { @MainActor in Brain.shared.macLinks.dropped(id) } }
        connections[link.id] = c
        online.insert(link.id)
        if let hello = try? await c.call("hello", ["name": JSON(Host.current().localizedName ?? "Mac")]),
          let addresses = hello["addresses"]?.array?.compactMap(\.string), !addresses.isEmpty,
          let i = links.firstIndex(where: { $0.id == link.id })
        {
          let merged = (links[i].hosts + addresses).reduce(into: [String]()) { if !$0.contains($1) { $0.append($1) } }
          if merged != links[i].hosts {
            links[i].hosts = merged
            save()
          }
        }
        return c
      } catch {
        last = c.seen.isEmpty || c.seen == link.fingerprint
          ? error : EngineFailure(message: "Something at \(host) answered with a different key than \(link.name). EditR didn't connect.")
        c.close()
      }
    }
    throw last
  }
  private func dropped(_ id: String) {
    connections.removeValue(forKey: id)
    online.remove(id)
  }

  /// One request to a linked Mac, reconnecting once if the connection dropped.
  func call(_ link: LinkedMac, _ method: String, _ params: JSON = [:], seconds: Double = 60) async throws -> JSON {
    do {
      return try await connection(link).call(method, params, seconds: seconds)
    } catch let error as EngineFailure where error.message.hasPrefix("Lost the connection") {
      dropped(link.id)
      return try await connection(link).call(method, params, seconds: seconds)
    }
  }

  /// Every note the other Mac shares with this one, read into memory: never written to disk.
  func allNotes(_ link: LinkedMac, cap: String? = nil, progress: @MainActor (Int, Int) -> Void = { _, _ in }) async throws
    -> [(path: String, raw: String)]
  {
    var params: JSON = [:]
    if let cap { params = ["cap": .string(cap)] }
    let snapshot = try await call(link, "snapshot", params)
    let paths = snapshot["notes"]?.array?.compactMap { $0["path"]?.string } ?? []
    var notes: [(String, String)] = []
    for start in stride(from: 0, to: paths.count, by: 50) {
      progress(start, paths.count)
      var batch: JSON = ["paths": .array(paths[start..<min(start + 50, paths.count)].map(JSON.string))]
      if let cap, case .object(var o) = batch {
        o["cap"] = .string(cap)
        batch = .object(o)
      }
      for note in try await call(link, "notes.batch", batch, seconds: 120).array ?? [] {
        if let path = note["path"]?.string, let raw = note["raw"]?.string { notes.append((path, raw)) }
      }
    }
    progress(paths.count, paths.count)
    return notes
  }
}

extension String {
  fileprivate var nilIfEmpty: String? { isEmpty ? nil : self }
}
