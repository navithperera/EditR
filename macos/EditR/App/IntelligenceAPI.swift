import Foundation
import FoundationModels
import Network
import Security

/// Lets other apps on this Mac use the AI models EditR runs here, through the OpenAI-style API most
/// apps already support: `GET /v1/models` and `POST /v1/chat/completions`.
///
/// It listens on the loopback interface only, so nothing outside this Mac can reach it, and every
/// request needs the owner's key. It offers Apple Intelligence and LM Studio's models, not Claude,
/// Codex or Gemini: those run on the owner's own plans. It never adds memories to a request, and
/// keeps none of what apps send.
@MainActor final class IntelligenceAPI: ObservableObject {
  static let shared = IntelligenceAPI()
  static let enabledKey = "intelligenceAPI"
  static let defaultModelKey = "intelligenceAPIModel"
  nonisolated static let port: UInt16 = 47821
  /// The model name that means the one chosen in Settings.
  nonisolated static let anyModel = "editr"
  nonisolated static let appleModel = "apple-intelligence"

  @Published private(set) var listening = false
  @Published private(set) var issue = ""
  @Published private(set) var key = ""
  @Published private(set) var lastUsed: Date?
  /// The port in use, for the regression tests' server.
  private(set) var boundPort: UInt16 = 0

  typealias Models = @MainActor () async -> [String]
  /// The model's whole answer, as an OpenAI chat completion.
  typealias Answer = @MainActor (_ model: String, _ body: [String: Any]) async throws -> [String: Any]
  private let requestedPort: UInt16
  private let keyFile: URL
  private let models: Models
  private let answer: Answer
  private var listener: NWListener?
  private var active: [ObjectIdentifier: Task<Void, Never>] = [:]
  nonisolated static let most = 4

  init(port: UInt16 = IntelligenceAPI.port, keyFile: URL = IntelligenceAPI.savedKey,
    models: @escaping Models = IntelligenceAPI.available, answer: @escaping Answer = IntelligenceAPI.reply) {
    self.requestedPort = port
    self.keyFile = keyFile
    self.models = models
    self.answer = answer
  }
  var address: String { "http://127.0.0.1:\(Self.port)/v1" }

  // MARK: The key

  nonisolated static var savedKey: URL {
    let base = ProcessInfo.processInfo.environment["EDITR_SUPPORT_DIR"].map { URL(fileURLWithPath: $0) }
      ?? FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("EditR")
    return base.appendingPathComponent("API").appendingPathComponent("key")
  }
  /// Make a new key. Apps using the old one stop working at once.
  func renewKey() {
    var bytes = [UInt8](repeating: 0, count: 32)
    guard SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes) == errSecSuccess else {
      issue = "EditR couldn't make a key."
      return
    }
    let new = "editr-" + bytes.map { String(format: "%02x", $0) }.joined()
    do {
      let folder = keyFile.deletingLastPathComponent()
      try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
      // Readable by the owner only, from the start.
      try? FileManager.default.removeItem(at: keyFile)
      guard FileManager.default.createFile(atPath: keyFile.path, contents: Data(new.utf8), attributes: [.posixPermissions: 0o600]) else {
        throw EngineFailure(message: "The key file couldn't be written.")
      }
      key = new
    } catch { issue = "EditR couldn't save its key: \(error.localizedDescription)" }
  }

  // MARK: Listening

  func open() { if UserDefaults.standard.bool(forKey: Self.enabledKey) { start() } }
  func start() {
    guard listener == nil else { return }
    issue = ""
    key = (try? String(contentsOf: keyFile, encoding: .utf8)) ?? ""
    if !key.hasPrefix("editr-") || key.utf8.count < 40 { renewKey() }
    guard !key.isEmpty else { return }
    let parameters = NWParameters.tcp
    parameters.allowLocalEndpointReuse = true
    parameters.requiredInterfaceType = .loopback
    parameters.requiredLocalEndpoint = .hostPort(host: .ipv4(.loopback), port: NWEndpoint.Port(rawValue: requestedPort) ?? .any)
    do {
      let listener = try NWListener(using: parameters)
      listener.stateUpdateHandler = { [weak self, weak listener] state in
        MainActor.assumeIsolated {
          guard let self, let listener, self.listener === listener else { return }
          switch state {
          case .ready:
            self.boundPort = listener.port?.rawValue ?? 0
            self.listening = true
          case .failed(let error), .waiting(let error):
            self.stop()
            self.issue = "Other apps can't connect: \(error.localizedDescription)"
          default: break
          }
        }
      }
      listener.newConnectionHandler = { [weak self] connection in
        MainActor.assumeIsolated { if let self { self.accept(connection) } else { connection.cancel() } }
      }
      self.listener = listener
      listener.start(queue: .main)
    } catch { issue = "Other apps can't connect: \(error.localizedDescription)" }
  }
  func stop() {
    listener?.cancel()
    listener = nil
    listening = false
    for task in active.values { task.cancel() }
    active = [:]
  }

  private func accept(_ connection: NWConnection) {
    let id = ObjectIdentifier(connection)
    // Room for a few that wait for their answer, plus some still sending.
    guard active.count < Self.most * 4 else { connection.cancel(); return }
    connection.stateUpdateHandler = { [weak self] state in
      MainActor.assumeIsolated {
        switch state {
        case .failed, .cancelled: self?.active.removeValue(forKey: id)?.cancel()
        default: break
        }
      }
    }
    active[id] = Task { [weak self] in
      let deadline = Task {
        try await Task.sleep(for: .seconds(15))
        connection.cancel()
      }
      let request = await Self.read(connection)
      deadline.cancel()
      if let self, !Task.isCancelled {
        let response = await self.respond(to: request)
        if !Task.isCancelled { await Self.send(response, on: connection) }
      }
      connection.cancel()
    }
    connection.start(queue: .main)
  }
  private static func read(_ connection: NWConnection) async -> Request {
    var data = Data()
    while true {
      let next: Data? = await withCheckedContinuation { done in
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65_536) { chunk, _, _, _ in done.resume(returning: chunk) }
      }
      guard let next, !next.isEmpty else { return .refused(400, "The request ended early.") }
      data.append(next)
      let request = Request.parse(data)
      if request != .incomplete { return request }
    }
  }
  private static func send(_ data: Data, on connection: NWConnection) async {
    await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
      connection.send(content: data, contentContext: .finalMessage, isComplete: true, completion: .contentProcessed { _ in done.resume() })
    }
  }

  // MARK: Requests

  /// One HTTP/1.1 request, read as far as this server needs.
  enum Request: Equatable {
    case incomplete
    case refused(Int, String)
    case ready(method: String, path: String, headers: [String: String], body: Data)

    nonisolated static let longestHead = 16 << 10
    nonisolated static let longestBody = 1 << 20
    nonisolated static func parse(_ data: Data) -> Request {
      guard let end = data.range(of: Data("\r\n\r\n".utf8)) else {
        return data.count > longestHead ? .refused(431, "The request's headers are too long.") : .incomplete
      }
      guard end.lowerBound - data.startIndex <= longestHead, let head = String(data: data[..<end.lowerBound], encoding: .utf8) else {
        return .refused(431, "The request's headers are too long.")
      }
      let lines = head.components(separatedBy: "\r\n")
      let first = lines[0].split(separator: " ")
      guard first.count == 3, first[2].hasPrefix("HTTP/1.") else { return .refused(400, "That isn't an HTTP request.") }
      var headers: [String: String] = [:]
      for line in lines.dropFirst() {
        guard let colon = line.firstIndex(of: ":") else { return .refused(400, "A header is malformed.") }
        let name = line[..<colon].lowercased()
        // A repeated length or key could be read two ways.
        guard headers[name] == nil || !["content-length", "authorization", "host"].contains(name) else { return .refused(400, "A header is repeated.") }
        headers[name] = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
      }
      guard headers["transfer-encoding"] == nil else { return .refused(411, "Send the request with a Content-Length.") }
      let length = headers["content-length"].map { Int($0) ?? -1 } ?? 0
      guard length >= 0 else { return .refused(400, "The Content-Length is invalid.") }
      guard length <= longestBody else { return .refused(413, "Keep the request under 1 MB.") }
      let body = data[end.upperBound...]
      guard body.count >= length else { return .incomplete }
      let path = first[1].split(separator: "?", maxSplits: 1).first.map(String.init) ?? "/"
      return .ready(method: String(first[0]), path: path, headers: headers, body: Data(body.prefix(length)))
    }
  }

  private var answering = 0
  func respond(to request: Request) async -> Data {
    guard case .ready(let method, let path, let headers, let body) = request else {
      if case .refused(let status, let why) = request { return Self.failure(status, why) }
      return Self.failure(400, "The request ended early.")
    }
    // A web page that points its own name at this Mac still sends that name.
    let host = headers["host"]?.split(separator: ":").first.map { $0.lowercased() } ?? ""
    guard ["127.0.0.1", "localhost"].contains(host) else { return Self.failure(403, "Connect to 127.0.0.1.") }
    guard Self.same(headers["authorization"] ?? "", "Bearer " + key) else {
      return Self.failure(401, "Use the key from EditR's Settings › Connected AIs.")
    }
    lastUsed = .now
    switch (method, path) {
    case ("GET", "/v1/models"):
      let names = await models()
      return Self.json(200, ["object": "list", "data": (names.isEmpty ? [] : [Self.anyModel] + names).map {
        ["id": $0, "object": "model", "created": 0, "owned_by": "editr"] as [String: Any]
      }])
    case ("POST", "/v1/chat/completions"):
      guard let ask = try? JSONSerialization.jsonObject(with: body) as? [String: Any],
        let messages = ask["messages"] as? [[String: Any]], !messages.isEmpty
      else { return Self.failure(400, "Send JSON with a list of messages.") }
      guard answering < Self.most else { return Self.failure(429, "EditR is answering other requests. Try again soon.") }
      answering += 1
      defer { answering -= 1 }
      let names = await models()
      let wanted = ask["model"] as? String ?? Self.anyModel
      let chosen = UserDefaults.standard.string(forKey: Self.defaultModelKey) ?? ""
      let model = wanted == Self.anyModel ? (names.contains(chosen) ? chosen : names.first ?? "") : wanted
      guard names.contains(model) else {
        return Self.failure(404, names.isEmpty ? "No model on this Mac is available. Turn on Apple Intelligence, or open LM Studio."
          : "There's no model called \(wanted). Available: \(([Self.anyModel] + names).joined(separator: ", ")).")
      }
      do {
        let reply = try await answer(model, ask)
        return ask["stream"] as? Bool == true ? Self.stream(reply) : Self.json(200, reply)
      } catch let refusal as Refusal {
        return Self.failure(refusal.status, refusal.why)
      } catch { return Self.failure(502, error.localizedDescription) }
    case (_, "/v1/models"), (_, "/v1/chat/completions"): return Self.failure(405, "That method isn't supported here.")
    default: return Self.failure(404, "EditR offers /v1/models and /v1/chat/completions.")
    }
  }
  struct Refusal: Error { let status: Int; let why: String }

  /// Compare without stopping at the first difference, so timing says nothing about the key.
  nonisolated static func same(_ a: String, _ b: String) -> Bool {
    let (a, b) = (Array(a.utf8), Array(b.utf8))
    guard a.count == b.count else { return false }
    return zip(a, b).reduce(UInt8(0)) { $0 | ($1.0 ^ $1.1) } == 0
  }

  // MARK: Responses

  private static func http(_ status: Int, _ type: String, _ body: Data) -> Data {
    let reason = HTTPURLResponse.localizedString(forStatusCode: status)
    let head = "HTTP/1.1 \(status) \(reason)\r\nContent-Type: \(type)\r\nContent-Length: \(body.count)\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    return Data(head.utf8) + body
  }
  static func json(_ status: Int, _ value: [String: Any]) -> Data {
    http(status, "application/json", (try? JSONSerialization.data(withJSONObject: value, options: [.withoutEscapingSlashes])) ?? Data("{}".utf8))
  }
  static func failure(_ status: Int, _ why: String) -> Data {
    json(status, ["error": ["message": why, "type": status < 500 ? "invalid_request_error" : "server_error", "code": NSNull()] as [String: Any]])
  }
  /// For apps that ask for a stream: the finished answer as one event, then the end marker.
  static func stream(_ reply: [String: Any]) -> Data {
    var event = reply
    event["object"] = "chat.completion.chunk"
    event["usage"] = nil
    event["choices"] = (reply["choices"] as? [[String: Any]] ?? []).map { choice in
      var choice = choice
      var delta = choice["message"] as? [String: Any] ?? [:]
      // A streamed tool call carries its place in the list.
      if let calls = delta["tool_calls"] as? [[String: Any]] {
        delta["tool_calls"] = calls.enumerated().map { $1.merging(["index": $0]) { old, _ in old } }
      }
      choice["message"] = nil
      choice["delta"] = delta
      return choice
    }
    let data = (try? JSONSerialization.data(withJSONObject: event, options: [.withoutEscapingSlashes])) ?? Data("{}".utf8)
    return http(200, "text/event-stream", Data("data: ".utf8) + data + Data("\n\ndata: [DONE]\n\n".utf8))
  }

  // MARK: The models

  static func available() async -> [String] {
    let apple = SystemLanguageModel.default.isAvailable ? [appleModel] : []
    return apple + (await LMStudio.models())
  }
  static func reply(_ model: String, _ body: [String: Any]) async throws -> [String: Any] {
    guard model != appleModel else {
      let text = try await apple(body)
      return [
        "id": "chatcmpl-" + UUID().uuidString.lowercased(), "object": "chat.completion", "created": Int(Date.now.timeIntervalSince1970),
        "model": model, "choices": [["index": 0, "message": ["role": "assistant", "content": text], "finish_reason": "stop"] as [String: Any]],
      ]
    }
    // LM Studio speaks the same format, so the request goes to it as the app wrote it.
    var body = body
    body["model"] = model
    body["stream"] = false
    body["stream_options"] = nil
    var request = URLRequest(url: LMStudio.base.appendingPathComponent("chat/completions"))
    request.httpMethod = "POST"
    request.timeoutInterval = 300
    request.setValue("application/json", forHTTPHeaderField: "Content-Type")
    request.httpBody = try JSONSerialization.data(withJSONObject: body)
    let (data, response) = try await LocalModels.shared.completion(request, model: model)
    let reply = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
    guard (response as? HTTPURLResponse)?.statusCode == 200, let reply else {
      let why = (reply?["error"] as? [String: Any])?["message"] as? String ?? reply?["error"] as? String
      throw Refusal(status: 502, why: why ?? "LM Studio didn't answer.")
    }
    return reply
  }
  /// The system messages, and the rest of the conversation as one prompt.
  static func conversation(_ body: [String: Any]) throws -> (system: String, prompt: String) {
    guard (body["tools"] as? [Any] ?? []).isEmpty else { throw Refusal(status: 400, why: "Apple Intelligence can't use tools here. Choose an LM Studio model.") }
    var system: [String] = []
    var turns: [(role: String, text: String)] = []
    for message in body["messages"] as? [[String: Any]] ?? [] {
      let text: String
      if let plain = message["content"] as? String {
        text = plain
      } else if let parts = message["content"] as? [[String: Any]] {
        guard parts.allSatisfy({ $0["type"] as? String == "text" }) else {
          throw Refusal(status: 400, why: "Apple Intelligence reads text only here. Choose an LM Studio model that sees pictures.")
        }
        text = parts.compactMap { $0["text"] as? String }.joined(separator: "\n")
      } else { throw Refusal(status: 400, why: "A message has no text.") }
      switch message["role"] as? String {
      case "system", "developer": system.append(text)
      case "user": turns.append(("User", text))
      case "assistant": turns.append(("Assistant", text))
      default: throw Refusal(status: 400, why: "A message's role isn't supported.")
      }
    }
    guard let last = turns.last, last.role == "User" else { throw Refusal(status: 400, why: "The last message has to come from the user.") }
    guard turns.count > 1 else { return (system.joined(separator: "\n\n"), last.text) }
    let earlier = turns.dropLast().map { "\($0.role): \($0.text)" }.joined(separator: "\n\n")
    return (system.joined(separator: "\n\n"), "Conversation so far:\n\(earlier)\n\nReply to the user's latest message:\n\(last.text)")
  }
  private static func apple(_ body: [String: Any]) async throws -> String {
    let (system, prompt) = try conversation(body)
    do {
      let session = system.isEmpty ? LanguageModelSession() : LanguageModelSession(instructions: system)
      let limit = (body["max_completion_tokens"] ?? body["max_tokens"]) as? Int
      let options = GenerationOptions(temperature: (body["temperature"] as? Double).map { min(max($0, 0), 2) }, maximumResponseTokens: limit.map { max(1, $0) })
      return try await session.respond(to: prompt, options: options).content
    } catch let error as LanguageModelSession.GenerationError {
      throw Refusal(status: 400, why: "Apple Intelligence couldn't answer: \(error.localizedDescription)")
    }
  }
}
