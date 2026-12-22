import SwiftUI

struct ChatAccessSettings: View {
  @AppStorage("offerFullChatAccess") private var enabled = false
  var body: some View {
    Section {
      Toggle("Offer Full access in off-air chats", isOn: $enabled)
        .onChange(of: enabled) {
          if !enabled { for item in Brain.shared.chat.items { item.room.edits.revoke() } }
        }
    } footer: {
      Text("An AI could replace text documents without asking. Choose access for each AI in the chat. Full access is limited to document edits in this build.")
    }
  }
}

struct ChatAccessView: View {
  @ObservedObject var room: WavRRoom
  @ObservedObject var edits: ChatEdits
  @ObservedObject private var catalog = ChatSnippets.shared
  @AppStorage("offerFullChatAccess") private var full = false
  var body: some View {
    if !room.onAir, room.computerUse == .off, !catalog.references.isEmpty {
      let selected = catalog.references.filter { edits.approvedReferences.contains($0.id) }
      Menu {
        ForEach(catalog.references) { reference in
          Toggle(reference.name, isOn: Binding(get: { edits.approvedReferences.contains(reference.id) },
            set: { edits.allowReference(reference, allowed: $0) }))
        }
        Text("Only chat AIs you message from this Mac can look up shared references. Gemini may register the tool server.")
      } label: {
        Label(selected.isEmpty ? "Share a reference" : "Shared · " + selected.map(\.name).joined(separator: ", "), systemImage: "book")
      }.fixedSize(horizontal: false, vertical: true).disabled(!room.typing.isEmpty)
    }
    if !room.folders.isEmpty {
      HStack {
        Menu {
          ForEach(room.members) { member in
            if case .command = member.engine {
              Menu(member.name) {
                ForEach(ChatAccess.allCases.filter { $0.allowed(desktop: true, onAir: room.onAir, enabled: full) }) { mode in
                  Button {
                    edits.set(mode, for: member, in: room)
                  } label: {
                    if (edits.modes[member.id] ?? .read) == mode {
                      Label(mode.rawValue, systemImage: "checkmark")
                    } else { Text(mode.rawValue) }
                  }
                }
              }
            }
          }
          Divider()
          Text("Existing text documents only. No commands or other tools.")
          Text("Gemini may register EditR’s tool server in its settings.")
        } label: {
          Label(edits.modes.isEmpty ? "Read only" : "Folder access", systemImage: "lock.shield")
        }.fixedSize()
        ForEach(room.members) { member in
          if let mode = edits.modes[member.id] {
            Text("\(member.name) · \(mode.rawValue)").foregroundStyle(.orange)
          }
        }
      }.editrFont(.caption)
    }
    if let request = edits.pending {
      VStack(alignment: .leading) {
        Text("\(edits.member?.name ?? "AI") wants to replace \(request.original.path)")
          .editrFont(.callout, weight: .semibold).textSelection(.enabled)
        ScrollView {
          Text(String(decoding: request.replacement, as: UTF8.self)).textSelection(.enabled)
        }.frame(maxHeight: 160)
        HStack {
          Button("Decline") { edits.decide(request.id, allow: false) }
          Button("Approve") { edits.decide(request.id, allow: true) }
        }
      }.padding(12).background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12))
    }
  }
}
