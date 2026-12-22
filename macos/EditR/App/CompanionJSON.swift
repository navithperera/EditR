import Foundation

/// A JSON value for the companion protocol and for engine replies passed through to a phone.
enum JSON: Codable, Sendable, Equatable, ExpressibleByDictionaryLiteral, ExpressibleByArrayLiteral,
  ExpressibleByStringLiteral, ExpressibleByBooleanLiteral, ExpressibleByIntegerLiteral, ExpressibleByNilLiteral
{
  case null
  case bool(Bool)
  case number(Double)
  case string(String)
  case array([JSON])
  case object([String: JSON])

  init(from decoder: Decoder) throws {
    let c = try decoder.singleValueContainer()
    if c.decodeNil() {
      self = .null
    } else if let b = try? c.decode(Bool.self) {
      self = .bool(b)
    } else if let n = try? c.decode(Double.self) {
      self = .number(n)
    } else if let s = try? c.decode(String.self) {
      self = .string(s)
    } else if let a = try? c.decode([JSON].self) {
      self = .array(a)
    } else {
      self = .object(try c.decode([String: JSON].self))
    }
  }
  func encode(to encoder: Encoder) throws {
    var c = encoder.singleValueContainer()
    switch self {
    case .null: try c.encodeNil()
    case .bool(let b): try c.encode(b)
    case .number(let n):
      if n.rounded() == n, abs(n) < 1e15 { try c.encode(Int64(n)) } else { try c.encode(n) }
    case .string(let s): try c.encode(s)
    case .array(let a): try c.encode(a)
    case .object(let o): try c.encode(o)
    }
  }
  init(dictionaryLiteral elements: (String, JSON)...) {
    self = .object(Dictionary(elements, uniquingKeysWith: { _, last in last }))
  }
  init(arrayLiteral elements: JSON...) { self = .array(elements) }
  init(stringLiteral value: String) { self = .string(value) }
  init(booleanLiteral value: Bool) { self = .bool(value) }
  init(integerLiteral value: Int) { self = .number(Double(value)) }
  init(nilLiteral: ()) { self = .null }
  init(_ value: String?) { self = value.map(JSON.string) ?? .null }
  init(_ value: Int) { self = .number(Double(value)) }
  init(_ value: Bool) { self = .bool(value) }
  init(_ date: Date) { self = .string(date.formatted(.iso8601)) }

  subscript(key: String) -> JSON? {
    if case .object(let o) = self { return o[key] }
    return nil
  }
  var string: String? { if case .string(let s) = self { s } else { nil } }
  var bool: Bool? { if case .bool(let b) = self { b } else { nil } }
  var int: Int? { if case .number(let n) = self { Int(exactly: n) } else { nil } }
  var array: [JSON]? { if case .array(let a) = self { a } else { nil } }

  func data() -> Data {
    let encoder = JSONEncoder()
    encoder.outputFormatting = .withoutEscapingSlashes
    return (try? encoder.encode(self)) ?? Data("null".utf8)
  }
}

/// Consume the state changes already observed for chat updates. Never create a
/// timer, a push subscription, or a log of the owner's activity.
struct LongChatTurns {
  private var active: [UUID: (start: Date, last: Int)] = [:]
  mutating func retain(_ ids: Set<UUID>) { active = active.filter { ids.contains($0.key) } }
  mutating func finished(id: UUID, busy: Bool, last: Int, reply: Bool, now: Date = .now) -> Bool {
    if busy {
      if active[id] == nil { active[id] = (now,last) }
      return false
    }
    guard let turn = active.removeValue(forKey: id) else { return false }
    return reply && last > turn.last && now.timeIntervalSince(turn.start) >= 30
  }
}
