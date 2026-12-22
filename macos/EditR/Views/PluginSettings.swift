import SwiftUI
import UniformTypeIdentifiers

struct PluginSettings: View {
  @ObservedObject private var store = ChatSnippets.shared
  @ObservedObject private var recorder = WorkflowRecorder.shared
  @State private var picking = false
  @State private var folder: URL?
  @State private var reviewing: ChatPlugin?
  @State private var job: ChatJob?
  @State private var issue = ""

  var body: some View {
    Section {
      ForEach(store.plugins) { plugin in
        HStack {
          Toggle(plugin.manifest.name, isOn: Binding(get: { plugin.enabled }, set: { on in
            if on { folder = nil; reviewing = plugin }
            else { revoke(plugin); Task { await store.updatePlugins("disable", package: plugin) } }
          }))
          Button("Remove", role: .destructive) {
            revoke(plugin)
            Task { await store.updatePlugins("remove", package: plugin) }
          }
        }
        if plugin.enabled {
          ForEach(plugin.manifest.jobs, id: \.name) { entry in
            Button("New job from " + entry.name + "…") {
              job = ChatJob(name: entry.name, prompt: entry.text, enabled: false)
            }
          }
          ForEach(plugin.manifest.workflows, id: \.name) { entry in
            Button("Copy " + entry.name + " to Workflows") {
              recorder.draft = RecordedWorkflow(name: entry.name, steps: entry.steps)
            }.disabled(recorder.recording || recorder.working || recorder.index != nil ||
              !recorder.draft.name.isEmpty || !recorder.draft.steps.isEmpty)
          }
        }
      }
      Button("Choose Plugin Folder…", systemImage: "puzzlepiece.extension") { picking = true }
      if !issue.isEmpty { Text(issue).foregroundStyle(.orange) }
      if !store.pluginError.isEmpty {
        Text(store.pluginError).foregroundStyle(.orange)
        Button("Reload") { Task { await store.updatePlugins() } }
      }
    } header: { Text("Plugins") } footer: {
      Text("Review every prompt. Enabled prompts appear in chats and on phones allowed to post. Jobs and workflows you copy belong to you and stay after removal.")
    }.disabled(store.changing)
      .task { await store.updatePlugins() }
      .fileImporter(isPresented: $picking, allowedContentTypes: [.folder]) { selection in
        Task { @MainActor in
          do {
            let url = try selection.get()
            let plugin = try await EditrEngineClient().run(["plugins","review","--path",url.path], as: ChatPlugin.self)
            folder = url
            issue = ""
            reviewing = plugin
          } catch { issue = error.localizedDescription }
        }
      }
      .sheet(item: $job) { JobEditor(job: $0) }
      .sheet(item: $reviewing) { plugin in
        VStack(alignment: .leading, spacing: 12) {
          Text(plugin.manifest.name).editrFont(.title3, weight: .semibold)
          Text(plugin.id).foregroundStyle(.secondary)
          Text("Prompts use existing chat access. Sharing a reference adds a read-only lookup tool for that chat. Review steps before running a workflow.")
          ScrollView {
            VStack(alignment: .leading, spacing: 10) {
              prompts("Snippet", plugin.manifest.snippets)
              prompts("Skill", plugin.manifest.skills)
              prompts("Reference · off in each chat", plugin.manifest.references ?? [])
              prompts("Job", plugin.manifest.jobs)
              ForEach(plugin.manifest.workflows, id: \.name) { flow in
                Text("Workflow · " + flow.name).bold()
                Text(verbatim: flow.steps.joined(separator: "\n"))
              }
            }.textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
          }
          HStack {
            Spacer()
            Button("Cancel") { reviewing = nil }.keyboardShortcut(.cancelAction)
            Button(folder == nil ? "Enable" : "Install Switched Off") {
              let source = folder
              reviewing = nil
              Task { await store.updatePlugins(source == nil ? "enable" : "install", package: plugin, path: source) }
            }
          }
        }.padding().frame(width: 480, height: 460).editrCanvas()
      }
  }

  private func revoke(_ plugin: ChatPlugin) {
    for item in Brain.shared.chat.items { item.room.edits.revokePlugin(plugin.digest) }
  }

  private func prompts(_ label: String, _ list: [ChatPlugin.Prompt]) -> some View {
    ForEach(list, id: \.name) { prompt in
      Text(label + " · " + prompt.name).bold()
      Text(verbatim: prompt.text)
    }
  }
}
