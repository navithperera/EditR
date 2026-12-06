import CoreImage.CIFilterBuiltins
import SwiftUI

/// Settings › Devices: pair Android phones and choose what each one may do.
struct PhoneSettings: View {
  @EnvironmentObject var brain: Brain
  @ObservedObject var server: CompanionServer
  @State private var pairing = false
  @State private var removing: CompanionServer.Device?
  var body: some View {
    Form {
      Section {
        Toggle(isOn: $server.enabled) {
          VStack(alignment: .leading, spacing: 2) {
            Text("Let paired phones connect")
            Text(status).editrFont(.caption).foregroundStyle(.secondary)
          }
        }
        if !server.issue.isEmpty {
          Label(server.issue, systemImage: "exclamationmark.triangle").editrFont(.callout).foregroundStyle(.orange)
        }
        Button("Pair a Phone or Mac…", systemImage: "qrcode") {
          server.beginPairing()
          pairing = true
        }
      } footer: {
        Text(
          "Install EditR on your Android phone, or open EditR on another Mac, then pair it here. Phones connect to this Mac directly over your network, with keys only your Mac and phone know, and only while EditR is open. Turn on Show EditR in Menu Bar in General to keep your phone connected after closing the window."
        )
      }
      AwayFromHome(server: server)
      OtherMacsSection(links: brain.macLinks)
      ForEach(server.devices) { device in
        PhoneRow(server: server, device: device, online: server.connected.contains(device.id), level: level(device)) {
          removing = device
        }
      }
    }
    .sheet(isPresented: $pairing, onDismiss: { server.endPairing() }) {
      PairingSheet(server: server) { pairing = false }
    }
    .confirmationDialog(
      "Remove \(removing?.name ?? "this phone")?", isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } })
    ) {
      Button("Remove Phone", role: .destructive) {
        if let device = removing { Task { await server.remove(device) } }
        removing = nil
      }
    } message: {
      Text("It can't connect again until you pair it anew, and it deletes the memories it kept for offline reading.")
    }
  }
  private var status: String {
    guard server.enabled else { return "Off. Phones can't reach this Mac." }
    guard server.listening else { return "Starting…" }
    let online = server.connected.count
    return online == 0
      ? "On. No phone is connected right now."
      : "On. \(online) phone\(online == 1 ? " is" : "s are") connected."
  }
  private func level(_ device: CompanionServer.Device) -> String {
    brain.config?.clients?[device.client] ?? "personal"
  }
}

/// One paired phone and what it may do.
private struct PhoneRow: View {
  @ObservedObject var server: CompanionServer
  let device: CompanionServer.Device
  let online: Bool
  let level: String
  let remove: () -> Void
  var body: some View {
    Section {
      if device.isMac {
        Picker("Can see", selection: Binding(get: { level }, set: { new in Task { await server.setLevel(device, new) } })) {
          Text("Normal memories").tag("normal")
          Text("Normal and personal").tag("personal")
          Text("Everything, including private").tag("private")
        }
        HStack {
          Spacer()
          Button("Remove Mac…", systemImage: "trash", role: .destructive, action: remove)
        }
      } else {
      Picker("Memory changes", selection: binding(\.changes)) {
        Text("Read only").tag("read")
        Text("Suggest, for my review").tag("suggest")
        Text("Full access, no review").tag("full")
      }
      Picker("Can see", selection: Binding(get: { level }, set: { new in Task { await server.setLevel(device, new) } })) {
        Text("Normal memories").tag("normal")
        Text("Normal and personal").tag("personal")
        Text("Everything, including private").tag("private")
      }
      Toggle("Approve and reject changes from this phone", isOn: binding(\.approve))
      Picker("Chats", selection: binding(\.chat)) {
        Text("Off").tag("off")
        Text("Read").tag("read")
        Text("Read and post").tag("post")
      }
      Picker("AI permission requests", selection: binding(\.requests)) {
        Text("Off").tag("off")
        Text("See them").tag("see")
        Text("See and answer").tag("answer")
      }
      Picker("Computer Use", selection: Binding(get: { device.computerAccess }, set: { new in
        var changed = device
        changed.computer = new
        server.update(changed)
      })) {
        Text("Off").tag("off")
        Text("Follow and stop").tag("watch")
        Text("Control").tag("control")
      }
      HStack {
        Spacer()
        Button("Remove Phone…", systemImage: "trash", role: .destructive, action: remove)
      }
      }
    } header: {
      HStack(spacing: 8) {
        Circle().fill(online ? Color.green : Color.secondary.opacity(0.4)).frame(width: 8, height: 8)
        Image(systemName: device.isMac ? "laptopcomputer" : "smartphone").foregroundStyle(.secondary)
        Text(device.name)
        if !device.model.isEmpty && device.model != device.name {
          Text(device.model).foregroundStyle(.secondary)
        }
        Spacer()
        Text(online ? "Connected" : device.lastSeen.map { "Last seen \($0.formatted(.relative(presentation: .named)))" } ?? "Not connected yet")
          .foregroundStyle(.secondary)
      }
    } footer: {
      Text(footer)
    }
  }
  private var footer: String {
    if device.isMac {
      return "\(device.name) can see and copy this Mac's memories up to this level. It can't change anything here. To let it replace its memories with this Mac's, choose Everything, including private."
    }
    var parts: [String] = []
    switch device.changes {
    case "read": parts.append("Memories added or edited on this phone are refused.")
    case "full": parts.append("Memories added or edited on this phone are saved at once, without review. Each change still shows in History.")
    default: parts.append("Memories added or edited on this phone wait in the Review Queue for you.")
    }
    switch device.computerAccess {
    case "watch": parts.append("The phone shows what Computer Use is doing and can stop it.")
    case "control":
      parts.append("The phone can also choose a chat's Computer Use mode, answer its approvals, pause it, and steer it by typing or Live voice.")
    default: break
    }
    if device.requests == "answer" || device.computerAccess == "control" {
      parts.append("Allow and Deny from the phone need its fingerprint or face.")
    }
    return parts.joined(separator: " ")
  }
  private func binding<T>(_ key: WritableKeyPath<CompanionServer.Device, T>) -> Binding<T> {
    Binding(
      get: { device[keyPath: key] },
      set: { value in
        var changed = device
        changed[keyPath: key] = value
        server.update(changed)
      })
  }
}

/// The QR code and code a phone uses to pair, then the number check.
private struct PairingSheet: View {
  @ObservedObject var server: CompanionServer
  let done: () -> Void
  @State private var confirming = false
  var body: some View {
    VStack(spacing: 18) {
      if let waiting = server.pairing?.waiting {
        Image(systemName: "smartphone").font(.system(size: 40)).foregroundStyle(.tint)
        Text("Pair “\(waiting.name)”?").editrFont(.title2)
        Text("Check that your phone shows this number:").foregroundStyle(.secondary)
        Text(waiting.number.prefix(3) + " " + waiting.number.suffix(3))
          .font(.system(size: 40, weight: .semibold, design: .monospaced))
        Text("If the numbers are different, choose Don't Pair: something else may be pretending to be your Mac or phone.")
          .editrFont(.caption).foregroundStyle(.secondary).multilineTextAlignment(.center)
        HStack {
          Button("Don't Pair", role: .cancel) { done() }
          Button("Pair") {
            confirming = true
            Task {
              await server.confirmPairing()
              done()
            }
          }.keyboardShortcut(.defaultAction).disabled(confirming)
        }
      } else if let pairing = server.pairing, let link = server.pairingLink {
        Text("Pair a Phone or Mac").editrFont(.title2)
        Text("In EditR on your phone, scan this code. On another Mac, choose Connect to Another Mac in Settings › Devices and enter the code below.")
          .foregroundStyle(.secondary).multilineTextAlignment(.center)
        if let image = Self.qr(link) {
          Image(nsImage: image).interpolation(.none).resizable().frame(width: 220, height: 220)
            .padding(10).background(.white, in: RoundedRectangle(cornerRadius: 12))
        }
        VStack(spacing: 4) {
          Text("Or enter this code").editrFont(.caption).foregroundStyle(.secondary)
          Text(pairing.code.prefix(4) + " " + pairing.code.suffix(4))
            .font(.system(size: 28, weight: .semibold, design: .monospaced)).textSelection(.enabled)
        }
        TimelineView(.periodic(from: .now, by: 1)) { context in
          let left = max(0, Int(pairing.expires.timeIntervalSince(context.date)))
          Text(left > 0 ? "The code works for \(left / 60):\(String(format: "%02d", left % 60))" : "The code expired. Close and try again.")
            .editrFont(.caption).foregroundStyle(.secondary).monospacedDigit()
        }
        Button("Cancel", role: .cancel) { done() }.keyboardShortcut(.cancelAction)
      } else if server.pairing == nil && !confirming {
        Image(systemName: "xmark.shield").font(.system(size: 36)).foregroundStyle(.secondary)
        Text("Pairing closed").editrFont(.title2)
        Text("Too many wrong codes were tried. Choose Pair a Phone or Mac again for a new code.")
          .foregroundStyle(.secondary).multilineTextAlignment(.center)
        Button("Close") { done() }.keyboardShortcut(.defaultAction)
      } else {
        ProgressView("Preparing…")
      }
    }
    .padding(28).frame(width: 380)
  }
  static func qr(_ text: String) -> NSImage? {
    let filter = CIFilter.qrCodeGenerator()
    filter.message = Data(text.utf8)
    filter.correctionLevel = "M"
    guard let output = filter.outputImage?.transformed(by: .init(scaleX: 8, y: 8)),
      let cg = CIContext().createCGImage(output, from: output.extent)
    else { return nil }
    return NSImage(cgImage: cg, size: NSSize(width: output.extent.width, height: output.extent.height))
  }
}

/// Whether phones can reach this Mac away from home, through Tailscale or another VPN.
private struct AwayFromHome: View {
  @ObservedObject var server: CompanionServer
  var body: some View {
    Section {
      let tailscale = server.remote.filter(\.tailscale)
      if let first = tailscale.first {
        Label {
          VStack(alignment: .leading, spacing: 2) {
            Text("Phones can reach this Mac from anywhere through Tailscale")
            Text(([server.tailscaleName].compactMap { $0 } + [first.address]).joined(separator: " · "))
              .editrFont(.caption).foregroundStyle(.secondary).textSelection(.enabled)
          }
        } icon: {
          Image(systemName: "globe").foregroundStyle(.green)
        }
      } else if let vpn = server.remote.first {
        Label {
          VStack(alignment: .leading, spacing: 2) {
            Text("A VPN is on: phones on the same VPN can reach this Mac")
            Text(vpn.address).editrFont(.caption).foregroundStyle(.secondary).textSelection(.enabled)
          }
        } icon: {
          Image(systemName: "network").foregroundStyle(.blue)
        }
      } else {
        Label {
          VStack(alignment: .leading, spacing: 2) {
            Text("Phones connect on the same Wi-Fi")
            Text("To connect from anywhere, install Tailscale on this Mac and your phone and sign in to both.")
              .editrFont(.caption).foregroundStyle(.secondary)
          }
        } icon: {
          Image(systemName: "wifi").foregroundStyle(.secondary)
        }
      }
    } header: {
      Text("Away from home")
    } footer: {
      Text(
        "Paired phones learn this Mac's addresses each time they connect, so once they've connected at home with Tailscale on, they find it anywhere. You can also type an address on the phone in Settings › Your Mac. Your Mac must be awake with EditR open."
      )
    }
    .task {
      while !Task.isCancelled {
        await server.refreshRemote()
        try? await Task.sleep(for: .seconds(10))
      }
    }
  }
}
