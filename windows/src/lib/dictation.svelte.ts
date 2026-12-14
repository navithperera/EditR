// Dictation, as the Mac's Dictation: speech to text with Parakeet on this PC, in English, for a chat message
// or Reorganize's instruction (src-tauri/src/dictation.rs). It listens only while switched on.
// Speech is added after what was typed before listening started, as on the Mac.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { message } from "./bridge";
import { prefs } from "./prefs.svelte";

export type Target = "chat" | "reorganize";

/** The field's text with what was heard added after what was there before listening. */
export function withSpeech(before: string, heard: string): string {
  if (!heard) return before;
  return before.trim() ? `${before.replace(/\s+$/, "")} ${heard}` : heard;
}

class Dictation {
  /** The field listening now, or none. */
  listening = $state<Target | null>(null);
  /** Why it stopped or couldn't start, for the field that asked. */
  issue = $state<{ target: Target; text: string } | null>(null);
  /** The microphone's level, 0 to 1, for the field or Live session listening now. */
  level = $state<{ target: string; value: number }>({ target: "", value: 0 });
  #heard = new Map<Target, (text: string) => void>();
  #following = false;

  async #follow() {
    if (this.#following) return;
    this.#following = true;
    await listen<{ target: Target; text: string; listening: boolean; issue: string }>("dictation", ({ payload }) => {
      if (payload.text || !payload.listening) this.#heard.get(payload.target)?.(payload.text);
      if (!payload.listening && this.listening === payload.target) this.listening = null;
      if (payload.issue) this.issue = { target: payload.target, text: payload.issue };
      if (!payload.listening && this.level.target === payload.target) this.level = { target: "", value: 0 };
    });
    await listen<{ target: string; level: number }>("dictation-level", ({ payload }) => {
      this.level = { target: payload.target, value: payload.level };
    });
  }
  /** Follow the microphone's level, as Live does for its own sessions. */
  watch() {
    return this.#follow();
  }
  /** The level for `target`, or 0 while something else listens. */
  levelFor(target: string) {
    return this.level.target === target ? this.level.value : 0;
  }

  /** Start or stop listening for `target`; `heard` gets everything heard so far each time. */
  async toggle(target: Target, heard: (text: string) => void) {
    await this.#follow();
    if (this.listening === target) return this.stop();
    this.issue = null;
    this.#heard.set(target, heard);
    try {
      await invoke("dictation_start", { target, windowsSpeech: prefs.values.windowsSpeech });
      this.listening = target;
    } catch (error) {
      this.issue = { target, text: message(error) };
    }
  }
  stop() {
    return invoke("dictation_stop");
  }
  issueFor(target: Target) {
    return this.issue?.target === target ? this.issue.text : "";
  }
}

export const dictation = new Dictation();
