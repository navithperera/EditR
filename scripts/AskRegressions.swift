import Foundation

/// Questions from connected apps: the owner decides, one ID runs once, limits hold and nothing
/// survives turning it off. The AI is a stand-in and the port stays closed.
@MainActor func askRegressions() async throws {
  let suite = "editr-asks-" + UUID().uuidString
  let defaults = UserDefaults(suiteName: suite)!
  defer { defaults.removePersistentDomain(forName: suite) }
  final class Count { var runs = 0 }
  let count = Count()
  let center = AskCenter(
    defaults: defaults,
    models: { [.init(id: "claude:opus", name: "Claude Opus", local: false), .init(id: "apple", name: "Apple Intelligence", local: true)] },
    look: {},
    run: { question in
      count.runs += 1
      if question.message.contains("SLOW") { try await Task.sleep(for: .seconds(60)) }
      if question.message.contains("FAIL") { throw EngineFailure(message: "Claude Code: not signed in") }
      return (question.model ?? "auto", "\(question.message.utf8.count) bytes")
    })
  // `precondition` takes no throwing expression.
  func check(_ passed: Bool, _ line: Int = #line) { precondition(passed, "Line \(line)") }
  func request(_ value: JSON, now: Date = .now) throws -> JSON {
    try JSONDecoder().decode(JSON.self, from: center.receive(value.data(), now: now))
  }
  func send(_ id: String, _ app: String, _ message: String, model: String? = nil, now: Date = .now) throws -> JSON {
    try request(["action": "ask", "id": .string(id), "sender": .string(app), "model": JSON(model), "message": .string(message)], now: now)
  }
  func settled(_ id: String, _ app: String, _ message: String, model: String? = nil) async throws -> JSON {
    for _ in 0..<200 {
      let reply = try send(id, app, message, model: model)
      if reply["state"]?.string != "running" { return reply }
      try await Task.sleep(for: .milliseconds(10))
    }
    preconditionFailure("The question never finished")
  }
  func id() -> String { UUID().uuidString.lowercased() }

  // Off until the owner turns it on.
  check(try send(id(), "App", "Hello")["error"] != nil && !center.on)
  center.turn(on: true, listen: false)

  // The list waits until EditR has looked for its models.
  check(try request(["action": "models"])["state"]?.string == "looking")
  try await Task.sleep(for: .milliseconds(50))
  let list = try request(["action": "models"])
  precondition(list["limit"]?.int == AskCenter.messageLimit)
  precondition(list["models"]?.array?.last == ["id": "apple", "name": "Apple Intelligence", "place": "this computer"])

  // The owner decides, and one ID runs once.
  let long = String(repeating: "é\n\"", count: 6000)
  precondition(long.utf8.count == AskCenter.messageLimit)
  let one = id()
  check(try send(one, "Spectralyzer", long, model: "claude:opus")["state"]?.string == "waiting")
  check(try send(one, "Spectralyzer", long, model: "claude:opus")["state"]?.string == "waiting")
  precondition(center.waiting.count == 1 && center.waiting[0].name == "Claude Opus" && center.waiting[0].message == long)
  precondition(count.runs == 0)
  center.decide(center.waiting[0].id, .once)
  let done = try await settled(one, "Spectralyzer", long, model: "claude:opus")
  precondition(done == ["state": "done", "model": "claude:opus", "text": "24000 bytes"])
  check(try send(one, "Spectralyzer", long, model: "claude:opus") == done && count.runs == 1)
  check(try send(one, "Other", long, model: "claude:opus")["error"] != nil)
  check(try send(one, "Spectralyzer", "Another", model: "claude:opus")["error"] != nil)

  // Once means once; a declined question never runs.
  let declined = id()
  check(try send(declined, "Spectralyzer", "Hello")["state"]?.string == "waiting")
  let waiting = center.waiting[0].id
  center.decide(waiting, .decline)
  center.decide(waiting, .once)
  check(try send(declined, "Spectralyzer", "Hello")["state"]?.string == "declined" && count.runs == 1)

  // Always covers that app only, is remembered and can be taken back. Errors are passed on once.
  _ = try send(id(), "Spectralyzer", "One")
  center.decide(center.waiting[0].id, .always)
  precondition(defaults.stringArray(forKey: AskCenter.allowedKey) == ["Spectralyzer"])
  let failing = id()
  check(try send(failing, "spectralyzer", "FAIL")["state"]?.string == "running")
  check(try await settled(failing, "spectralyzer", "FAIL")["error"]?.string == "Claude Code: not signed in")
  let ran = count.runs
  check(try await settled(failing, "spectralyzer", "FAIL")["error"] != nil && count.runs == ran)
  check(try send(id(), "Another app", "Two")["state"]?.string == "waiting")
  center.forget("Spectralyzer")
  check(try send(id(), "Spectralyzer", "Three")["state"]?.string == "waiting")

  // Nobody answers: it ends after five minutes and its ID never runs.
  let late = id(), now = Date.now
  _ = try send(late, "App", "Hello", now: now)
  let lateID = center.waiting.last!.id
  center.decide(lateID, .once, now: now.addingTimeInterval(301))
  check(try send(late, "App", "Hello", now: now.addingTimeInterval(302))["error"]?.string?.contains("five minutes") == true)
  check(try send(late, "App", "Hello", now: now.addingTimeInterval(302 + 600))["error"]?.string?.contains("has ended") == true)
  precondition(count.runs == ran && center.waiting.isEmpty)

  // Limits.
  check(try send("bad", "App", "Hello")["error"] != nil)
  check(try send(id(), "App", "Hello", model: "claude:gone")["error"] != nil)
  check(try send(id(), "A\nB", "Hello")["error"] != nil)
  for hidden in ["Ap\u{200B}p", "Ap\u{AD}p", "\u{202E}ppA", "Ap\u{A0}p", "Ap\u{3164}p", "Ap\u{2800}p"] {
    check(try send(id(), hidden, "Hello")["error"]?.string == "Invalid request")
  }
  // At the end of a name they are cut off, so the app is known by what the owner sees.
  let trimmed = id()
  check(try send(trimmed, "Trimmed\u{A0}", "Hello")["state"]?.string == "waiting" && center.waiting.last?.app == "Trimmed")
  center.decide(center.waiting.last!.id, .decline)
  check(AskCenter.plain("Café – Notes") && AskCenter.plain("アプリ"))
  check(AskCenter.engine("gemini:any") == nil)
  check(try send(id(), "App", " \n")["error"] != nil)
  check(try send(id(), "App", String(repeating: "x", count: AskCenter.messageLimit + 1))["error"] != nil)
  let slow = id()
  _ = try send(slow, "App", "SLOW")
  center.decide(center.waiting[0].id, .once)
  // Two at a time from one app, however it writes its name.
  check(try send(id(), "app", "Hello")["state"]?.string == "waiting")
  check(try send(id(), "APP", "Hello")["error"]?.string?.contains("already has 2") == true)
  for i in 2..<AskCenter.most { check(try send(id(), "App \(i)", "Hello")["state"]?.string == "waiting") }
  check(try send(id(), "One more", "Hello")["error"]?.string?.contains("Too many") == true)

  // Turning it off ends everything, for good.
  center.turn(on: false, listen: false)
  precondition(center.questions.isEmpty)
  center.turn(on: true, listen: false)
  check(try send(slow, "App", "SLOW")["error"]?.string?.contains("has ended") == true)
}
