import AppKit
@preconcurrency import AVFoundation
import Combine

/// Capture is tied to a physical hot key hold and the room selected at key down.
@MainActor final class PushToTalk: ObservableObject {
  static let shared = PushToTalk()
  @Published private(set) var held = false
  private var recording: Dictation?
  private var limit: Task<Void,Never>?
  private weak var item: ChatHub.Item?
  private let voice = AVSpeechSynthesizer()
  private var code = ""
  private var cancelMonitor: Any?

  func press() {
    let brain = Brain.shared
    guard !held, recording == nil, brain.vault != nil, !LiveVoice.shared.on else { return }
    let chat = brain.chat.shown.flatMap { $0.room.live ? $0 : nil } ?? brain.chat.freshSolo()
    voice.stopSpeaking(at: .immediate)
    held = true
    cancelMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
      if event.keyCode == 53 {
        MainActor.assumeIsolated {
          PushToTalk.shared.item = nil
          PushToTalk.shared.release()
        }
        return nil
      }
      return event
    }
    item = chat
    code = chat.room.code
    let mic = Dictation()
    recording = mic
    brain.area = .chat
    QuickAccess.shared.showMain()
    limit = Task {
      do { try await Task.sleep(for: .seconds(90)) } catch { return }
      release()
    }
    Task {
      guard recording === mic, held else { return }
      await mic.start()
      guard recording === mic, held else { mic.stop(); return }
      if !mic.listening { chat.room.issue = mic.issue; release() }
    }
  }

  func release() {
    guard held, let mic = recording else { return }
    held = false
    if let cancelMonitor { NSEvent.removeMonitor(cancelMonitor); self.cancelMonitor = nil }
    limit?.cancel()
    mic.stop()
    Task {
      defer { recording = nil }
      let words = await mic.finalWords()
      guard let item, item.room.live, item.room.code == code,
        Brain.shared.chat.shown === item, !words.isEmpty else { return }
      let room = item.room
      room.draft = [room.draft, words].filter { !$0.isEmpty }.joined(separator: " ")
      if UserDefaults.standard.bool(forKey: "talkToWriter") { room.rewrite(.clean, with: { try await DraftRewriter.clean($0) }) }
    }
  }

  func speak(_ text: String, in room: WavRRoom) {
    guard !held, !LiveVoice.shared.on, Brain.shared.chat.shown?.room === room,
      UserDefaults.standard.bool(forKey: "speakChatReplies") else { return }
    let words = LiveVoice.forSpeech(text)
    if !words.isEmpty { voice.speak(ReplyVoice.utterance(words)) }
  }
}
