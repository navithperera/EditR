import SwiftUI

struct ReviewDetail: View {
  let proposal: Proposal
  @EnvironmentObject var brain: Brain
  @State private var diff: Difference?
  @State private var retry = 0
  @State private var diffError = ""
  @State private var mode = "Side by Side"
  @State private var editing = false
  @State private var edited = ""
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text(proposal.target_path).editrFont(.title2)
      HStack {
        Text(proposal.source_ai).editrChip()
        Text(proposal.reason)
      }
      if let others = proposal.same_target, !others.isEmpty {
        let sources = brain.proposals.filter { others.contains($0.proposal_id) }.map(\.source_ai)
        Label(
          others.count == 1
            ? "Another pending proposal\(sources.first.map { " from \($0)" } ?? "") also changes this note. Approving one makes the other out of date."
            : "\(others.count) other pending proposals also change this note. Approving one makes the others out of date.",
          systemImage: "exclamationmark.triangle"
        ).foregroundStyle(.orange)
      }
      Picker("Show changes", selection: $mode) {
        Text("Before and after").tag("Side by Side")
        Text("In one column").tag("Unified")
      }.pickerStyle(.segmented)
      if let diff {
        if editing {
          TextEditor(text: $edited).editrMono(.body)
        } else if mode == "Unified" {
          DiffLines(lines: diff.hunks)
        } else {
          HSplitView {
            DiffLines(lines: diff.hunks.filter { $0.kind != "insert" })
            DiffLines(lines: diff.hunks.filter { $0.kind != "delete" })
          }
        }
      } else if !diffError.isEmpty {
        ContentUnavailableView {
          Label("Couldn’t load changes", systemImage: "exclamationmark.triangle")
        } description: {
          Text(diffError)
        } actions: {
          Button("Try Again") { retry += 1 }
        }
      } else {
        ProgressView()
      }
      HStack {
        Button(editing ? "Save & Approve" : "Approve") {
          brain.change(
            ["proposals", "approve", "--id", proposal.id]
              + (editing ? ["--override-content-stdin"] : []), input: editing ? edited : nil)
        }.editrButton(.primary).disabled(diff == nil)
        if proposal.action != "delete" {
          Button(editing ? "Cancel Edit" : "Edit & Approve") {
            edited = diff?.new ?? ""
            editing.toggle()
          }.disabled(diff == nil)
        }
        Button("Reject", systemImage: "xmark.circle") { brain.change(["proposals", "reject", "--id", proposal.id]) }
      }.padding(.top, 6)
    }.padding().task(id: retry) {
      diffError = ""
      do {
        diff = try await brain.engine.run(
          ["proposals", "diff", "--id", proposal.id] + brain.guardArgs, as: Difference.self)
      } catch { diffError = error.localizedDescription }
    }
  }
}
struct DiffLines: View {
  let lines: [Difference.Line]
  var body: some View {
    ScrollView([.horizontal, .vertical]) {
      LazyVStack(alignment: .leading, spacing: 0) {
        ForEach(Array(lines.enumerated()), id: \.offset) { _, l in
          HStack(alignment: .top) {
            Text(l.kind == "insert" ? "+" : l.kind == "delete" ? "−" : " ")
              .accessibilityLabel(l.kind == "insert" ? "Added" : l.kind == "delete" ? "Removed" : "")
            Text("\(l.old_line ?? l.new_line ?? 0)").foregroundStyle(.secondary)
            Text(l.text.trimmingCharacters(in: .newlines)).textSelection(.enabled)
          }.frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 5).background(
            l.kind == "insert"
              ? Color.green.opacity(0.15)
              : l.kind == "delete" ? Color.red.opacity(0.15) : Color.clear)
        }
      }.editrMono(.caption)
    }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
  }
}
struct ConflictDetail: View {
  let conflict: Conflict
  @EnvironmentObject var brain: Brain
  @State private var merge = false
  @State private var text = ""
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text(conflict.target_path).editrFont(.title2)
      Text(conflict.source_ai).foregroundStyle(.secondary)
      HSplitView {
        comparison("Existing note", conflict.existing)
        comparison("Incoming claim", conflict.incoming)
      }
      if merge { TextEditor(text: $text).editrMono(.body) }
      HStack {
        Button("Keep What I Have", systemImage: "checkmark.shield") { resolve("keep_existing") }
        Button("Use the New Version", systemImage: "arrow.down.circle") { resolve("use_incoming") }
        Button(merge ? "Save Merge" : "Edit & Merge") {
          if merge {
            resolve("custom")
          } else {
            text = conflict.existing + "\n\n" + conflict.incoming
            merge = true
          }
        }
      }.editrButton()
    }.padding()
  }
  func comparison(_ name: String, _ text: String) -> some View {
    ScrollView {
      VStack(alignment: .leading) {
        Text(name).editrFont(.headline)
        Text(text).textSelection(.enabled)
      }.padding(8).frame(maxWidth: .infinity, alignment: .leading)
    }
  }
  func resolve(_ value: String) {
    brain.change(
      ["conflicts", "resolve", "--id", conflict.id, "--resolution", value]
        + (value == "custom" ? ["--content-stdin"] : []), input: value == "custom" ? text : nil)
  }
}
struct TimelineDetail: View {
  let revision: Revision
  @EnvironmentObject var brain: Brain
  @State private var patch = ""
  @State private var confirm = false
  @State private var path = ""
  struct RestorePlan: Decodable {
    let trash: [String], expected_state: String
    var message: String {
      trash.isEmpty ? "No notes will move to Trash." : "These notes will move to Trash:\n" + trash.joined(separator: "\n")
    }
  }
  @State private var plan: RestorePlan?
  @State private var restoreArgs: [String] = []
  struct Patch: Decodable { let diff: String }
  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text(revision.message).editrFont(.title2)
      Text(revision.timestamp).foregroundStyle(.secondary)
      ScrollView([.horizontal, .vertical]) {
        Text(patch).editrMono(.caption).textSelection(.enabled)
      }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
      TextField("Only this note (optional)", text: $path, prompt: Text("projects/garden-planner.md"))
      Button(path.isEmpty ? "Restore Every Note to This Point…" : "Restore This Note…") {
        let target = path
        let args = ["--commit", revision.commit] + (target.isEmpty ? [] : ["--path", target])
        let scope = brain.guardArgs
        Task {
          do {
            let preview = try await brain.engine.run(["timeline", "preview"] + args + scope, as: RestorePlan.self)
            guard target == path, scope == brain.guardArgs else { return }
            plan = preview
            restoreArgs = args
            confirm = true
          } catch { brain.error = error.localizedDescription }
        }
      }
    }.padding().confirmationDialog("Restore the selected version?", isPresented: $confirm) {
      Button("Restore", systemImage: "clock.arrow.circlepath") {
        if let plan { brain.change(["timeline", "revert"] + restoreArgs + ["--expected-state", plan.expected_state]) }
      }
    } message: { Text(plan?.message ?? "") }.task {
      do {
        patch = try await brain.engine.run(
          ["timeline", "show", "--commit", revision.commit] + brain.guardArgs, as: Patch.self
        ).diff
      } catch { brain.error = error.localizedDescription }
    }
  }
}
