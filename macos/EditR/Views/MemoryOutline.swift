import SwiftUI

struct OutlineData: Decodable {
  struct Statement: Decodable {
    let text: String
    let source: String?
    var tag: Tag? = nil
    var evidence: [Evidence]? = nil
  }
  /// The statement's tag: who recorded it, when it was learned and when it happened.
  struct Tag: Decodable {
    let source, learned, effective, sensitivity: String?
    let verified: Bool
  }
  /// One record of where a statement came from, kept in the vault's _provenance folder.
  struct Evidence: Decodable, Hashable {
    let source, captured: String
    let conversation, excerpt, learned, effective, via: String?
  }
  struct Section: Decodable {
    let heading: String?
    let statements: [Statement]
  }
  let version: String, pending: Bool, groups: [Section], related: [String], history: [String]
}
private struct OutlineChange: Encodable {
  var op: String
  var section: String? = nil
  var index: Int? = nil
  var text: String? = nil
  var heading: String? = nil
  var to_section: String? = nil
  var offset: Int? = nil
}
struct MemoryOutline: View {
  let note: NoteRow
  let initialSection: String?
  @EnvironmentObject private var brain: Brain
  @Environment(\.dismiss) private var dismiss
  @State private var data: OutlineData?
  @State private var chosen: String = ""
  @State private var edit: OutlineChange?
  @State private var draft = ""
  @State private var issue = ""
  @State private var busy = false
  @State private var metadata = false
  @State private var suggested: [Int: String] = [:]
  private var group: OutlineData.Section? {
    data?.groups.first { ($0.heading ?? "") == chosen }
  }
  private func begin(_ change: OutlineChange, _ text: String = "") {
    edit = change
    draft = text
    issue = ""
  }
  private func load() async {
    do {
      let value = try await brain.engine.run(
        ["outline", "read", "--path", note.path] + brain.guardArgs, as: OutlineData.self)
      data = value
      chosen =
        value.groups.compactMap(\.heading).first {
          $0.caseInsensitiveCompare(chosen.trimmingCharacters(in: .whitespacesAndNewlines))
            == .orderedSame
        } ?? ""
      issue = ""
    } catch { issue = error.localizedDescription }
  }
  private func suggest(_ statements: [OutlineData.Statement]) async {
    guard !busy else { return }
    busy = true
    defer { busy = false }
    do {
      suggested = try await MemoryOrganizerService.suggestedSections(
        statements.map(\.text), preferences: note.path == "profile/preferences.md")
      issue =
        suggested.isEmpty
        ? "No clear section matches. You can move a statement using its menu." : ""
    } catch { issue = error.localizedDescription }
  }
  private func save(_ op: OutlineChange) async { await save([op]) }
  private func save(_ ops: [OutlineChange]) async {
    guard !busy, let data else { return }
    struct Payload: Encodable { let ops: [OutlineChange], version: String }
    busy = true
    defer { busy = false }
    do {
      let bytes = try JSONEncoder().encode(Payload(ops: ops, version: data.version))
      try await brain.engine.execute(
        ["outline", "edit", "--path", note.path, "--content-stdin"] + brain.guardArgs,
        input: String(decoding: bytes, as: UTF8.self))
      edit = nil
      issue = ""
      suggested = [:]
      if let op = ops.first, ["add_section", "rename_section"].contains(op.op) {
        chosen = op.heading ?? ""
      }
      await load()
      await brain.refresh()
    } catch { issue = error.localizedDescription }
  }
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      HStack {
        VStack(alignment: .leading) {
          Text(note.title).font(.title2.bold())
          Text(data?.pending == true ? "Working copy · pending review" : note.path).foregroundStyle(
            .secondary
          ).font(.caption)
        }
        Spacer()
        if busy { ProgressView().controlSize(.small) }
        Button("Done") { dismiss() }.keyboardShortcut(.cancelAction).disabled(busy)
      }
      HSplitView {
        VStack(alignment: .leading, spacing: 8) {
          Text("Sections").font(.headline)
          List(
            selection: Binding<String?>(
              get: { chosen },
              set: {
                chosen = $0 ?? ""
                edit = nil
              })
          ) {
            ForEach(data?.groups ?? [], id: \.heading) { g in
              HStack {
                Text(g.heading ?? "Overview")
                Spacer()
                Text("\(g.statements.count)").foregroundStyle(.secondary)
              }
              .tag(g.heading ?? "")
            }
          }.listStyle(.sidebar)
          Button("Add Section…", systemImage: "plus.rectangle.on.rectangle") { begin(OutlineChange(op: "add_section")) }
        }.padding(.trailing, 8).frame(minWidth: 125, idealWidth: 170)
        VStack(alignment: .leading, spacing: 8) {
          HStack {
            Text(chosen.isEmpty ? "Overview" : chosen).font(.headline)
            Spacer()
            if !chosen.isEmpty {
              Menu("Section") {
                Button("Rename…", systemImage: "pencil") {
                  begin(OutlineChange(op: "rename_section", section: chosen), chosen)
                }
                Button("Move Up", systemImage: "arrow.up") {
                  Task {
                    await save(OutlineChange(op: "move_section", section: chosen, offset: -1))
                  }
                }
                Button("Move Down", systemImage: "arrow.down") {
                  Task { await save(OutlineChange(op: "move_section", section: chosen, offset: 1)) }
                }
                Button("Remove Heading…", systemImage: "trash") {
                  begin(OutlineChange(op: "remove_section", section: chosen))
                }
              }.fixedSize()
            }
          }
          if let group {
            ScrollView {
              LazyVStack(alignment: .leading, spacing: 8) {
                ForEach(Array(group.statements.enumerated()), id: \.offset) { i, statement in
                  HStack(alignment: .top) {
                    VStack(alignment: .leading, spacing: 4) {
                      Text(verbatim: statement.text).textSelection(.enabled)
                      if let tag = statement.tag {
                        ProvenanceLine(tag: tag, evidence: statement.evidence ?? [])
                      } else if let source = statement.source {
                        Text(source).font(.caption).foregroundStyle(.secondary)
                      }
                    }
                    Spacer()
                    Menu {
                      Button("Edit Statement…", systemImage: "pencil") {
                        begin(
                          OutlineChange(op: "edit", section: group.heading, index: i),
                          statement.text)
                      }
                      Menu("Move to Section") {
                        ForEach(
                          (data?.groups ?? []).filter { $0.heading != group.heading }, id: \.heading
                        ) { dest in
                          Button(dest.heading ?? "Overview") {
                            Task {
                              await save(
                                OutlineChange(
                                  op: "move", section: group.heading, index: i,
                                  to_section: dest.heading))
                            }
                          }
                        }
                      }
                      Button("Remove Statement…", systemImage: "trash") {
                        begin(
                          OutlineChange(op: "remove", section: group.heading, index: i),
                          statement.text)
                      }
                    } label: {
                      Image(systemName: "ellipsis.circle")
                    }.menuStyle(.borderlessButton).fixedSize()
                      .help("Edit, move or remove this statement")
                  }.padding(9).background(
                    .quaternary.opacity(0.45), in: RoundedRectangle(cornerRadius: 8))
                }
              }
            }
            HStack {
              Button("Add Statement…", systemImage: "text.badge.plus") { begin(OutlineChange(op: "add", section: group.heading)) }
              if group.heading == nil, !group.statements.isEmpty,
                ["profile/core.md", "profile/preferences.md"].contains(note.path)
              {
                Button("Suggest Sections…", systemImage: "apple.intelligence") { Task { await suggest(group.statements) } }
              }
            }
          }
        }.padding(.leading, 12).frame(minWidth: 240)
      }.disabled(busy || edit != nil || !suggested.isEmpty)
      if !suggested.isEmpty, let opening = data?.groups.first(where: { $0.heading == nil }) {
        Divider()
        Text("Suggested sections").font(.headline)
        ScrollView {
          VStack(alignment: .leading, spacing: 4) {
            ForEach(suggested.keys.sorted(), id: \.self) { index in
              if opening.statements.indices.contains(index) {
                Text((suggested[index] ?? "").capitalized + " · " + opening.statements[index].text)
              }
            }
          }.frame(maxWidth: .infinity, alignment: .leading)
        }.frame(maxHeight: 110)
        HStack {
          Button("Cancel") { suggested = [:] }
          Button(brain.mode == "direct" ? "Apply Moves" : "Stage Moves") {
            let moves = suggested.keys.sorted().enumerated().map { moved, index in
              OutlineChange(op: "move", index: index - moved, to_section: suggested[index])
            }
            Task { await save(moves) }
          }.buttonStyle(.borderedProminent)
        }.disabled(busy)
      }
      if let op = edit {
        Divider()
        if op.op == "remove_section" {
          Text("Remove this heading and keep its statements in Overview?")
        } else if op.op == "remove" {
          Text("Remove this statement?").bold()
          Text(draft).lineLimit(3)
        } else {
          TextField(op.op.contains("section") ? "Section name" : "Statement", text: $draft)
            .textFieldStyle(.roundedBorder)
        }
        HStack {
          Button("Cancel Change") { edit = nil }
          Button(brain.mode == "direct" ? "Apply Change" : "Stage Change") {
            var next = op
            if ["add_section", "rename_section"].contains(op.op) { next.heading = draft }
            if ["add", "edit"].contains(op.op) { next.text = draft }
            Task { await save(next) }
          }.buttonStyle(.borderedProminent).disabled(
            busy
              || (!op.op.hasPrefix("remove")
                && draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
          )
        }
      }
      if let data, !data.related.isEmpty || !data.history.isEmpty {
        DisclosureGroup("Related links and history", isExpanded: $metadata) {
          ScrollView {
            Text((data.related + data.history).joined(separator: "\n")).textSelection(.enabled)
          }.frame(maxHeight: 80)
        }
      }
      if !issue.isEmpty {
        HStack {
          Text(issue).foregroundStyle(.red)
          Button("Reload", systemImage: "arrow.clockwise") {
            Task {
              edit = nil
              suggested = [:]
              await load()
            }
          }
        }
      }
    }.padding(20).frame(minWidth: 600, idealWidth: 700, minHeight: 420, idealHeight: 530)
      .interactiveDismissDisabled(busy)
      .task {
        chosen = initialSection ?? ""
        await load()
      }
  }
}

/// Keep the actual statements visible beside the map, including edits waiting for review.
struct OutlinePreview: View {
  let note: NoteRow
  let open: (String?) -> Void
  @EnvironmentObject private var brain: Brain
  @State private var outline: OutlineData?
  @State private var issue = ""
  var body: some View {
    Group {
      if let outline {
        let groups = outline.groups.filter { !$0.statements.isEmpty }
        if groups.isEmpty {
          Button("Add the first statement…") { open(nil) }.buttonStyle(.link)
        } else {
          ScrollView {
            LazyVStack(alignment: .leading, spacing: 7) {
              ForEach(groups, id: \.heading) { group in
                Button {
                  open(group.heading)
                } label: {
                  Label(group.heading ?? "Overview", systemImage: "list.bullet").font(
                    .caption.bold())
                }.buttonStyle(.link)
                ForEach(Array(group.statements.enumerated()), id: \.offset) { _, s in
                  Text(verbatim: s.text).font(.callout).frame(
                    maxWidth: .infinity, alignment: .leading)
                }
              }
            }
          }.frame(maxHeight: 105)
        }
      } else if !issue.isEmpty {
        Text(issue).font(.caption).foregroundStyle(.secondary)
      }
    }.task(id: brain.synced) {
      do {
        let value = try await brain.engine.run(
          ["outline", "read", "--path", note.path] + brain.guardArgs, as: OutlineData.self)
        try Task.checkCancellation()
        outline = value
        issue = ""
      } catch { if !Task.isCancelled { issue = error.localizedDescription } }
    }
  }
}

/// Which AI recorded a statement and when, with the evidence behind it on request.
/// Tracking this across AIs is what a memory tied to one vendor cannot show.
struct ProvenanceLine: View {
  let tag: OutlineData.Tag
  let evidence: [OutlineData.Evidence]
  @State private var showing = false
  var body: some View {
    HStack(spacing: 8) {
      if let source = tag.source {
        Label(source == "user" ? "You" : source, systemImage: source == "user" ? "person" : "sparkle")
      }
      if let learned = tag.learned { Label("learned \(learned)", systemImage: "calendar") }
      if let effective = tag.effective { Label("happened \(effective)", systemImage: "clock") }
      if tag.verified { Label("verified", systemImage: "checkmark.seal") }
      if let level = tag.sensitivity { Label(level, systemImage: "lock") }
      if !evidence.isEmpty {
        Button("\(evidence.count) \(evidence.count == 1 ? "source" : "sources")", systemImage: "text.quote") {
          showing = true
        }
        .buttonStyle(.link)
        .popover(isPresented: $showing, arrowEdge: .bottom) {
          ScrollView {
            VStack(alignment: .leading, spacing: 12) {
              ForEach(evidence, id: \.self) { record in
                VStack(alignment: .leading, spacing: 4) {
                  Text(
                    [
                      record.source == "user" ? "You" : record.source,
                      record.via.map { "via \($0)" }, "captured \(record.captured)",
                      record.learned.map { "learned \($0)" }, record.effective.map { "happened \($0)" },
                    ].compactMap { $0 }.joined(separator: " · ")
                  ).font(.caption.bold())
                  if let conversation = record.conversation {
                    Label(conversation, systemImage: "bubble.left.and.bubble.right").font(.caption)
                  }
                  if let excerpt = record.excerpt {
                    Text("“\(excerpt)”").font(.callout).foregroundStyle(.secondary).textSelection(.enabled)
                  }
                }
              }
            }.padding()
          }.frame(width: 360).frame(maxHeight: 320)
        }
      }
    }
    .labelStyle(.titleAndIcon)
    .font(.caption)
    .foregroundStyle(.secondary)
  }
}
