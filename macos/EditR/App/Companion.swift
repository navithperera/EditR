import Combine
import CryptoKit
import Foundation
import FoundationModels
import ImageIO
import Network
import Security

/// EditR for Android: paired phones read memories, suggest changes, take part in chats and
/// answer AI apps' permission requests through this Mac.
///
/// Phones connect over TLS 1.3 with a WebSocket on top. Both sides pin each other's key: the
/// Mac accepts only phones paired in Settings › Devices, and a phone trusts only the Mac key it
/// saw when pairing. The Mac's identity and the list of phones live in Application Support,
/// never in the memory folder. Everything a phone reads goes through the engine as the client
/// `device:<id>`, so the access level the owner set filters it like any connected AI.
@MainActor final class CompanionServer: ObservableObject {
  struct Device: Codable, Identifiable, Equatable {
    let id: String
    var name: String
    var model: String
    /// SHA-256 of the phone's TLS certificate.
    let fingerprint: String
    /// The phone's answer key (an uncompressed P-256 point, base64). Its fingerprint or face
    /// unlocks it, and every Allow or Deny from the phone is signed with it.
    let answerKey: String
    let paired: Date
    var lastSeen: Date?
    /// read, suggest or full.
    var changes = "suggest"
    /// Approve or reject Review Queue changes from the phone.
    var approve = false
    /// off, read or post.
    var chat = "post"
    /// off, see or answer.
    var requests = "answer"
    /// "mac" for another Mac connected to this one; nil for a phone (devices paired before Macs could).
    var kind: String? = nil
    /// Computer Use from the phone: nil or "off", "watch" (follow it and press Stop), or
    /// "control" (also choose the mode, answer approvals, pause, and steer it).
    var computer: String? = nil
    var computerAccess: String { computer ?? "off" }
    var isMac: Bool { kind == "mac" }
    var client: String { "device:\(id)" }
  }
  struct Pairing: Equatable {
    let code: String
    let expires: Date
    /// Wrong codes so far. Ten close the window, so nobody on the network can keep guessing.
    var misses = 0
    /// A phone that gave the right code and waits for the owner to confirm the matching number.
    var waiting: Waiting?
    struct Waiting: Equatable {
      let session: ObjectIdentifier
      let request: JSON
      let name, model, fingerprint, answerKey, number: String
      var isMac = false
    }
  }

  static let port: UInt16 = 47820
  static let protocolVersion = 1

  @Published private(set) var devices: [Device] = []
  @Published private(set) var connected: Set<String> = []
  @Published private(set) var pairing: Pairing?
  @Published private(set) var listening = false
  @Published var issue = ""
  /// Whether paired phones may connect. Turned on when the first phone pairs.
  @Published var enabled = UserDefaults.standard.bool(forKey: "companionEnabled") {
    didSet {
      UserDefaults.standard.set(enabled, forKey: "companionEnabled")
      enabled ? start() : stop()
    }
  }
  /// SHA-256 of this Mac's certificate, once its key is loaded.
  @Published private(set) var macFingerprint = ""
  private var identity: SecIdentity?
  private var listener: NWListener?
  private var sessions: [ObjectIdentifier: Session] = [:]
  private var watching: [AnyCancellable] = []

  /// One open connection. Until it pairs, a new phone may only ask to pair.
  final class Session {
    let connection: NWConnection
    let fingerprint: String
    var deviceID: String?
    /// The latest chat post each chat sent to this phone.
    var sent: [UUID: Int] = [:]
    init(connection: NWConnection, fingerprint: String) {
      self.connection = connection
      self.fingerprint = fingerprint
    }
  }

  // MARK: Files

  static var folder: URL {
    let base = ProcessInfo.processInfo.environment["EDITR_SUPPORT_DIR"].map { URL(fileURLWithPath: $0) }
      ?? FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        .appendingPathComponent("EditR")
    return base.appendingPathComponent("Companion")
  }
  private static var devicesFile: URL { folder.appendingPathComponent("devices.json") }

  private func loadDevices() {
    guard let data = try? Data(contentsOf: Self.devicesFile) else { return }
    let decoder = JSONDecoder()
    decoder.dateDecodingStrategy = .iso8601
    devices = (try? decoder.decode([Device].self, from: data)) ?? []
  }
  private func saveDevices() {
    let encoder = JSONEncoder()
    encoder.dateEncodingStrategy = .iso8601
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
    do {
      try FileManager.default.createDirectory(at: Self.folder, withIntermediateDirectories: true)
      try encoder.encode(devices).write(to: Self.devicesFile, options: [.atomic, .completeFileProtection])
      try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: Self.devicesFile.path)
    } catch {
      issue = "Couldn't save the list of phones: \(error.localizedDescription)"
    }
  }

  /// The Mac's TLS identity: a P-256 key and self-signed certificate made once with the system's
  /// openssl, kept as a PKCS#12 file readable only by the owner, and loaded into memory only.
  private static func loadIdentity() async throws -> SecIdentity {
    let folder = Self.folder
    let p12 = folder.appendingPathComponent("identity.p12")
    let secret = folder.appendingPathComponent("identity.secret")
    if !FileManager.default.fileExists(atPath: p12.path) {
      try await Task.detached { try makeIdentity(p12: p12, secret: secret) }.value
    }
    let passphrase = try String(contentsOf: secret, encoding: .utf8).trimmingCharacters(in: .whitespacesAndNewlines)
    var items: CFArray?
    let status = SecPKCS12Import(
      try Data(contentsOf: p12) as CFData,
      [kSecImportExportPassphrase as String: passphrase, kSecImportToMemoryOnly as String: true] as CFDictionary,
      &items)
    guard status == errSecSuccess, let item = (items as? [[String: Any]])?.first,
      let ref = item[kSecImportItemIdentity as String]
    else { throw EngineFailure(message: "EditR couldn't read its phone connection key (error \(status)).") }
    return ref as! SecIdentity
  }
  nonisolated private static func makeIdentity(p12: URL, secret: URL) throws {
    let fm = FileManager.default
    try fm.createDirectory(at: p12.deletingLastPathComponent(), withIntermediateDirectories: true)
    let work = fm.temporaryDirectory.appendingPathComponent("editr-companion-" + UUID().uuidString)
    try fm.createDirectory(at: work, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
    defer { try? fm.removeItem(at: work) }
    let passphrase = (0..<4).map { _ in UUID().uuidString.replacingOccurrences(of: "-", with: "") }.joined()
    let key = work.appendingPathComponent("key.pem").path
    let cert = work.appendingPathComponent("cert.pem").path
    func openssl(_ args: [String]) throws {
      let p = Process()
      p.executableURL = URL(fileURLWithPath: "/usr/bin/openssl")
      p.arguments = args
      p.standardOutput = FileHandle.nullDevice
      p.standardError = FileHandle.nullDevice
      try p.run()
      p.waitUntilExit()
      guard p.terminationStatus == 0 else {
        throw EngineFailure(message: "EditR couldn't make its phone connection key (openssl \(args[0]) failed).")
      }
    }
    try openssl(["ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", key])
    try openssl(["req", "-new", "-x509", "-key", key, "-subj", "/CN=EditR", "-days", "7300", "-sha256", "-out", cert])
    try Data(passphrase.utf8).write(to: secret, options: [.atomic, .completeFileProtection])
    try fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: secret.path)
    try openssl(["pkcs12", "-export", "-inkey", key, "-in", cert, "-name", "EditR", "-passout", "pass:" + passphrase, "-out", p12.path])
    try fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: p12.path)
  }

  nonisolated static func fingerprint(_ cert: SecCertificate) -> String {
    SHA256.hash(data: SecCertificateCopyData(cert) as Data).map { String(format: "%02x", $0) }.joined()
  }
  /// The number both screens show while pairing. A phone talking to an impostor, or an impostor
  /// talking to this Mac, sees a different number.
  static func pairingNumber(mac: String, phone: String) -> String {
    let digest = Array(SHA256.hash(data: Data("editr-pair|\(mac)|\(phone)".utf8)))
    let value = digest.prefix(4).reduce(UInt32(0)) { $0 << 8 | UInt32($1) } % 1_000_000
    return String(format: "%06d", value)
  }

  // MARK: Listening

  func open() {
    loadDevices()
    watch()
    if enabled { start() }
  }

  private func start() {
    guard listener == nil else { return }
    Task {
      do {
        if identity == nil {
          let id = try await Self.loadIdentity()
          identity = id
          var cert: SecCertificate?
          SecIdentityCopyCertificate(id, &cert)
          macFingerprint = cert.map(Self.fingerprint) ?? ""
        }
        try listen()
      } catch {
        issue = error.localizedDescription
      }
    }
  }
  /// This Mac's identity and its fingerprint, loaded (or made) without starting the listener:
  /// used to connect to another Mac.
  func ownIdentity() async throws -> (SecIdentity, String) {
    if identity == nil {
      let id = try await Self.loadIdentity()
      identity = id
      var cert: SecCertificate?
      SecIdentityCopyCertificate(id, &cert)
      macFingerprint = cert.map(Self.fingerprint) ?? ""
    }
    return (identity!, macFingerprint)
  }

  private func stop() {
    listener?.cancel()
    listener = nil
    listening = false
    for session in sessions.values { session.connection.cancel() }
    sessions.removeAll()
    connected.removeAll()
  }

  private func listen() throws {
    guard let identity, listener == nil else { return }
    let tls = NWProtocolTLS.Options()
    let sec = tls.securityProtocolOptions
    sec_protocol_options_set_local_identity(sec, sec_identity_create(identity)!)
    sec_protocol_options_set_min_tls_protocol_version(sec, .TLSv13)
    sec_protocol_options_set_peer_authentication_required(sec, true)
    // A phone is trusted because its key was paired, not because a certificate authority signed it.
    sec_protocol_options_set_verify_block(
      sec,
      { _, trust, complete in
        let chain = SecTrustCopyCertificateChain(sec_trust_copy_ref(trust).takeRetainedValue()) as? [SecCertificate]
        let fp = chain?.first.map(CompanionServer.fingerprint) ?? ""
        let ok = MainActor.assumeIsolated {
          let server = Brain.shared.companion
          return server.devices.contains { $0.fingerprint == fp }
            || (server.pairing.map { $0.expires > .now } ?? false)
        }
        complete(ok)
      }, .main)
    let parameters = NWParameters(tls: tls)
    let ws = NWProtocolWebSocket.Options()
    ws.autoReplyPing = true
    ws.maximumMessageSize = 4 << 20
    parameters.defaultProtocolStack.applicationProtocols.insert(ws, at: 0)
    let listener = try NWListener(using: parameters, on: NWEndpoint.Port(rawValue: Self.port)!)
    listener.service = NWListener.Service(
      name: Host.current().localizedName ?? "EditR", type: "_editr._tcp",
      txtRecord: NWTXTRecord(["v": "\(Self.protocolVersion)", "fp": String(macFingerprint.prefix(16)), "os": "mac"]))
    listener.stateUpdateHandler = { state in
      MainActor.assumeIsolated {
        let server = Brain.shared.companion
        switch state {
        case .ready:
          server.listening = true
          server.issue = ""
        case .failed(let error):
          server.listening = false
          server.listener = nil
          server.issue = "Phones can't connect: \(error.localizedDescription)"
        default: break
        }
      }
    }
    listener.newConnectionHandler = { connection in
      MainActor.assumeIsolated { Brain.shared.companion.accept(connection) }
    }
    self.listener = listener
    listener.start(queue: .main)
  }

  private func accept(_ connection: NWConnection) {
    connection.stateUpdateHandler = { state in
      MainActor.assumeIsolated {
        let server = Brain.shared.companion
        switch state {
        case .ready: server.ready(connection)
        case .failed, .cancelled: server.closed(connection)
        default: break
        }
      }
    }
    connection.start(queue: .main)
  }
  private func ready(_ connection: NWConnection) {
    let fp = Self.peerFingerprint(connection)
    let session = Session(connection: connection, fingerprint: fp)
    if let device = devices.first(where: { $0.fingerprint == fp }) {
      session.deviceID = device.id
      connected.insert(device.id)
      touch(device.id)
    }
    sessions[ObjectIdentifier(connection)] = session
    receive(connection)
  }
  private func closed(_ connection: NWConnection) {
    let key = ObjectIdentifier(connection)
    if let id = sessions.removeValue(forKey: key)?.deviceID,
      !sessions.values.contains(where: { $0.deviceID == id })
    {
      connected.remove(id)
      touch(id)
    }
    if pairing?.waiting?.session == key { pairing?.waiting = nil }
  }
  private static func peerFingerprint(_ c: NWConnection) -> String {
    guard let meta = c.metadata(definition: NWProtocolTLS.definition) as? NWProtocolTLS.Metadata else { return "" }
    var fp = ""
    sec_protocol_metadata_access_peer_certificate_chain(meta.securityProtocolMetadata) { cert in
      if fp.isEmpty { fp = CompanionServer.fingerprint(sec_certificate_copy_ref(cert).takeRetainedValue()) }
    }
    return fp
  }
  private func touch(_ id: String) {
    guard let i = devices.firstIndex(where: { $0.id == id }) else { return }
    devices[i].lastSeen = .now
    saveDevices()
  }

  private func receive(_ connection: NWConnection) {
    connection.receiveMessage { data, _, _, error in
      MainActor.assumeIsolated {
        let server = Brain.shared.companion
        guard error == nil else { return connection.cancel() }
        if let data, data.count <= 4 << 20, let message = try? JSONDecoder().decode(JSON.self, from: data) {
          server.handle(message, from: connection)
        }
        server.receive(connection)
      }
    }
  }
  private func send(_ value: JSON, to connection: NWConnection) {
    let meta = NWProtocolWebSocket.Metadata(opcode: .text)
    connection.send(
      content: value.data(), contentContext: .init(identifier: "editr", metadata: [meta]), isComplete: true,
      completion: .contentProcessed { _ in })
  }
  private func reply(_ request: JSON, _ result: JSON, to connection: NWConnection) {
    send(["id": request["id"] ?? .null, "result": result], to: connection)
  }
  private func fail(_ request: JSON, _ message: String, to connection: NWConnection) {
    send(["id": request["id"] ?? .null, "error": .string(message)], to: connection)
  }
  /// Send an event to every paired phone that may see it.
  private func broadcast(_ event: String, _ data: @MainActor (Device, Session) -> JSON?) {
    for session in sessions.values {
      guard let id = session.deviceID, let device = devices.first(where: { $0.id == id }),
        let payload = data(device, session)
      else { continue }
      send(["event": .string(event), "data": payload], to: session.connection)
    }
  }

  // MARK: Requests

  private func handle(_ request: JSON, from connection: NWConnection) {
    guard let session = sessions[ObjectIdentifier(connection)], let method = request["method"]?.string else { return }
    let params = request["params"] ?? [:]
    guard let id = session.deviceID, let device = devices.first(where: { $0.id == id }) else {
      if method == "pair" { pair(request, params, session) } else { fail(request, "This phone isn't paired with this Mac.", to: connection) }
      return
    }
    let cap = params["cap"]?.string.flatMap { ["normal", "personal", "private"].contains($0) ? $0 : nil }
    Task {
      do {
        let result = try await Self.$cap.withValue(cap) { try await answer(method, params, device, session) }
        reply(request, result, to: connection)
      } catch {
        fail(request, error.localizedDescription, to: connection)
      }
    }
  }

  /// The access level another Mac asked for on behalf of one of its AIs: lowers what this
  /// request sees, never raises it (the engine's `_cap`).
  @TaskLocal static var cap: String?

  private struct Refused: LocalizedError {
    let errorDescription: String?
    init(_ message: String) { errorDescription = message }
  }

  private func engine(_ args: [String], _ device: Device, input: String? = nil) async throws -> JSON {
    let brain = Brain.shared
    let cap = Self.cap.map { ["--_cap", $0] } ?? []
    return try await brain.engine.run(args + ["--_client", device.client] + cap + brain.guardArgs, input: input, as: JSON.self)
  }

  private func answer(_ method: String, _ p: JSON, _ device: Device, _ session: Session) async throws -> JSON {
    let brain = Brain.shared
    switch method {
    case "hello":
      // The phone sends the name its owner gave it, such as "Galaxy S23"; keep the list current.
      if let name = p["name"]?.string?.trimmingCharacters(in: .whitespacesAndNewlines), !name.isEmpty,
        name != device.name, let i = devices.firstIndex(where: { $0.id == device.id })
      {
        devices[i].name = String(name.prefix(60))
        saveDevices()
      }
      // Every address the phone may use, so it learns new ones, such as Tailscale's, when it connects.
      await refreshRemote()
      return [
        "protocol": JSON(Self.protocolVersion), "mac": JSON(Host.current().localizedName ?? "Mac"), "platform": "mac",
        "vault": JSON(brain.vault?.name), "device": settings(device), "style": style(),
        "addresses": .array(Self.addresses().map(JSON.string)),
      ]
    case "home":
      let notes = try await engine(["notes", "list"], device).array ?? []
      var counts: [String: JSON] = [:]
      for note in notes { if let t = note["type"]?.string { counts[t] = JSON((counts[t]?.int ?? 0) + 1) } }
      return [
        "notes": .object(counts), "proposals": JSON(brain.proposals.count),
        "conflicts": JSON(brain.conflicts.count), "requests": JSON(device.requests == "off" ? 0 : brain.permissions.pending.count),
        "chats": JSON(brain.chat.items.count), "vault": JSON(brain.vault?.name),
      ]
    case "snapshot":
      // Home and Atlas in one engine run: notes, map, links and sections, plus the Mac's counts.
      var snap = try await engine(["snapshot"], device)
      if case .object(var o) = snap {
        o["proposals"] = JSON(brain.proposals.count)
        o["conflicts"] = JSON(brain.conflicts.count)
        o["requests"] = JSON(device.requests == "off" ? 0 : brain.permissions.pending.count)
        o["chats"] = JSON(brain.chat.items.count)
        o["vault"] = JSON(brain.vault?.name)
        snap = .object(o)
      }
      return snap
    case "notes.batch":
      guard let paths = p["paths"]?.array?.compactMap(\.string), !paths.isEmpty else { return [] }
      let list = String(decoding: JSON.array(paths.prefix(200).map(JSON.string)).data(), as: UTF8.self)
      return try await engine(["notes", "read-many", "--paths", list], device)
    case "notes.list":
      return try await engine(["notes", "list"] + (p["type"]?.string.map { ["--type", $0] } ?? []), device)
    case "notes.read":
      guard let path = p["path"]?.string else { throw Refused("Choose a note.") }
      return try await engine(["notes", "read", "--path", path] + (p["section"]?.string.map { ["--section", $0] } ?? []), device)
    case "search":
      guard let query = p["query"]?.string, !query.isEmpty else { return [] }
      let limit = min(max(p["limit"]?.int ?? 30, 1), 30)
      return try await engine(
        ["search", "--query", query, "--limit", String(limit)] + (p["note_type"]?.string.map { ["--note_type", $0] } ?? []), device)
    case "map":
      return try await engine(["map", "read"], device)
    case "atlas":
      // Links and topic sections for the phone's Atlas views, filtered to what it may see.
      return [
        "links": try await engine(["atlas", "links"], device),
        "sections": try await engine(["atlas", "sections"], device),
      ]
    case "memory.add":
      guard device.changes != "read" else { throw Refused("This phone can read memories only. Change that on your Mac in Settings › Devices.") }
      guard let claim = p["claim"]?.string?.trimmingCharacters(in: .whitespacesAndNewlines), !claim.isEmpty else {
        throw Refused("Write the memory first.")
      }
      let fact: JSON = ["category": p["category"] ?? "knowledge", "topic": p["topic"] ?? "", "claim": .string(claim)]
      let facts = String(decoding: JSON.array([fact]).data(), as: UTF8.self)
      return try await write(device) {
        try await self.engine(["reconcile", "--source-ai", "phone", "--facts", facts, "--review", "true"], device)
      }
    case "note.edit":
      guard device.changes != "read" else { throw Refused("This phone can read memories only.") }
      guard let path = p["path"]?.string, let content = p["content"]?.string else { throw Refused("Nothing to save.") }
      var args = ["upsert", "--target-path", path, "--source-ai", "phone", "--reason", "Edited on \(device.name)", "--review", "true"]
      if let base = p["base"]?.string { args += ["--base-sha256", base] }
      return try await write(device) { try await self.engine(args + ["--content-stdin"], device, input: content) }
    case "proposals.list":
      let all = try await engine(["proposals", "list"], device).array ?? []
      let shown = device.approve ? all : all.filter { $0["source_ai"]?.string == "phone" }
      return .array(shown)
    case "proposals.review":
      guard device.approve else { throw Refused("Approving from this phone is off. Turn it on in Settings › Devices on your Mac.") }
      guard let id = p["id"]?.string, let approve = p["approve"]?.bool else { throw Refused("Choose a change.") }
      let result = try await brain.engine.run(["proposals", approve ? "approve" : "reject", "--id", id] + brain.guardArgs, as: JSON.self)
      await brain.refresh()
      return result
    case "requests.list":
      return requests(for: device)
    case "requests.answer":
      guard device.requests == "answer" else { throw Refused("Answering from this phone is off. Turn it on in Settings › Devices on your Mac.") }
      guard let id = p["id"]?.string, let allow = p["allow"]?.bool, let signature = p["signature"]?.string,
        brain.permissions.pending.contains(where: { $0.id == id })
      else { throw Refused("This request was already answered or has expired.") }
      let note = p["note"]?.string ?? ""
      let signed = "editr-answer|\(id)|\(allow ? "allow" : "deny")|\(note)"
      guard Self.verify(signed, signature: signature, key: device.answerKey) else {
        throw Refused("The answer wasn't confirmed with your fingerprint or face on the phone.")
      }
      brain.permissions.answer(id, allow: allow, note: note)
      return ["answered": true]
    case "requests.explain":
      guard device.requests != "off", let id = p["id"]?.string else { throw Refused("Choose a request.") }
      brain.permissions.explain(id)
      return ["explaining": true]
    case "requests.dismiss":
      guard device.requests == "answer", let id = p["id"]?.string else { throw Refused("Choose a request.") }
      brain.permissions.answer(id, allow: nil)
      return ["dismissed": true]
    case "chats.list":
      guard device.chat != "off" else { return [] }
      return .array(brain.chat.items.map(chatSummary))
    case "chat.read":
      guard device.chat != "off" else { throw Refused("Chats are off for this phone.") }
      guard let item = chatItem(p["chat"]?.string) else { throw Refused("That chat was closed on your Mac.") }
      let after = p["after"]?.int ?? 0
      let posts = item.room.posts.filter { $0.id > after }
      session.sent[item.id] = item.room.posts.last?.id ?? 0
      return ["chat": chatSummary(item), "posts": .array(posts.map(Self.post))]
    case "chat.say":
      guard device.chat == "post" else { throw Refused("This phone can read chats but not post. Change that on your Mac in Settings › Devices.") }
      guard let item = chatItem(p["chat"]?.string) else { throw Refused("That chat was closed on your Mac.") }
      let text = p["text"]?.string?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
      let photos = try Self.photos(p["photos"]?.array ?? [])
      guard !text.isEmpty || !photos.isEmpty else { throw Refused("Write a message first.") }
      if !item.room.live { item.room.start(onAir: WavRRoom.startsOnAir) }
      if item.council.on {
        guard photos.isEmpty else { throw Refused("The council reads words only. Send photos in Solo or Group.") }
        guard !item.council.running else { throw Refused("The council is still answering. Wait for it, then ask again.") }
        item.council.ask(text)
      } else if !item.room.say(text, files: photos, spoken: p["spoken"]?.bool == true) {
        throw Refused("Couldn't post that message. It may be too long, or the chat has too many files.")
      }
      return ["posted": true]
    case "chat.thumbnail":
      // Only a picture in this chat: a phone can't fetch other files by their hash.
      guard device.chat != "off" else { throw Refused("Chats are off for this phone.") }
      guard let item = chatItem(p["chat"]?.string), let hash = p["sha256"]?.string,
        let picture = item.room.posts.lazy.flatMap(\.files).first(where: { $0.sha256 == hash && $0.kind == .picture })
      else { throw Refused("That picture isn't in this chat.") }
      guard let data = ChatFiles.picture(picture, side: Self.thumbnailSide) else { throw Refused("That picture isn't on your Mac any more.") }
      return ["sha256": .string(hash), "jpeg": .string(data.base64EncodedString())]
    case "chat.new":
      guard device.chat == "post" else { throw Refused("This phone can't start chats.") }
      let item = brain.chat.open()
      if !item.room.live {
        item.room.start(onAir: WavRRoom.startsOnAir)
        if ChatMode.forNewChats == .solo { item.room.setSolo(true) }
      }
      return chatSummary(item)
    case "chat.mode":
      // "mode" is solo, group or council; phones from before Solo send "council" alone.
      let wanted = p["mode"]?.string.flatMap(ChatMode.init(rawValue:)) ?? p["council"]?.bool.map { $0 ? ChatMode.council : .group }
      guard device.chat == "post", let item = chatItem(p["chat"]?.string), let mode = wanted else {
        throw Refused("Choose a chat.")
      }
      guard !item.council.running else { throw Refused("The council is still answering. Wait for it, then change the mode.") }
      guard mode != .council || item.room.computerUse == .off else { throw Refused("Turn Computer Use off first: the council can't use your Mac.") }
      if !item.room.live { item.room.start(onAir: WavRRoom.startsOnAir) }
      item.mode = mode
      return chatSummary(item)
    case "chat.level":
      guard device.chat == "post", let item = chatItem(p["chat"]?.string), let level = p["level"]?.int else {
        throw Refused("Choose a chat.")
      }
      guard item.mode == .solo else { throw Refused("The effort slider is for Solo chats.") }
      item.room.setSoloLevel(level)
      return chatSummary(item)
    case "chat.members":
      guard device.chat != "off", let item = chatItem(p["chat"]?.string) else { throw Refused("That chat was closed on your Mac.") }
      return await members(item)
    case "chat.count", "chat.add", "chat.remove", "chat.allow", "chat.member", "chat.lead", "chat.onair", "chat.close":
      guard device.chat == "post" else { throw Refused("This phone can read chats but not change them. Change that on your Mac in Settings › Devices.") }
      guard let item = chatItem(p["chat"]?.string) else { throw Refused("That chat was closed on your Mac.") }
      let room = item.room
      if !room.live && method != "chat.close" { room.start(onAir: WavRRoom.startsOnAir) }
      let name = p["name"]?.string ?? ""
      switch method {
      case "chat.count":
        guard let kind = p["kind"]?.string, let count = p["count"]?.int, let fresh = await fresh(kind) else {
          throw Refused("That AI isn't available on your Mac.")
        }
        room.setCount(kind, count, fresh: fresh)
      case "chat.add":
        guard let kind = p["kind"]?.string, let engine = await fresh(kind, model: p["model"]?.string) else {
          throw Refused("That AI isn't available on your Mac.")
        }
        room.addSeat(engine)
      case "chat.remove": room.remove(name)
      case "chat.allow": room.allow(name)
      case "chat.lead": room.lead(name)
      case "chat.onair": p["on"]?.bool == true ? room.goOnAir() : room.goOffAir()
      case "chat.close":
        brain.chat.close(item)
        return ["closed": true]
      default:
        guard let member = room.members.first(where: { $0.name.caseInsensitiveCompare(name) == .orderedSame }) else {
          throw Refused("\(name) isn't in this chat any more.")
        }
        if let model = p["model"]?.string {
          room.setModel(member.name, model)
        } else if case .command(_, _, let effort, let search) = member.engine {
          room.update(member.name, effort: p["effort"]?.string ?? effort, search: p["search"]?.bool ?? search)
        }
      }
      return await members(item)
    case "computer.state":
      guard device.computerAccess != "off" else { throw Refused(Self.computerOff) }
      return await computerState(for: device, chat: chatItem(p["chat"]?.string), modes: true)
    case "computer.stop":
      guard device.computerAccess != "off" else { throw Refused(Self.computerOff) }
      UsRSession.shared.stop("You pressed Stop on \(device.name).")
      return await computerState(for: device, chat: nil, modes: false)
    case "computer.mode", "computer.pause", "computer.resume", "computer.say", "computer.answer":
      guard device.computerAccess == "control", device.chat == "post" else {
        throw Refused("This phone can't control Computer Use. Change that on your Mac in Settings › Devices.")
      }
      let usr = UsRSession.shared
      switch method {
      case "computer.mode":
        guard let item = chatItem(p["chat"]?.string) else { throw Refused("That chat was closed on your Mac.") }
        guard let mode = p["mode"]?.string.flatMap(UsRMode.init(rawValue:)), UsRMode.allCases.contains(mode) else {
          throw Refused("Choose a Computer Use mode.")
        }
        if !item.room.live { item.room.start(onAir: WavRRoom.startsOnAir) }
        let localLoaded = mode == .hybrid || mode == .onDevice ? await UsRDriver.model() != nil : true
        if let problem = mode.problem(hasDriver: !item.room.drivers(for: mode).isEmpty, localLoaded: localLoaded) { throw Refused(problem) }
        guard !item.council.on || mode == .off else { throw Refused("Switch the chat to Group first: the council can't use your Mac.") }
        item.room.computerUse = mode
        return await computerState(for: device, chat: item, modes: true)
      case "computer.pause": usr.pause()
      case "computer.resume": usr.resume()
      case "computer.say":
        guard let item = chatItem(p["chat"]?.string) else { throw Refused("That chat was closed on your Mac.") }
        let text = p["text"]?.string?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        guard !text.isEmpty else { throw Refused("Write a message first.") }
        if !item.room.live { item.room.start(onAir: WavRRoom.startsOnAir) }
        // Said aloud in the phone's Live: marked as speech, as Live on the Mac does.
        if p["spoken"]?.bool == true {
          item.room.sayLive(text)
        } else if !item.room.steer(text) {
          throw Refused("Couldn't post that message. It may be too long.")
        }
        return ["posted": true]
      default:
        guard let id = p["id"]?.string, let reply = p["answer"]?.string, let signature = p["signature"]?.string,
          let pending = usr.pending, pending.id.uuidString == id
        else { throw Refused("This request was already answered.") }
        let answers: [String: UsRSession.Answer] = ["once": .once, "chat": .chat, "deny": .deny]
        guard let answer = answers[reply] else { throw Refused("Choose Allow or Deny.") }
        guard Self.verify(Self.computerAnswerText(id, reply), signature: signature, key: device.answerKey) else {
          throw Refused("The answer wasn't confirmed with your fingerprint or face on the phone.")
        }
        usr.respond(answer)
      }
      return await computerState(for: device, chat: nil, modes: false)
    // Rename and delete, as the chat list's menu on the Mac does. A saved chat goes to the Trash,
    // where it can still be recovered; an open chat that was never saved just closes.
    case "chat.rename", "chat.delete", "saved.rename", "saved.delete":
      guard device.chat == "post" else { throw Refused("This phone can read chats but not change them. Change that on your Mac in Settings › Devices.") }
      let open: ChatHub.Item?
      let savedID: String?
      if method.hasPrefix("chat.") {
        guard let item = chatItem(p["chat"]?.string) else { throw Refused("That chat was closed on your Mac.") }
        open = item
        savedID = item.room.chatID
      } else {
        guard let id = p["id"]?.string, !id.isEmpty else { throw Refused("Choose a chat.") }
        open = brain.chat.items.first { $0.room.chatID == id }
        savedID = id
      }
      if method.hasSuffix(".rename") {
        let title = p["title"]?.string?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        guard !title.isEmpty else { throw Refused("Give the chat a name.") }
        if let savedID {
          _ = try await brain.engine.run(["chats", "rename", "--id", savedID, "--title", title] + brain.guardArgs, as: JSON.self)
        }
        open?.room.chatTitle = title
        await brain.chats.reload()
        return ["renamed": true]
      }
      if let savedID {
        _ = try await brain.engine.run(["chats", "delete", "--id", savedID] + brain.guardArgs, as: JSON.self)
      }
      if let open {
        open.room.stop()
        brain.chat.close(open)
      }
      await brain.chats.reload()
      return ["deleted": true]
    case "saved.continue":
      guard device.chat == "post", let id = p["id"]?.string else { throw Refused("Choose a chat.") }
      let content = try await brain.engine.run(["chats", "read", "--id", id] + brain.guardArgs, as: SavedChatContent.self)
      brain.chat.resume(content)
      guard let item = brain.chat.current else { throw Refused("Couldn't continue that chat.") }
      return chatSummary(item)
    case "saved.list":
      guard device.chat != "off" else { return [] }
      return try await brain.engine.run(["chats", "list"] + brain.guardArgs, as: JSON.self)
    case "saved.read":
      guard device.chat != "off", let id = p["id"]?.string else { throw Refused("Choose a chat.") }
      return try await brain.engine.run(["chats", "read", "--id", id] + brain.guardArgs, as: JSON.self)
    default:
      throw Refused("This version of EditR on your Mac doesn't know “\(method)”. Update EditR on your Mac.")
    }
  }

  /// Run a phone's change: staged for review, and applied at once for a phone with full access.
  private func write(_ device: Device, _ change: () async throws -> JSON) async throws -> JSON {
    let brain = Brain.shared
    let before = Set(brain.proposals.map(\.id))
    var result = try await change()
    await brain.refresh()
    if device.changes == "full" {
      let mine = brain.proposals.filter { !before.contains($0.id) && $0.source_ai == "phone" }
      for proposal in mine {
        _ = try await brain.engine.run(["proposals", "approve", "--id", proposal.id] + brain.guardArgs, as: JSON.self)
      }
      if !mine.isEmpty { await brain.refresh() }
      if case .object(var o) = result {
        o["applied"] = JSON(mine.count)
        result = .object(o)
      }
    }
    return result
  }

  // MARK: A chat's AIs, as beside a chat on the Mac

  /// What a new AI of this kind starts as: Set Up AIs' model and effort (or the model chosen),
  /// web search as Settings says new AIs have it. Nil when that AI isn't on this Mac.
  private func fresh(_ kind: String, model: String? = nil) async -> WavRRoom.Member.Engine? {
    let mixr = Brain.shared.mixr
    if mixr.tools.isEmpty { await mixr.load() }
    switch kind {
    case "claude", "codex", "gemini":
      guard let tool = mixr.tools.first(where: { $0.kind.rawValue == kind }) else { return nil }
      let engine: MixRMember.Engine = tool.kind == .claude ? .claude : tool.kind == .codex ? .codex : .gemini
      let set = mixr.roster.first { $0.engine == engine }
      return .command(kind: tool.kind, model: model ?? set?.model ?? "", effort: set?.effort ?? "", search: MixRMember.searchesByDefault)
    case "apple":
      return SystemLanguageModel.default.isAvailable ? .apple : nil
    default:
      guard kind.hasPrefix("lmstudio:") else { return nil }
      return .lmStudio(model: model ?? String(kind.dropFirst("lmstudio:".count)))
    }
  }

  /// Everyone in a chat, the AIs that can join it, and how to invite AI chats.
  private func members(_ item: ChatHub.Item) async -> JSON {
    let room = item.room
    let mixr = Brain.shared.mixr
    if mixr.tools.isEmpty { await mixr.load() }
    let lmModels = await LMStudio.models()
    func modelList(_ kind: AICommand.Kind) -> JSON {
      .array(WavRModels.list(kind).map { ["slug": .string($0.slug), "name": .string($0.name)] })
    }
    let people: [JSON] = room.participants.map { who in
      var row: [String: JSON] = [
        "name": .string(who.name), "onDevice": JSON(who.onDevice), "hosted": JSON(who.hosted), "posts": JSON(who.posts),
        "typing": JSON(room.typing.contains(who.name)), "listening": JSON(room.stayTuned && who.listening),
        "leads": JSON(item.council.on && room.members.first?.id == who.id),
      ]
      if let member = room.members.first(where: { $0.id == who.id }) {
        switch member.engine {
        case .command(let kind, let model, let effort, let search):
          row["member"] = [
            "kind": .string(kind.rawValue), "model": .string(model), "effort": .string(effort), "search": JSON(search),
            "models": modelList(kind), "efforts": .array(MixRCatalog.efforts(for: MixRMember(member.engine)).map(JSON.string)),
          ]
        case .lmStudio(let model):
          row["member"] = ["kind": .string(member.engine.kind), "model": .string(model), "models": .array(lmModels.map { ["slug": .string($0), "name": .string($0)] })]
        case .apple:
          row["member"] = ["kind": "apple"]
        }
      }
      return .object(row)
    }
    var kinds: [JSON] = []
    var addable: [JSON] = []
    for tool in mixr.tools {
      let name = tool.kind == .gemini ? "Gemini" : tool.kind == .codex ? "Codex" : "Claude"
      kinds.append(["key": .string(tool.kind.rawValue), "title": .string(name), "onDevice": false, "count": JSON(room.count(of: tool.kind.rawValue))])
      addable.append(["key": .string(tool.kind.rawValue), "title": .string(name), "models": modelList(tool.kind)])
    }
    if SystemLanguageModel.default.isAvailable {
      kinds.append(["key": "apple", "title": "Apple Intelligence", "onDevice": true, "count": JSON(room.count(of: "apple"))])
    }
    for model in lmModels {
      let engine = WavRRoom.Member.Engine.lmStudio(model: model)
      kinds.append(["key": .string(engine.kind), "title": .string(WavRRoom.Member.baseName(engine)), "onDevice": true, "count": JSON(room.count(of: engine.kind))])
    }
    return [
      "chat": chatSummary(item), "people": .array(people), "kinds": .array(kinds), "addable": .array(addable),
      "maxSeats": JSON(WavRRoom.maxSeats), "onAir": JSON(room.onAir), "invite": .string(room.onAir ? room.invite : ""),
      "removed": .array(room.removed.map(JSON.string)), "lmStudio": JSON(!lmModels.isEmpty),
    ]
  }

  // MARK: Computer Use

  private static let computerOff = "Computer Use is off for this phone. Turn it on in Settings › Devices on your Mac."
  /// The exact text a phone's answer key signs to answer a Computer Use approval.
  static func computerAnswerText(_ id: String, _ answer: String) -> String { "editr-computer|\(id)|\(answer)" }
  /// The approval's screenshot, small enough for a phone, made once per approval.
  private var approvalPicture: (id: UUID, jpeg: String?)?

  /// What Computer Use is doing, for a phone: the step, the approval waiting with its
  /// screenshot, and the latest steps. With `modes`, which modes the chat can use now.
  private func computerState(for device: Device, chat: ChatHub.Item?, modes: Bool) async -> JSON {
    let usr = UsRSession.shared
    var state: [String: JSON] = [
      "access": .string(device.computerAccess), "busy": JSON(usr.isBusy), "acting": JSON(usr.acting),
      "paused": JSON(usr.paused), "stopReason": JSON(usr.stopReason),
      "steps": .array(usr.log.suffix(12).map { JSON.string($0.text) }),
      "active": .array(Brain.shared.chat.items.filter { $0.room.computerUse != .off }.map { .string($0.id.uuidString) }),
    ]
    if let pending = usr.pending, device.computerAccess == "control" {
      if approvalPicture?.id != pending.id { approvalPicture = (pending.id, pending.picture.flatMap(Self.phonePicture)) }
      var approval: [String: JSON] = [
        "id": .string(pending.id.uuidString), "title": .string(pending.title), "step": .string(pending.step),
        "message": .string(pending.message), "picture": JSON(approvalPicture?.jpeg),
      ]
      if case .confirm = pending.kind { approval["once"] = true }
      state["approval"] = .object(approval)
    }
    if let chat {
      state["chat"] = .string(chat.id.uuidString)
      state["mode"] = .string(chat.room.computerUse.rawValue)
      if modes {
        let localLoaded = await UsRDriver.model() != nil
        state["modes"] = .array(
          UsRMode.allCases.map { mode in
            let problem = chat.council.on && mode != .off
              ? "Switch the chat to Group first." : mode.problem(hasDriver: !chat.room.drivers(for: mode).isEmpty, localLoaded: localLoaded)
            return ["id": .string(mode.rawValue), "title": .string(mode.title), "detail": .string(mode.detail), "problem": JSON(problem)]
          })
      }
    }
    return .object(state)
  }
  /// A screenshot as a JPEG at most 900 points wide, base64.
  nonisolated static func phonePicture(_ data: Data) -> String? {
    guard let source = CGImageSourceCreateWithData(data as CFData, nil),
      let image = CGImageSourceCreateThumbnailAtIndex(
        source, 0,
        [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceThumbnailMaxPixelSize: 900] as CFDictionary)
    else { return nil }
    let out = NSMutableData()
    guard let destination = CGImageDestinationCreateWithData(out, "public.jpeg" as CFString, 1, nil) else { return nil }
    CGImageDestinationAddImage(destination, image, [kCGImageDestinationLossyCompressionQuality: 0.6] as CFDictionary)
    guard CGImageDestinationFinalize(destination) else { return nil }
    return (out as Data).base64EncodedString()
  }

  private func chatItem(_ id: String?) -> ChatHub.Item? {
    Brain.shared.chat.items.first { $0.id.uuidString == id }
  }
  private func chatSummary(_ item: ChatHub.Item) -> JSON {
    [
      "id": .string(item.id.uuidString), "title": .string(item.title), "council": JSON(item.council.on),
      "live": JSON(item.live), "onAir": JSON(item.room.onAir), "busy": JSON(item.busy),
      "members": .array(item.room.participants.map { .string($0.name) }),
      "typing": .array(item.room.typing.sorted().map(JSON.string)),
      "latest": JSON(item.room.posts.last?.id ?? 0), "computerUse": .string(item.room.computerUse.rawValue),
      // Solo: the mode, the slider's stops (lowest effort first) and where it is.
      "mode": .string(item.mode.rawValue),
      "levels": .array(ChatLevels.shared.stops.enumerated().map { index, stop in
        JSON.object(["name": .string(stop.name), "effort": .string(stop.effort),
          "word": .string(ChatLevels.word(for: index, of: ChatLevels.shared.stops.count))])
      }),
      "level": item.room.soloLevel.map { JSON($0) } ?? .null,
      "levelStart": JSON(ChatLevels.shared.startLevel),
      "solo": .string(item.room.soloMember?.name ?? ""),
      // The saved chat this is, if any: the phone lists it once, and says what Delete does.
      "saved": JSON(item.room.chatID != nil),
      "savedId": .string(item.room.chatID ?? ""),
      // Nothing said and not saved: the Mac's chat list leaves it out, and so does the phone's.
      "untouched": JSON(item.room.transcript.isEmpty && item.room.chatID == nil),
      // What the chat shows in orange under its posts, such as an AI app's own error.
      "issue": .string(item.room.issue),
    ]
  }
  private static func post(_ p: WavRRoom.Post) -> JSON {
    var post: [String: JSON] = [
      "id": JSON(p.id), "sender": .string(p.sender), "message": .string(p.message), "date": JSON(p.date), "kind": .string(p.kind.rawValue),
    ]
    if p.isSpoken { post["spoken"] = true }
    // What each file is; a phone asks for a picture's thumbnail with chat.thumbnail.
    if !p.files.isEmpty {
      post["attachments"] = .array(p.files.map {
        ["name": .string($0.name), "kind": .string($0.kind.rawValue), "size": JSON($0.size), "sha256": .string($0.sha256)]
      })
    }
    return .object(post)
  }
  /// The long side of a picture's thumbnail on a phone, in pixels.
  static let thumbnailSide = 480
  /// A phone sends at most this many photos with one message.
  static let photosPerMessage = 4
  /// Photos a phone sent with a message: base64 pictures, kept like any chat file. Anything
  /// that isn't a picture is refused.
  static func photos(_ list: [JSON]) throws -> [ChatAttachment] {
    guard list.count <= photosPerMessage else { throw Refused("Send at most \(photosPerMessage) photos with one message.") }
    return try list.enumerated().map { index, photo in
      guard let encoded = photo["data"]?.string, let data = Data(base64Encoded: encoded) else {
        throw Refused("A photo didn't arrive whole. Try sending it again.")
      }
      let name = photo["name"]?.string?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
      let attachment = try ChatFiles.add(data, name: name.isEmpty ? "Photo \(index + 1).jpg" : name)
      guard attachment.kind == .picture else { throw Refused("\(attachment.name) isn't a picture. Phones can send photos only.") }
      return attachment
    }
  }
  private func requests(for device: Device) -> JSON {
    guard device.requests != "off" else { return [] }
    return .array(
      Brain.shared.permissions.pending.map { r in
        [
          "id": .string(r.id), "app": .string(r.app), "appName": .string(PermissionCenter.appName(r.app)),
          "tool": .string(r.tool), "title": .string(r.title), "detail": .string(r.detail), "cwd": .string(r.cwd),
          "received": JSON(r.received), "deadline": JSON(r.deadline), "explanation": JSON(r.explanation),
          "explaining": JSON(r.explaining), "dismissed": JSON(r.dismissed),
        ]
      })
  }
  private func settings(_ d: Device) -> JSON {
    [
      "id": .string(d.id), "name": .string(d.name), "changes": .string(d.changes), "approve": JSON(d.approve),
      "chat": .string(d.chat), "requests": .string(d.requests), "computer": .string(d.computerAccess),
      "level": JSON(Brain.shared.config?.clients?[d.client] ?? "personal"),
    ]
  }
  private func style() -> JSON {
    let defaults = UserDefaults.standard
    return [
      "style": JSON(defaults.string(forKey: "style") ?? "native"),
      "appearance": JSON(defaults.string(forKey: "appearance") ?? "System"),
      "accent": accentJSON(defaults),
      "sansHeadings": JSON(defaults.bool(forKey: "folioSansHeadings")),
    ]
  }
  /// The colour of the style in use: Bloom keeps its own, apart from Native's.
  private func accentJSON(_ defaults: UserDefaults) -> JSON {
    let key = defaults.string(forKey: "style") == "bloom" ? "bloomRGB" : "accentRGB"
    return defaults.object(forKey: key) == nil ? .null : JSON(defaults.integer(forKey: key))
  }

  /// Check an answer signed by the phone's answer key (ECDSA P-256 with SHA-256, DER).
  static func verify(_ message: String, signature: String, key: String) -> Bool {
    guard let raw = Data(base64Encoded: key), let sig = Data(base64Encoded: signature),
      let publicKey = SecKeyCreateWithData(
        raw as CFData,
        [kSecAttrKeyType: kSecAttrKeyTypeECSECPrimeRandom, kSecAttrKeyClass: kSecAttrKeyClassPublic] as CFDictionary, nil)
    else { return false }
    return SecKeyVerifySignature(publicKey, .ecdsaSignatureMessageX962SHA256, Data(message.utf8) as CFData, sig as CFData, nil)
  }

  // MARK: Pairing

  /// Show a pairing code for five minutes. Turns phone connections on.
  func beginPairing() {
    if !enabled { enabled = true }
    let code = String(format: "%08d", Int.random(in: 0..<100_000_000))
    pairing = Pairing(code: code, expires: .now.addingTimeInterval(300))
  }
  func endPairing() {
    if let waiting = pairing?.waiting, let session = sessions[waiting.session] {
      fail(waiting.request, "Pairing was cancelled on the Mac.", to: session.connection)
    }
    pairing = nil
  }
  /// What the pairing QR code holds: where to find this Mac, its key, and the code.
  var pairingLink: String? {
    guard let pairing, !macFingerprint.isEmpty else { return nil }
    var c = URLComponents()
    c.scheme = "editr"
    c.host = "pair"
    c.queryItems = [
      .init(name: "v", value: "\(Self.protocolVersion)"), .init(name: "n", value: Host.current().localizedName ?? "Mac"),
      .init(name: "h", value: Self.addresses().joined(separator: ",")), .init(name: "p", value: "\(Self.port)"),
      .init(name: "fp", value: macFingerprint), .init(name: "c", value: pairing.code), .init(name: "os", value: "mac"),
    ]
    return c.string
  }
  /// This Mac's local name and IPv4 addresses, for phones that can't find it by Bonjour. Addresses
  /// that work away from home (Tailscale's or another VPN's) come last, after the local ones.
  static func addresses() -> [String] {
    var result: [String] = []
    if let local = Host.current().names.first(where: { $0.hasSuffix(".local") }) { result.append(local) }
    for (address, _) in interfaces() where !result.contains(address) { result.append(address) }
    for remote in remoteAddresses() where !result.contains(remote.address) { result.append(remote.address) }
    if let name = tailscaleName, !result.contains(name) { result.append(name) }
    return result
  }

  /// IPv4 addresses with their interface, such as ("192.168.1.20", "en0") or ("100.101.102.103", "utun4").
  nonisolated static func interfaces() -> [(address: String, interface: String)] {
    var result: [(String, String)] = []
    var list: UnsafeMutablePointer<ifaddrs>?
    guard getifaddrs(&list) == 0, let first = list else { return result }
    defer { freeifaddrs(list) }
    for entry in sequence(first: first, next: { $0.pointee.ifa_next }) {
      let flags = Int32(entry.pointee.ifa_flags)
      guard let addr = entry.pointee.ifa_addr, addr.pointee.sa_family == UInt8(AF_INET),
        flags & IFF_UP != 0, flags & IFF_LOOPBACK == 0
      else { continue }
      var host = [CChar](repeating: 0, count: Int(NI_MAXHOST))
      if getnameinfo(addr, socklen_t(addr.pointee.sa_len), &host, socklen_t(host.count), nil, 0, NI_NUMERICHOST) == 0 {
        let text = String(decoding: host.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }, as: UTF8.self)
        let name = String(cString: entry.pointee.ifa_name)
        if !result.contains(where: { $0.0 == text }) { result.append((text, name)) }
      }
    }
    return result
  }

  /// An address phones can use away from home: Tailscale's, or another VPN tunnel's.
  struct RemoteAddress: Equatable {
    let address: String
    let tailscale: Bool
  }
  /// Tailscale gives each device an address in 100.64.0.0/10 on a tunnel (utun) interface; any
  /// other address on a tunnel interface belongs to some other VPN.
  nonisolated static func remoteAddresses(_ list: [(address: String, interface: String)] = interfaces()) -> [RemoteAddress] {
    list.filter { $0.interface.hasPrefix("utun") }.map { entry in
      let parts = entry.address.split(separator: ".").compactMap { Int($0) }
      let tailscale = parts.count == 4 && parts[0] == 100 && (64...127).contains(parts[1])
      return RemoteAddress(address: entry.address, tailscale: tailscale)
    }
  }
  /// This Mac's Tailscale name (MagicDNS), such as "studio.tail1234.ts.net", once looked up.
  @Published private(set) var tailscaleName: String?
  /// Away-from-home addresses, refreshed when Settings › Devices opens and when a phone connects.
  @Published private(set) var remote: [RemoteAddress] = []
  static var tailscaleName: String? { MainActor.assumeIsolated { Brain.shared.companion.tailscaleName } }

  /// Look up Tailscale's name for this Mac with its command-line tool, when Tailscale is installed.
  func refreshRemote() async {
    remote = Self.remoteAddresses()
    guard remote.contains(where: \.tailscale) else {
      tailscaleName = nil
      return
    }
    let tools = ["/Applications/Tailscale.app/Contents/MacOS/Tailscale", "/opt/homebrew/bin/tailscale", "/usr/local/bin/tailscale"]
    guard let tool = tools.first(where: { FileManager.default.isExecutableFile(atPath: $0) }) else { return }
    tailscaleName = await Task.detached { () -> String? in
      let p = Process()
      p.executableURL = URL(fileURLWithPath: tool)
      p.arguments = ["status", "--json", "--peers=false"]
      // Tailscale's Mac app opens its window when another app launches it, unless told to act
      // as its command-line tool.
      p.environment = ProcessInfo.processInfo.environment.merging(["TAILSCALE_BE_CLI": "1"]) { _, new in new }
      let out = Pipe()
      p.standardOutput = out
      p.standardError = FileHandle.nullDevice
      guard (try? p.run()) != nil else { return nil }
      let data = out.fileHandleForReading.readDataToEndOfFile()
      p.waitUntilExit()
      guard let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
        let me = json["Self"] as? [String: Any], let name = me["DNSName"] as? String, !name.isEmpty
      else { return nil }
      return name.hasSuffix(".") ? String(name.dropLast()) : name
    }.value
  }

  private func pair(_ request: JSON, _ p: JSON, _ session: Session) {
    guard var pairing, pairing.expires > .now else {
      return fail(request, "Pairing isn't open. On the Mac you're connecting to, open Settings › Devices and choose Pair a Phone or Mac.", to: session.connection)
    }
    guard p["code"]?.string?.filter(\.isNumber) == pairing.code else {
      pairing.misses += 1
      self.pairing = pairing.misses >= 10 ? nil : pairing
      return fail(
        request,
        pairing.misses >= 10
          ? "Too many wrong codes. On the Mac, choose Pair a Phone or Mac again."
          : "That code doesn't match the one on your Mac.",
        to: session.connection)
    }
    guard let answerKey = p["answerKey"]?.string, Data(base64Encoded: answerKey)?.count == 65 else {
      return fail(request, "This device didn't send an answer key.", to: session.connection)
    }
    guard pairing.waiting == nil else { return fail(request, "Another device is pairing. Try again in a moment.", to: session.connection) }
    let isMac = p["kind"]?.string == "mac"
    let name = String((p["name"]?.string ?? (isMac ? "Mac" : "Android phone")).prefix(60))
    pairing.waiting = .init(
      session: ObjectIdentifier(session.connection), request: request, name: name,
      model: String((p["model"]?.string ?? "").prefix(60)), fingerprint: session.fingerprint, answerKey: answerKey,
      number: Self.pairingNumber(mac: macFingerprint, phone: session.fingerprint), isMac: isMac)
    self.pairing = pairing
  }
  /// The owner checked the number on both screens and chose Pair.
  func confirmPairing() async {
    guard let waiting = pairing?.waiting, let session = sessions[waiting.session] else { return }
    devices.removeAll { $0.fingerprint == waiting.fingerprint }
    var device = Device(
      id: UUID().uuidString.lowercased(), name: waiting.name, model: waiting.model, fingerprint: waiting.fingerprint,
      answerKey: waiting.answerKey, paired: .now, lastSeen: .now)
    if waiting.isMac {
      // Another Mac reads and takes copies; it changes nothing here, chats or answers requests.
      device.kind = "mac"
      device.changes = "read"
      device.chat = "off"
      device.requests = "off"
    }
    devices.append(device)
    saveDevices()
    // A new device sees normal and personal memories until the owner says otherwise, and gets
    // notes as saved, whatever detail level AIs get.
    await setLevel(device, "personal")
    _ = try? await Brain.shared.engine.execute(["detail", "set", "--client", device.client, "--level", "standard"])
    session.deviceID = device.id
    connected.insert(device.id)
    pairing = nil
    reply(waiting.request, ["paired": true, "device": settings(device), "mac": JSON(Host.current().localizedName ?? "Mac"), "platform": "mac"], to: session.connection)
  }

  // MARK: Owner's settings

  func update(_ device: Device) {
    guard let i = devices.firstIndex(where: { $0.id == device.id }) else { return }
    devices[i] = device
    saveDevices()
    broadcast("device") { d, _ in d.id == device.id ? self.settings(d) : nil }
    broadcast("requests") { d, _ in d.id == device.id ? self.requests(for: d) : nil }
    computerChanged()
  }
  func setLevel(_ device: Device, _ level: String) async {
    let brain = Brain.shared
    do {
      try await brain.engine.execute(["access", "set", "--client", device.client, "--level", level])
      await brain.refresh()
      broadcast("device") { d, _ in d.id == device.id ? self.settings(d) : nil }
      broadcast("vault") { _, _ in ["changed": true] }
    } catch {
      issue = error.localizedDescription
    }
  }
  /// Forget a phone: it can't connect again until it pairs anew, and it wipes what it kept.
  func remove(_ device: Device) async {
    broadcast("revoked") { d, _ in d.id == device.id ? ["reason": "Removed on the Mac"] : nil }
    for session in sessions.values where session.deviceID == device.id { session.connection.cancel() }
    devices.removeAll { $0.id == device.id }
    connected.remove(device.id)
    saveDevices()
    _ = try? await Brain.shared.engine.execute(["access", "remove", "--client", device.client])
    await Brain.shared.refresh()
  }

  // MARK: Events

  private func watch() {
    let brain = Brain.shared
    watching = [
      brain.permissions.$pending.removeDuplicates().sink { [weak self] _ in
        // @Published sends before the value changes; read it on the next turn.
        DispatchQueue.main.async {
          MainActor.assumeIsolated { self?.broadcast("requests") { d, _ in self?.requests(for: d) } }
        }
      },
      brain.$notes.dropFirst().sink { [weak self] _ in
        DispatchQueue.main.async {
          MainActor.assumeIsolated { self?.broadcast("vault") { _, _ in ["changed": true] } }
        }
      },
      brain.$proposals.dropFirst().sink { [weak self] _ in
        DispatchQueue.main.async {
          MainActor.assumeIsolated { self?.broadcast("proposals") { _, _ in ["changed": true] } }
        }
      },
      brain.chat.objectWillChange.debounce(for: .milliseconds(150), scheduler: DispatchQueue.main).sink { [weak self] _ in
        MainActor.assumeIsolated { self?.chatsChanged() }
      },
      UsRSession.shared.objectWillChange.debounce(for: .milliseconds(250), scheduler: DispatchQueue.main).sink { [weak self] _ in
        MainActor.assumeIsolated { self?.computerChanged() }
      },
    ]
  }
  /// Phones that may follow Computer Use get its state as it changes.
  private func computerChanged() {
    let phones = devices.filter { $0.computerAccess != "off" && !$0.isMac }
    guard !phones.isEmpty, sessions.values.contains(where: { session in phones.contains { $0.id == session.deviceID } }) else { return }
    Task {
      var states: [String: JSON] = [:]
      for device in phones { states[device.id] = await computerState(for: device, chat: nil, modes: false) }
      broadcast("computer") { d, _ in states[d.id] }
    }
  }
  private func chatsChanged() {
    let items = Brain.shared.chat.items
    broadcast("chats") { d, _ in d.chat == "off" ? nil : .array(items.map(self.chatSummary)) }
    for item in items {
      broadcast("chat") { d, session in
        guard d.chat != "off" else { return nil }
        let last = session.sent[item.id] ?? item.room.posts.last.map { max(0, $0.id - 1) } ?? 0
        let fresh = item.room.posts.filter { $0.id > last }
        guard !fresh.isEmpty else { return nil }
        session.sent[item.id] = fresh.last?.id
        return ["chat": .string(item.id.uuidString), "posts": .array(fresh.map(Self.post))]
      }
    }
  }
}
