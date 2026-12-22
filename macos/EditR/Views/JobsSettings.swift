import UniformTypeIdentifiers
import SwiftUI

struct JobsSettings: View {
  @ObservedObject var jobs = ChatJobs.shared
  @State private var edit: ChatJob?
  var body: some View {
    Section {
      ForEach(jobs.state.jobs) { job in
        HStack {
          Button(job.name) { edit = job }.buttonStyle(.link)
          Spacer()
          Text(job.enabled ? (job.useAuto == true ? "Auto" : job.member.name) : "Off").foregroundStyle(.secondary)
          Button("Run") { jobs.run(job) }.disabled(!job.enabled)
          Button("Delete", systemImage: "trash", role: .destructive) {
            jobs.update(job, delete: true)
          }.labelStyle(.iconOnly)
        }
      }
      Button("New Job…", systemImage: "clock.badge.plus") { edit = ChatJob() }
      if !jobs.issue.isEmpty {
        Text(jobs.issue).foregroundStyle(.orange)
        Button("Resume waiting jobs") { _ = jobs.release() }
      }
      ForEach(jobs.state.projects.keys.sorted(), id: \.self) { path in
        HStack {
          Text(jobs.state.projects[path] ?? path).help(path)
          Spacer()
          Button("Forget project") { jobs.project(URL(fileURLWithPath: path), name: nil) }
        }
      }
    } header: { Text("Jobs and projects") } footer: {
      Text("Jobs run while EditR is open, with read-only access and web search off. File changes trigger the prompt without sending file contents. Use a shared folder’s menu to add a project.")
    }.sheet(item: $edit) { job in JobEditor(job: job) }
  }
}

struct JobEditor: View {
  @State var job: ChatJob
  @Environment(\.dismiss) var dismiss
  @ObservedObject var jobs = ChatJobs.shared
  @ObservedObject var levels = ChatLevels.shared
  @ObservedObject private var flows = WorkflowRecorder.shared
  @State private var folderPicker = false
  var body: some View {
    VStack {
      Form {
        Toggle("Enabled", isOn: $job.enabled)
        TextField("Job name", text: $job.name)
        TextField("What should the AI do?", text: $job.prompt, axis: .vertical).lineLimit(3...6)
        Menu("AI · " + (job.useAuto == true ? "Auto" : job.member.name)) {
          Button("Auto") { job.useAuto = true }
          ForEach(Array(levels.stops.enumerated()), id: \.offset) { _, model in
            Button(model.name + " " + model.effort) { job.useAuto = nil; job.member = model }
          }
          Button("Apple Intelligence") { job.useAuto = nil; job.member = MixRMember(engine: .apple) }
        }
        Picker("Run", selection: $job.trigger) {
          Text("Daily").tag("daily")
          Text("Weekly").tag("weekly")
          Text("Every few hours").tag("interval")
          Text("When a folder changes").tag("folder")
          Text("With a new memory").tag("memory")
          Text("From my phone").tag("phone")
        }
        if ["daily","weekly","interval"].contains(job.trigger) {
          DatePicker("First run", selection: Binding(get: { Date(timeIntervalSince1970: Double(job.next)) },
            set: { job.next = Int($0.timeIntervalSince1970) }))
          if job.trigger == "interval" { Stepper("Every \(job.hours) hours", value: $job.hours, in: 1...8760) }
        }
        if job.trigger == "folder" {
          Button(job.folder.isEmpty ? "Choose Folder…" : job.folder) { folderPicker = true }
            .fileImporter(isPresented: $folderPicker, allowedContentTypes: [.folder]) { result in
              if let url = try? result.get() { job.folder = ChatFolders.resolved(url) }
            }
        }
        if !flows.saved.isEmpty || job.workflow != nil {
          Picker("Offer after the reply", selection: $job.workflow) {
            Text("No workflow").tag(UUID?.none)
            ForEach(flows.saved) { flow in Text(flow.name).tag(Optional(flow.id)) }
            if let id = job.workflow, !flows.saved.contains(where: { $0.id == id }) {
              Text("Removed workflow").tag(Optional(id))
            }
          }
          Text("Review each step on this Mac. Nothing runs automatically.").foregroundStyle(.secondary)
        }
        Toggle("Notify connected phones", isOn: $job.notify)
        if !jobs.issue.isEmpty { Text(jobs.issue).foregroundStyle(.orange) }
      }.formStyle(.grouped)
      HStack {
        Spacer()
        Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
        Button("Save") {
          if job.trigger != "folder" { job.folder = "" }
          jobs.update(job)
          if jobs.issue.isEmpty { dismiss() }
        }.keyboardShortcut(.defaultAction)
      }.padding()
    }.frame(width: 460, height: 500).editrCanvas()
  }
}

struct ProjectSetup: View {
  let folder: URL
  @State var name: String
  @State private var notes = ""
  @Environment(\.dismiss) var dismiss
  @ObservedObject var jobs = ChatJobs.shared
  var body: some View {
    VStack(alignment: .leading) {
      Text("Add a project").editrFont(.title3, weight: .semibold)
      Text(folder.path).foregroundStyle(.secondary)
      Text("Each chat sharing this folder can send matching text excerpts and the project note with this name to its AIs. EditR indexes text files on this Mac when you ask.")
      TextField("Project name", text: $name)
      TextField("Notes to send to the memory organizer (optional)", text: $notes, axis: .vertical).lineLimit(3...6)
      HStack {
        Spacer()
        Button("Cancel") { dismiss() }
        Button("Add Project") {
          jobs.project(folder, name: name)
          guard jobs.state.projects[folder.path] == name else { return }
          if !notes.isEmpty { Brain.shared.organize("Project \(name)\n" + notes, source: "EditR") }
          dismiss()
        }.disabled(name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || Brain.shared.importing)
      }
    }.padding(20).frame(width: 440).editrCanvas()
  }
}

struct WorkflowSettings: View {
  @ObservedObject var recorder = WorkflowRecorder.shared
  @State private var input = ""
  var body: some View {
    Section {
      ForEach(recorder.saved) { flow in
        HStack {
          Text(flow.name)
          Spacer()
          Button("Edit") { recorder.draft = flow }
          Button("Review and Run") { recorder.review(flow) }
          Button("Delete", systemImage: "trash", role: .destructive) { recorder.save(flow, delete: true) }
            .labelStyle(.iconOnly)
        }.disabled(recorder.recording || recorder.index != nil || recorder.working)
      }
      if let index = recorder.index, recorder.draft.steps.indices.contains(index) {
        let step = recorder.draft.steps[index]
        Text("Step \(index + 1) of \(recorder.draft.steps.count) · \(step)")
        if step == RecordedWorkflow.placeholder {
          TextField("Text for this step", text: $input)
          Text("Do not enter passwords or codes. The Computer Use model receives this text.")
        }
        HStack {
          Button("Stop") { recorder.stop(); input = "" }
          Button("Skip Step") { recorder.skip(); input = "" }.disabled(recorder.working)
          Button("Approve Step") { recorder.approve(input); input = "" }
            .disabled(recorder.working || (step == RecordedWorkflow.placeholder && input.isEmpty))
        }
      } else {
        TextField("Workflow name", text: $recorder.draft.name)
        TextEditor(text: Binding(get: { recorder.draft.steps.joined(separator: "\n") },
          set: { recorder.draft.steps = $0.components(separatedBy: "\n") })).frame(height: 110)
          .disabled(recorder.recording)
        HStack {
          if recorder.recording {
            Button("Stop Recording", systemImage: "stop.circle") { recorder.stop() }
          } else {
            Button("Record", systemImage: "record.circle") { recorder.start() }
            Button("Save Workflow") { recorder.save(recorder.draft) }.disabled(recorder.draft.steps.isEmpty)
          }
        }
      }
      if !recorder.issue.isEmpty { Text(recorder.issue).foregroundStyle(.secondary) }
    } header: { Text("Workflows") } footer: {
      Text("Record app switches and labelled clicks. Text fields become placeholders. Review labels before saving. Use one Open, Click, Wait or Type step per line. Every step needs approval.")
    }.onDisappear { recorder.stop(); input = "" }
  }
}

/// A suggestion is inert. Keep the reviewed steps separate from the editor
/// and never hand the AI, a schedule or a phone a playback handle.
struct WorkflowOffer: View {
  let flow: RecordedWorkflow
  @ObservedObject var room: WavRRoom
  @ObservedObject private var library = WorkflowRecorder.shared
  @StateObject private var player = WorkflowRecorder(playbackOnly: true)
  @State private var input = ""
  @State private var started = false
  var body: some View {
    VStack(alignment: .leading, spacing: 6) {
      HStack {
        Label(flow.name, systemImage: "list.number")
        Spacer()
        Button(player.working ? "Stop" : "Dismiss") { finish() }
      }
      if !library.saved.contains(flow) {
        Text("This workflow changed. Choose it again.")
      } else if !started {
        DisclosureGroup("Review \(flow.steps.count) steps") {
          ScrollView {
            VStack(alignment: .leading) {
              ForEach(Array(flow.steps.enumerated()), id: \.offset) { i, step in
                Text(verbatim: "\(i + 1). " + step)
              }
            }
          }.frame(maxHeight: 120)
        }
        Button("Review One Step at a Time") { player.review(flow); started = true }
      } else if let i = player.index, flow.steps.indices.contains(i) {
        Text(verbatim: "\(i + 1) of \(flow.steps.count) · " + flow.steps[i])
        if flow.steps[i] == RecordedWorkflow.placeholder {
          TextField("Text for this step", text: $input)
          Text("The local model sees this text. Never enter passwords or codes.")
        }
        HStack {
        Button("Skip Step") { player.skip(); input = "" }.disabled(player.working)
        Button("Approve Step") {
          guard room.live, room.workflowOffer == flow, library.saved.contains(flow),
            room.computerUse == .off, !library.recording, !library.working else { return }
          player.approve(input)
          input = ""
        }.disabled(player.working || library.working || library.recording || room.computerUse != .off ||
          (flow.steps[i] == RecordedWorkflow.placeholder && input.isEmpty))
        }
      } else { Text("Review ended.") }
      if !player.issue.isEmpty { Text(verbatim: player.issue).lineLimit(3).foregroundStyle(.secondary) }
    }.editrFont(.callout).padding(8).editrCard().padding(.horizontal, 12)
      .onDisappear { player.stop(); input = "" }
  }
  private func finish() {
    player.stop()
    input = ""
    if room.workflowOffer == flow { room.workflowOffer = nil }
  }
}
