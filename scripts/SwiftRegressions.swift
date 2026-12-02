import Foundation
import Combine
import CryptoKit
import SwiftUI

@main struct SwiftRegressions {
  @MainActor static func main() async throws {
    // Phones: the Mac shows the same pairing number as EditR for Android, and an answer from a
    // phone counts only when its answer key signed exactly that answer.
    precondition(CompanionServer.pairingNumber(mac: String(repeating: "aa", count: 32), phone: String(repeating: "bb", count: 32)) == "134459")
    let answerKey = P256.Signing.PrivateKey()
    let allowed = "editr-answer|r1|allow|"
    let signature = try answerKey.signature(for: Data(allowed.utf8)).derRepresentation.base64EncodedString()
    let phoneKey = answerKey.publicKey.x963Representation.base64EncodedString()
    precondition(CompanionServer.verify(allowed, signature: signature, key: phoneKey))
    precondition(!CompanionServer.verify("editr-answer|r1|deny|", signature: signature, key: phoneKey))
    precondition(!CompanionServer.verify(allowed, signature: signature, key: P256.Signing.PrivateKey().publicKey.x963Representation.base64EncodedString()))
    // Away from home: Tailscale's addresses are 100.64.0.0/10 on a tunnel; other tunnels are some VPN.
    let remote = CompanionServer.remoteAddresses([
      (address: "100.101.1.2", interface: "utun3"), (address: "10.8.0.2", interface: "utun5"),
      (address: "192.168.1.20", interface: "en0"), (address: "100.200.1.1", interface: "utun6"),
    ])
    precondition(remote == [
      .init(address: "100.101.1.2", tailscale: true), .init(address: "10.8.0.2", tailscale: false),
      .init(address: "100.200.1.1", tailscale: false),
    ])
    typealias Organizer = MemoryOrganizerService
    precondition(Organizer.sentences("Captained Team 7 in March. We built a model and placed second.") == 2)
    precondition(Organizer.sentences("Uses Vim. Yes.") == 0)
    let parsed = Organizer.items("## Profile\n**Uses Vim.**\n- [2021-02-03] Joined the club.")
    precondition(parsed.map(\.text) == ["Uses Vim.", "Joined the club."] && parsed[1].date == "2021-02-03")
    for status in ["not", "no", "left", "joined", "former"] {
      for (a,b) in [("Lumen Studio", "\(status) Lumen Studio"), ("\(status) Lumen Studio", "Lumen Studio")] {
        precondition(!Organizer.covers(a, b, about: "Profile"))
      }
    }
    let fact = ExtractedFact(itemNumber: 1, kind: .person, subject: "Alex", claim: "Alex draws.",
      section: .other, date: "2021", related: [])
    precondition(Organizer.checkedDate(fact, in: "In 2021 Alex started drawing.").date == "2021")
    var other = fact
    other.kind = .profile
    other.subject = "Profile"
    other.claim = "Uses Vim."
    let people = Organizer.personFacts([fact, other], names: ["Alex Rios"],
      item: .init(section: "People", text: "Alex Rios draws. The owner uses Vim."))
    precondition(people.map(\.claim) == ["Alex draws.", "Uses Vim."])
    precondition(people.map(\.subject) == ["Alex Rios", "Profile"] && people[1].kind == .profile)
    precondition(Organizer.titleLines("+sources:\n+- unknown assistant\n+- custom-ai\n+confidence: known\n+- Uses Vim.")
      == ["Added: - Uses Vim."])
    do {
      let _: String? = try await Organizer.optional { throw CancellationError() }
      preconditionFailure("Swallowed cancellation")
    } catch is CancellationError {}
    var preview = ViewResult<String>()
    let old = preview.begin("A")
    let current = preview.begin("B")
    preview.finish(old, value: "stale diff")
    precondition(preview.result(for: "B") == nil)
    preview.finish(current, value: "B diff")
    precondition(preview.result(for: "A") == nil && preview.result(for: "B") == "B diff")
    var search = ViewResult<[String]>()
    let previous = search.begin("one")
    search.finish(previous, value: ["one"])
    precondition(search.result(for: "two") == nil)
    let failed = search.begin("two")
    search.finish(failed, value: nil)
    search.finish(previous, value: ["stale"])
    precondition(search.result(for: "two") == nil)
    let plan = TimelineDetail.RestorePlan(trash: ["journal/a.md", "projects/b.md"], expected_state: "hash")
    precondition(plan.message.contains("journal/a.md\nprojects/b.md"))

    // Each statement in the outline carries its provenance for the app to show.
    let outline = try JSONDecoder().decode(
      OutlineData.self,
      from: Data(
        #"{"version":"v","pending":false,"related":[],"history":[],"groups":[{"heading":"Overview","statements":[{"text":"Placed second.","source":"gemini · learned 2026-10","tag":{"source":"gemini","learned":"2026-10","effective":null,"sensitivity":null,"verified":false,"other":[]},"evidence":[{"key":"k","statement":"Placed second.","source":"gemini","captured":"2026-11-26","conversation":"Prep","excerpt":"we came second"}]}]}]}"#
          .utf8))
    let statement = outline.groups[0].statements[0]
    precondition(statement.tag?.source == "gemini" && statement.evidence?.first?.excerpt == "we came second")

    let engine = EditrEngineClient(executable: URL(fileURLWithPath: CommandLine.arguments[1]))
    let root = URL(fileURLWithPath: CommandLine.arguments[2])
    let original = root.appendingPathComponent("old")
    let brain = Brain(engine: engine)
    try await engine.execute(["vault", "init", "--path", original.path])
    await brain.refresh()
    let doc = NoteDocument()
    doc.path = "journal/draft.md"
    doc.scope = brain.guardArgs
    doc.loaded = true
    try await engine.execute(["notes", "write", "--path", doc.path, "--content-stdin"], input: "external")
    doc.edit("unsaved", brain)
    let flushed = await brain.flushDrafts(recover: false)
    precondition(!flushed && !doc.rejection.isEmpty && doc.text == "unsaved")
    precondition(brain.drafts.values.first === doc)
    doc.rebase(on: "external", merged: "external plus draft")
    precondition(doc.base == "external".sha256 && doc.dirty)
    let next = root.appendingPathComponent("next")
    brain.change(["vault", "init", "--path", next.path])
    for _ in 0..<400 where brain.vault?.path != next.path {
      try await Task.sleep(for: .milliseconds(15))
    }
    precondition(brain.vault?.path.hasSuffix("/next") == true && brain.drafts.isEmpty)
    let written = try String(contentsOf: original.appendingPathComponent(doc.path), encoding: .utf8)
    precondition(written == "external plus draft")
    doc.edit("discard me", brain)
    doc.discard(brain)
    let cleared = await brain.flushDrafts(recover: false)
    precondition(cleared && !doc.dirty)
    // MixR: the strongest member leads, a ready council stops early, and the lead changes only
    // with consensus held for `inertia` reviews and after the cooldown.
    func member(_ name: String, challenge: Bool = false, ready: Bool = false, fails: Bool = false) -> FakeSeat {
      FakeSeat(name: name) { prompt in
        if fails { throw AICommand.Failure("offline") }
        if prompt.hasPrefix("You lead") && prompt.contains("final answer") { return "Final from \(name)" }
        if prompt.hasPrefix("You lead") { return "Draft by \(name)\nASKS: check facts" }
        return "\(name) adds a point.\n{\"score\": \(challenge ? 2 : 4), \"challenge\": \(challenge), \"ready\": \(ready)}"
      }
    }
    var quick = MixRBudget()
    quick.mode = .rounds
    quick.rounds = 3
    let agreed = await MixRCouncil(
      seats: [member("A"), member("B", ready: true), member("C", ready: true)], budget: quick,
      leadership: .init()
    ).run(question: "Q")
    precondition(agreed.answer == "Final from A" && agreed.rounds == 1 && agreed.stoppedBy == "consensus")
    precondition(agreed.leaders == ["A"] && agreed.events.contains { $0.role == .member && $0.speaker == "B" })
    var longer = quick
    longer.rounds = 4
    let revolt = await MixRCouncil(
      seats: [member("A"), member("B", challenge: true), member("C", challenge: true)], budget: longer,
      leadership: .init(cooldown: 0, inertia: 2)
    ).run(question: "Q")
    precondition(revolt.leaders == ["A", "B"], "\(revolt.leaders)")
    precondition(revolt.events.first { $0.text.contains("takes over") }?.round == 2)
    let patient = await MixRCouncil(
      seats: [member("A"), member("B", challenge: true), member("C", challenge: true)], budget: longer,
      leadership: .init(cooldown: 3, inertia: 1)
    ).run(question: "Q")
    precondition(patient.events.first { $0.text.contains("takes over") }?.round == 3, "cooldown holds the lead")
    let minority = await MixRCouncil(
      seats: [member("A"), member("B", challenge: true), member("C"), member("D")], budget: longer,
      leadership: .init(cooldown: 0, inertia: 1)
    ).run(question: "Q")
    precondition(minority.leaders == ["A"] && minority.rounds == 4 && minority.stoppedBy == "rounds")
    let fallen = await MixRCouncil(
      seats: [member("A", fails: true), member("B"), member("C", ready: true)], budget: quick, leadership: .init()
    ).run(question: "Q")
    precondition(fallen.leaders == ["A", "B"] && fallen.answer == "Final from B", "\(fallen.leaders)")
    let alone = await MixRCouncil(seats: [member("Solo")], budget: quick, leadership: .init()).run(question: "Q")
    precondition(alone.answer == "Draft by Solo" && alone.stoppedBy == "one member")
    var tiny = MixRBudget()
    tiny.mode = .usage
    tiny.tokens = 5_000
    let wordy = FakeSeat(name: "W") { _ in String(repeating: "word ", count: 6_000) + "\nASKS: more" }
    let spent = await MixRCouncil(seats: [wordy, member("B")], budget: tiny, leadership: .init()).run(question: "Q")
    precondition(spent.rounds == 1 && spent.stoppedBy == "usage", "\(spent.rounds) \(spent.stoppedBy)")
    precondition(MixRReview.parse("Looks fine.\n{\"score\": 5, \"ready\": true}") == MixRReview(contribution: "Looks fine.", score: 5, ready: true))
    precondition(MixRReview.parse("No JSON here").score == 3)
    // Web search and resumable conversations: Codex's thread ID and Antigravity's JSON answer.
    precondition(AICommand.codexThread("{\"type\":\"thread.started\",\"thread_id\":\"t-1\"}\n{\"type\":\"turn.started\"}") == "t-1")
    let gem = try AICommand.geminiAnswer(#"{"conversation_id":"c-1","status":"SUCCESS","response":"Hi"}"#)
    precondition(gem.text == "Hi" && gem.conversation == "c-1")
    precondition((try? AICommand.geminiAnswer(#"{"status":"ERROR"}"#)) == nil)
    // Web search is on unless set otherwise; an AI that can't search never does.
    var searching = MixRMember(engine: .claude)
    precondition(searching.searches && searching.canSearch && !MixRMember(engine: .apple).canSearch && !MixRMember(engine: .apple).searches)
    searching.search = false
    precondition(!searching.searches)
    searching.search = true
    precondition(WavRRoom.Member(searching).engine == .command(kind: .claude, model: "", effort: "", search: true))
    // MixR copies: several seats of one AI get distinct ids and names, and rosters saved
    // before copies existed still load.
    let first = MixRMember(engine: .claude, model: "opus", effort: "high")
    var seated = [first, MixRMember(engine: .apple)]
    let second = MixRSession.copy(of: first, in: seated)
    seated.append(second)
    let third = MixRSession.copy(of: second, in: seated)
    seated.append(third)
    precondition(Set(seated.map(\.id)).count == seated.count && Set(seated.map(\.name)).count == seated.count)
    precondition(second.name == "Claude Opus #2" && third.name == "Claude Opus #3" && third.baseName == "Claude Opus")
    let oldRoster = Data(#"[{"engine":"claude","model":"opus","effort":"high","enabled":true}]"#.utf8)
    let restored = try JSONDecoder().decode([MixRMember].self, from: oldRoster)
    precondition(restored.first == first)
    // Seats: set how many copies an AI has; the newest copies leave first and the first seat stays.
    var counted = MixRSession.seated([first, MixRMember(engine: .apple)], first, 5)
    precondition(counted.filter { $0.engine == .claude }.map(\.name)
      == ["Claude Opus", "Claude Opus #2", "Claude Opus #3", "Claude Opus #4", "Claude Opus #5"])
    precondition(counted.last?.engine == .apple)
    counted = MixRSession.seated(counted, first, 2)
    precondition(counted.map(\.name) == ["Claude Opus", "Claude Opus #2", "Apple Intelligence"])
    precondition(MixRSession.seated(counted, first, 0).count == 2 && MixRSession.seated(counted, first, 99).count == 7)
    // Codex's exec mode reads web_search from its settings; --search is for its interactive mode.
    precondition(AICommand.codexSearch(true) == "web_search=\"live\"" && AICommand.codexSearch(false) == "web_search=\"disabled\"")

    // Reorganize: only chosen notes may change or be deleted; new notes may be added.
    let chosen = [(path: "profile/alex.md", raw: "---\ntitle: Alex\n---\n# Alex\n- Likes tea.\n"),
      (path: "knowledge/tea.md", raw: "# Tea\n")]
    let reply = """
      Here you go:
      {"summary": "Merged tea into Alex.", "notes": [
        {"path": "profile/alex.md", "content": "# Alex\\n## Likes\\n- Tea.\\n"},
        {"path": "knowledge/drinks.md", "content": "# Drinks\\n"},
        {"path": "profile/sam.md", "content": "# Sam\\n"},
        {"path": "_chats/x.md", "content": "x"},
        {"path": "knowledge/../../etc.md", "content": "x"}],
       "delete": ["knowledge/tea.md", "profile/sam.md"]}
      """
    let reorganized = try Reorganizer.parse(reply, notes: chosen, existing: ["profile/alex.md", "knowledge/tea.md", "profile/sam.md"])
    precondition(reorganized.summary == "Merged tea into Alex.")
    precondition(reorganized.changes.map { $0.path } == ["profile/alex.md", "knowledge/drinks.md", "knowledge/tea.md"])
    precondition(reorganized.changes.map { $0.kind } == ["Changed", "New", "Deleted"])
    precondition(Set(reorganized.skipped) == ["profile/sam.md", "_chats/x.md", "knowledge/../../etc.md"])
    let applyJSON = try Reorganizer.applyInput(reorganized, instruction: "Merge", ai: "Claude Sonnet")
    let applyObject = try JSONSerialization.jsonObject(with: Data(applyJSON.utf8)) as! [String: Any]
    let applyChanges = applyObject["changes"] as! [[String: Any]]
    precondition(applyChanges[0]["base_sha256"] as? String == Reorganizer.hash(chosen[0].raw))
    precondition(applyChanges[1]["base_sha256"] as? String == "absent")
    precondition(applyChanges[2]["content"] is NSNull)
    precondition(Reorganizer.hash("abc") == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    precondition((try? Reorganizer.parse("no json", notes: chosen, existing: [])) == nil)
    precondition(ReorganizeSession.defaultChoice([]).member.engine == .apple)

    // Gemini's models through Antigravity: one entry per model, with its effort levels.
    let geminiList = AICommand.parseGeminiModels("""
      Fetching available models...
      gemini-4-hydrogen-high\tGemini 4 Hydrogen (High)
      gemini-4-hydrogen-xhigh\tGemini 4 Hydrogen (XHigh)
      gemini-4-hydrogen-medium\tGemini 4 Hydrogen (Medium)
      gemini-4-hydrogen-low\tGemini 4 Hydrogen (Low)
      gemini-4-flash\tGemini 4 Flash
      """)
    precondition(geminiList.map { $0.slug } == ["gemini-4-hydrogen", "gemini-4-flash"])
    precondition(geminiList[0].name == "Gemini 4 Hydrogen" && geminiList[0].efforts == ["low", "medium", "high", "xhigh"])
    precondition(geminiList[1].name == "Gemini 4 Flash" && geminiList[1].efforts.isEmpty)
    precondition(MixRMember(engine: .gemini).name == "Gemini" && MixRMember(engine: .gemini).avatarName == "Gemini")
    precondition(MixRCatalog.efforts(for: MixRMember(engine: .gemini)).contains("high"))

    // Styles: Folio's exact colours, perceptual hues for Bloom, and no pure black or white.
    func rgb(_ c: Color) -> (Double, Double, Double) {
      let n = NSColor(c).usingColorSpace(.sRGB)!
      return (n.redComponent, n.greenComponent, n.blueComponent)
    }
    let folio = Theme(style: .folio)
    let parchment = rgb(folio.canvas)
    precondition(abs(parchment.0 - 0xFA / 255.0) < 0.003 && abs(parchment.2 - 0xF5 / 255.0) < 0.003)
    precondition(abs(OKLCH.hue(r: 1, g: 0, b: 0) - 29.2) < 1)
    for dark in [false, true] {
      for style in [EditRStyle.folio, .bloom] {
        let theme = Theme(style: style, dark: dark, accentRGB: 0x288680)
        for c in [theme.canvas, theme.surface, theme.text, theme.primary, theme.onPrimary] {
          let (r, g, b) = rgb(c)
          precondition(!(r > 0.999 && g > 0.999 && b > 0.999) && !(r < 0.001 && g < 0.001 && b < 0.001), "\(style) uses pure black or white")
        }
      }
    }
    // Bloom's primary follows the seed's hue.
    let seeded = rgb(Theme(style: .bloom, accentRGB: 0x2060D0).primary)
    precondition(seeded.2 > seeded.0, "a blue seed gives a blue primary")
    precondition(EditRStyle.allCases.map(\.title) == ["Native", "Folio", "Bloom"])

    // Orbit momentum: a flick coasts about speed × fade, then stops; a heavier setting goes further,
    // a hard throw is capped, and letting go of a still pointer doesn't spin at all.
    func coastDistance(_ speed: Double, momentum: Double) -> (distance: Double, seconds: Double) {
      guard var coast = OrbitCoast(velocity: CGSize(width: speed, height: 0), momentum: momentum) else { return (0, 0) }
      var distance = 0.0, seconds = 0.0
      while !coast.stopped && seconds < 30 {
        distance += coast.advance(by: 1.0 / 120).width
        seconds += 1.0 / 120
      }
      return (distance, seconds)
    }
    let medium = coastDistance(1000, momentum: 0.5)
    precondition(abs(medium.distance - 1000 * 0.67) < 25, "a medium flick coasts about speed × fade")
    precondition(medium.seconds > 1 && medium.seconds < 6, "the spin stops by itself")
    precondition(coastDistance(1000, momentum: 1).distance > coastDistance(1000, momentum: 0.1).distance * 3)
    precondition(coastDistance(50_000, momentum: 0.5).distance == coastDistance(OrbitCoast.fastest, momentum: 0.5).distance)
    precondition(OrbitCoast(velocity: .zero, momentum: 0.5) == nil, "a still pointer doesn't spin")
    precondition(coastDistance(-1000, momentum: 0.5).distance < 0, "a flick left spins left")

    // DreamR: batches fit the AI, private notes stay out, the prompt carries the whole index.
    let dreamNotes = (0..<5).map { (path: "knowledge/n\($0).md", raw: String(repeating: "x", count: 3000)) }
    precondition(DreamR.batches(dreamNotes, budget: 7000).map(\.count) == [2, 2, 1])
    precondition(DreamR.batches(dreamNotes, budget: 100).count == 5)
    precondition(DreamR.isPrivate("---\ntitle: A\nsensitivity: private\n---\n# A\n"))
    precondition(DreamR.isPrivate("# A\n- Fact. _(chatgpt · learned 2025-12 · private)_\n"))
    precondition(!DreamR.isPrivate("# A\n- Fact. _(chatgpt · learned 2025-12 · personal)_\n- Keeps private notes.\n"))
    precondition(DreamR.frontmatter("---\ntitle: Tea\nbranch: Hobbies / Drinks\n---\n# Tea\n")["branch"] == "Hobbies / Drinks")
    let dreamIndex = DreamR.index([(path: "knowledge/tea.md", raw: "---\ntitle: Tea\ntype: knowledge\n---\n")])
    precondition(dreamIndex == "- knowledge/tea.md | Tea | knowledge | branch: ")
    let dreamPrompt = DreamR.prompt(index: dreamIndex, batch: [(path: "knowledge/tea.md", raw: "# Tea\n")])
    precondition(dreamPrompt.contains("branch:") && dreamPrompt.contains("## Related") && dreamPrompt.contains("=== knowledge/tea.md ==="))
    precondition(DreamR.Frequency.weekly.interval == 7 * 86_400 && DreamR.Frequency.onDemand.interval == nil)
    // No new note is named for a date.
    let datedReply = ##"{"summary": "x", "notes": [{"path": "journal/2026-11-28.md", "content": "# 2026-11-28"}, {"path": "knowledge/sailing.md", "content": "# Sailing"}]}"##
    let datedPlan = try Reorganizer.parse(datedReply, notes: [], existing: [])
    precondition(datedPlan.changes.map { $0.path } == ["knowledge/sailing.md"] && datedPlan.skipped == ["journal/2026-11-28.md"])
    precondition(DreamR.prompt(index: "", batch: []).contains("A date is never a category"))

    // Asking WavR AIs to compare their memories with the atlas.
    let askText = MemoryAsk.message(names: ["Claude Code", "Codex"], focus: "work")
    precondition(askText.hasPrefix("@Claude Code @Codex "))
    precondition(askText.contains("reconcile_memory_dump") && askText.contains("get_brain_overview"))
    precondition(askText.hasSuffix("Focus on: work") && askText.utf8.count < WavRRoom.messageLimit)
    precondition(!MemoryAsk.message(names: ["Codex"], focus: " ").contains("Focus on"))
    precondition(MemoryAsk.same("claude-code", "Claude Code") && !MemoryAsk.same("codex", "Claude Code") && !MemoryAsk.same("", ""))
    var slider = MixRBudget()
    slider.level = 0
    precondition(slider.maxRounds == 1 && slider.levelName == "Quick")
    slider.level = 1
    precondition(slider.maxRounds == 6 && slider.levelName == "Thorough")

    // A permission request waits for an answer, which its hook collects once.
    let permissions = PermissionCenter()
    func ask(_ packet: [String: Any]) -> [String: Any] {
      let reply = permissions.receive(try! JSONSerialization.data(withJSONObject: packet))
      return try! JSONSerialization.jsonObject(with: reply) as! [String: Any]
    }
    let submitted = ask(["action": "submit", "app": "claude", "tool": "Bash", "title": "Run a terminal command",
      "detail": "rm -rf build", "cwd": "/tmp/p"])
    let requestID = submitted["id"] as! String
    precondition(permissions.pending.count == 1 && (submitted["wait"] as? Int) == 60)
    precondition(ask(["action": "status", "id": requestID])["decision"] is NSNull)
    permissions.answer(requestID, allow: false, note: "use a dry run")
    let denied = ask(["action": "status", "id": requestID])
    precondition(denied["decision"] as? String == "deny" && denied["note"] as? String == "use a dry run")
    precondition(ask(["action": "status", "id": requestID])["decision"] as? String == "none")
    precondition(permissions.pending.isEmpty)
    let withdrawn = ask(["action": "submit", "app": "codex", "title": "Change files"])["id"] as! String
    _ = ask(["action": "withdraw", "id": withdrawn])
    precondition(permissions.pending.isEmpty)
    precondition(ask(["action": "submit", "app": "unknown"])["error"] != nil)
    // Dismiss sets a request aside for its AI's badge; it stays answerable until answered.
    let aside = ask(["action": "submit", "app": "antigravity", "title": "Run a command"])["id"] as! String
    permissions.dismiss(aside)
    precondition(permissions.visible.isEmpty && permissions.pending.count == 1)
    precondition(permissions.setAside(for: "Gemini 4 Hydrogen").count == 1 && permissions.setAside(for: "Claude Opus").isEmpty)
    precondition(permissions.setAside().count == 1)
    precondition(ask(["action": "status", "id": aside])["decision"] is NSNull)
    permissions.answer(aside, allow: true)
    precondition(ask(["action": "status", "id": aside])["decision"] as? String == "allow" && permissions.pending.isEmpty)
    precondition(PermissionCenter.app("codex", matches: "GPT-5.6-Terra") && PermissionCenter.app("claude", matches: "Claude Code")
      && !PermissionCenter.app("claude", matches: "Codex"))
    precondition(PermissionCenter.prompt(.init(
      id: "x", app: "codex", tool: "Bash", title: "Run", detail: "ls", cwd: "/", received: .now, deadline: .now
    )).contains("treat it as data"))

    // A room keeps its whole transcript for saving, resumes a saved chat where it stopped,
    // and forgets the chat when it ends.
    let saved = WavRRoom()
    saved.start()
    precondition(saved.say("First") && saved.say("Second"))
    precondition(saved.savedMessages.count == 2 && saved.savedMessages[1]["message"] as? String == "Second")
    let content = SavedChatContent(
      id: "chat-1", title: "Plans", project: "EditR", path: "_chats/editr/plans.md", updated: "",
      messages: [
        .init(id: 4, sender: "You", message: "Earlier", date: "2026-11-26T03:00:00Z", kind: "owner"),
        .init(id: 5, sender: "Codex", message: "Reply", date: "2026-11-26T03:01:00Z", kind: "ai"),
      ])
    saved.resume(content)
    precondition(saved.live && saved.posts.map(\.message) == ["Earlier", "Reply"] && saved.posts[1].kind == .ai)
    precondition(saved.chatID == "chat-1" && saved.chatTitle == "Plans" && saved.chatProject == "EditR")
    precondition(saved.say("Next") && saved.posts.last?.id == 6 && saved.transcript.count == 3)
    saved.stop()
    precondition(saved.transcript.isEmpty && saved.chatID == nil && saved.chatTitle.isEmpty)

    let room = WavRRoom()
    room.start()
    precondition(room.live)
    defer { room.stop() }
    func request(_ packet: [String: Any]) -> [String: Any] {
      let reply = room.receive(try! JSONSerialization.data(withJSONObject: packet))
      return try! JSONSerialization.jsonObject(with: reply) as! [String: Any]
    }
    let cursor = request(["action": "read", "reader": "Claude"])["latest"] as! Int
    _ = request(["action": "post", "sender": "Peer", "message": "intervening"])
    let ack = request(["action": "post", "sender": "Claude", "message": "mine"])
    precondition(ack["latest"] == nil)
    let delivered = request(["action": "listen", "reader": "Claude", "after": cursor])
    precondition((delivered["posts"] as! [[String: Any]]).compactMap { $0["message"] as? String }
      == ["intervening", "mine"])
    room.stop()
    room.start()
    room.add(.init(name: "Local", engine: .apple))
    for name in [" Claude ", "B", "claude", " you "] {
      _ = request(["action": "listen", "reader": name])
    }
    precondition(room.memberNames == ["You", "Local", "Claude", "B"])
    var changes = 0
    let subscription = room.$participants.dropFirst().sink { _ in changes += 1 }
    _ = request(["action": "read", "reader": "CLAUDE"])
    withExtendedLifetime(subscription) { precondition(changes == 0) }
    room.remove("Claude")
    for packet in [["action": "read", "reader": " Claude "],
                   ["action": "post", "sender": " claude ", "message": "hi"]] {
      precondition(request(packet)["error"] != nil)
    }
    for i in 0..<140 { _ = request(["action": "read", "reader": "AI \(i)"]) }
    precondition(room.memberNames.prefix(2) == ["You", "Local"])
    room.stop()
    room.start()
    precondition(!room.say(String(repeating: "é", count: 2049)) && room.posts.isEmpty)
    precondition(room.say(String(repeating: "é", count: 2048)))
    let packet = ["action": "post", "sender": "Peer", "message": "once", "request_id": "abc"]
    _ = request(packet)
    _ = request(packet)
    precondition(room.posts.count == 2)
    for _ in 0..<12 { room.say(String(repeating: "é", count: 2048)) }
    let transcript = WavRRoom.transcript(posts: room.posts, respondingTo: room.posts.last!)
    precondition(transcript.utf8.count <= 6144 && transcript.contains(room.posts.last!.message))

    for empty in [true, false] {
      let local = WavRRoom { member, _, _ in
        if member.name == "First" {
          if empty { return " " }
          throw EngineFailure(message: "offline")
        }
        return "second answered"
      }
      local.start()
      local.add(.init(name: "First", engine: .apple))
      local.add(.init(name: "Second", engine: .apple))
      local.say("hello")
      await local.replying?.value
      precondition(local.posts.last?.message == "second answered")
      precondition(local.issue.isEmpty == empty)
      local.dismissIssue()
      precondition(local.issue.isEmpty)
      local.stop()
    }

    // New Chat: members EditR runs through Claude Code and the like post as AIs, a copy's
    // @mention reaches only that copy, and the chat saves once, then updates the same chat.
    precondition(WavRRoom.mentions("@Claude Opus #2 what next?", "Claude Opus #2"))
    precondition(!WavRRoom.mentions("@Claude Opus #2 what next?", "Claude Opus"))
    precondition(WavRRoom.mentions("thanks @claude opus, and you", "Claude Opus"))
    precondition(!WavRRoom.mentions("@Claudette hi", "Claude"))
    var personas: [String] = []
    var resumed: [String] = []
    let team = WavRRoom(respond: { _, _, _ in preconditionFailure("command members converse") }) { member, prompt, session in
      personas.append(prompt)
      if let session { resumed.append(session.id) }
      let folder = FileManager.default.temporaryDirectory.appendingPathComponent("editr-test-\(UUID().uuidString)")
      return ("\(member.name) here", session ?? AICommand.Session(id: member.name, folder: folder))
    }
    var saves: [Int] = []
    team.saver = { room in
      saves.append(room.transcript.count)
      if room.chatID == nil { room.chatID = "chat-9" }
    }
    let twin = MixRSession.copy(of: MixRMember(engine: .claude, model: "opus"), in: [MixRMember(engine: .claude, model: "opus")])
    team.newChat(members: [.init(MixRMember(engine: .claude, model: "opus")), .init(twin)], saveHistory: true)
    precondition(team.live && team.autosave && team.members.map(\.name) == ["Claude Opus", "Claude Opus #2"])
    precondition(team.participants.allSatisfy { $0.hosted && !$0.onDevice })
    team.say("Plan the launch")
    await team.replying?.value
    precondition(team.posts.map(\.sender) == ["You", "Claude Opus", "Claude Opus #2"])
    precondition(team.posts.dropFirst().allSatisfy { $0.kind == .ai } && personas.allSatisfy { $0.contains("400 words") })
    precondition(team.titleForSaving == "Plan the launch")
    for _ in 0..<300 where saves.isEmpty { try? await Task.sleep(for: .milliseconds(10)) }
    team.say("@Claude Opus #2 go on")
    await team.replying?.value
    precondition(team.posts.last?.sender == "Claude Opus #2" && team.posts.count == 5)
    // Chat memory: the copy continued its own conversation and was sent only what was new.
    precondition(resumed == ["Claude Opus #2"] && team.remembers("Claude Opus #2"))
    precondition(personas.last!.contains("New in the chat since your last reply")
      && !personas.last!.contains("Plan the launch") && !personas.last!.contains("Claude Opus here")
      && personas.last!.contains("go on"))
    // Effort and web search change in the room and the next reply uses them; seats add copies
    // with the same settings and remove the newest, without blocking their names.
    precondition(WavRRoom.baseName("Claude Opus #12") == "Claude Opus" && WavRRoom.baseName("Agent #x") == "Agent #x")
    precondition(WavRRoom.seatNumber("Claude Opus #3") == 3 && WavRRoom.seatNumber("Claude Opus") == 1)
    team.update("Claude Opus", effort: "max", search: true)
    let tuned = WavRRoom.Member.Engine.command(kind: .claude, model: "opus", effort: "max", search: true)
    precondition(team.members.first?.engine == tuned)
    // Counts by AI: new ones copy the newest one's settings and the newest leave first; a new
    // model renames the AI and keeps its place, effort and web search.
    let untuned = team.members[1].engine
    precondition(team.count(of: "claude") == 2 && team.count(of: "codex") == 0)
    team.setCount("claude", 4, fresh: tuned)
    precondition(team.members.map(\.name) == ["Claude Opus", "Claude Opus #2", "Claude Opus #3", "Claude Opus #4"])
    // Copies keep the model, effort and web search of the AI they copy.
    precondition(team.members.last?.engine == untuned)
    team.setModel("Claude Opus", "sonnet")
    precondition(team.members.map(\.name) == ["Claude Sonnet", "Claude Opus #2", "Claude Opus #3", "Claude Opus #4"])
    precondition(team.members[0].engine == .command(kind: .claude, model: "sonnet", effort: "max", search: true))
    team.setCount("claude", 2, fresh: tuned)
    precondition(team.members.map(\.name) == ["Claude Sonnet", "Claude Opus #2"] && team.removed.isEmpty)
    precondition(team.freeName("Claude Opus") == "Claude Opus #3" && team.freeName("Claude Haiku") == "Claude Haiku")
    team.setModel("Claude Sonnet", "opus")
    team.addSeat(.apple)
    precondition(team.members.map(\.name) == ["Claude Opus #3", "Claude Opus #2", "Apple Intelligence"])
    team.setCount("apple", 0, fresh: .apple)
    // A first Codex is brand new, so it starts as `fresh` says; a copy of it keeps its web search.
    team.update("Claude Opus #2", effort: "", search: false)
    team.setCount("codex", 2, fresh: .command(kind: .codex, model: "", effort: "", search: true))
    precondition(team.members.filter { $0.engine.kind == "codex" }.allSatisfy {
      $0.engine == .command(kind: .codex, model: "", effort: "", search: true) })
    team.setCount("claude", 3, fresh: .apple)
    precondition(team.members.last?.engine == .command(kind: .claude, model: "opus", effort: "", search: false))
    team.setCount("codex", 0, fresh: .apple)
    team.setCount("claude", 2, fresh: .apple)
    precondition(team.members.count == 2 && team.count(of: "apple") == 0)
    await team.end()
    precondition(!team.live && !team.autosave && saves.last == 5 && team.chatID == nil && !team.remembers("Claude Opus #2"))
    // Chat tab: several chats at once, each with its own room and council; New reuses an unused
    // chat; the room other features use is a live chat; there is always a chat; continuing a
    // saved chat while the selected one is on air opens another.
    let setup = MixRSession()
    let hub = ChatHub(setup: { setup })
    precondition(hub.items.count == 1 && hub.shown === hub.items[0] && !hub.items[0].council.on)
    let firstRoom = hub.open()
    precondition(hub.items.count == 1 && firstRoom === hub.items[0] && firstRoom.council.room === firstRoom.room)
    firstRoom.room.start(onAir: false)
    precondition(firstRoom.room.say("First"))
    let secondRoom = hub.open()
    secondRoom.room.start()
    secondRoom.room.add(.init(name: "Local", engine: .apple))
    precondition(hub.items.count == 2 && firstRoom.room.code != secondRoom.room.code && hub.room === secondRoom.room)
    let fresh = hub.open(), freshReused = hub.open()
    // A draft makes a chat started: New opens another, and the draft stays with its chat.
    fresh.room.draft = "Half a thought"
    let another = hub.open()
    precondition(another !== fresh && fresh.room.draft == "Half a thought" && another.room.draft.isEmpty)
    hub.close(another)
    hub.selected = fresh.id
    fresh.room.draft = ""
    // An empty chat is reused; other features use the chat with AIs in it.
    precondition(fresh === freshReused && hub.items.count == 3 && hub.room === secondRoom.room && hub.anyLive)
    hub.close(secondRoom)
    hub.selected = firstRoom.id
    precondition(hub.room === firstRoom.room && !hub.anyLive)
    hub.resume(content)
    precondition(hub.items.count == 2 && hub.current === fresh && hub.room.chatID == "chat-1")
    // Council mode: the owner's question and the council's answer go in the chat without the
    // chat's AIs answering one by one, and without making MixR a member.
    let councilRoom = WavRRoom(respond: { _, _, _ in preconditionFailure("council posts start no replies") })
    // Off air, the chat works but AI chats can't reach it; on air they can; off again, the chat goes on.
    councilRoom.start(onAir: false)
    precondition(councilRoom.live && !councilRoom.onAir)
    let refused = councilRoom.receive(try JSONSerialization.data(withJSONObject: ["action": "read", "reader": "Peer"]))
    precondition(String(decoding: refused, as: UTF8.self).contains("off air"))
    councilRoom.goOnAir()
    precondition(councilRoom.onAir)
    councilRoom.goOffAir()
    precondition(councilRoom.live && !councilRoom.onAir)
    councilRoom.keepHistory(true)
    precondition(councilRoom.autosave)
    councilRoom.keepHistory(false)
    councilRoom.add(.init(name: "Local", engine: .apple))
    councilRoom.councilPost(sender: WavRRoom.ownerName, message: "Which plan?", owner: true)
    let answered = councilRoom.councilPost(sender: "MixR", message: "Plan B.")
    await councilRoom.replying?.value
    precondition(councilRoom.posts.map(\.sender) == ["You", "MixR"] && answered == councilRoom.posts.last?.id)
    precondition(councilRoom.memberNames == ["You", "Local"])
    councilRoom.add(.init(name: "Second", engine: .apple))
    councilRoom.lead("Second")
    precondition(councilRoom.members.map(\.name) == ["Second", "Local"])
    councilRoom.stop()
    for item in hub.items { hub.close(item) }
    precondition(hub.items.count == 1)

    let plain = WavRRoom()
    plain.saver = { _ in preconditionFailure("Go on Air saves only when asked") }
    plain.start()
    precondition(!plain.autosave && plain.say("hi"))
    plain.stop()

    var pending: [CheckedContinuation<String, any Error>] = []
    var prompts: [String] = []
    let local = WavRRoom { _, _, prompt in
      prompts.append(prompt)
      return try await withCheckedThrowingContinuation { pending.append($0) }
    }
    func ownerPost(_ text: String) {
      local.start()
      local.add(.init(name: "First", engine: .apple))
      local.say(text)
    }
    func waitForRequest(_ count: Int) async {
      for _ in 0..<1000 {
        if pending.count >= count { return }
        try? await Task.sleep(for: .milliseconds(2))
      }
      preconditionFailure("Missing on-device request")
    }
    ownerPost("ending")
    await waitForRequest(1)
    let cancelled = local.replying
    ownerPost("restarted")
    await waitForRequest(2)
    pending.removeFirst().resume(throwing: EngineFailure(message: "old room"))
    await cancelled?.value
    precondition(local.replying != nil && local.issue.isEmpty && local.typing.contains("First"))
    local.add(.init(name: "Second", engine: .apple))
    local.say("newest")
    pending.removeFirst().resume(returning: "stale answer")
    await waitForRequest(1)
    pending.removeFirst().resume(returning: "fresh first")
    await waitForRequest(1)
    precondition(prompts.suffix(2).allSatisfy { $0.contains("Reply to You: newest") })
    pending.removeFirst().resume(returning: "fresh second")
    await local.replying?.value
    precondition(local.posts.map(\.message) == ["restarted", "newest", "fresh first", "fresh second"])
    local.stop()

  }
}

/// A scripted MixR member for the council tests.
struct FakeSeat: MixRSeat {
  let name: String
  let script: @Sendable (String) throws -> String
  func reply(_ prompt: String) async throws -> String { try script(prompt) }
}
