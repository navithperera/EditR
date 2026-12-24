// Questions from connected apps, such as Spectralyzer, to the owner's AIs. The question centre
// lives in the app's Rust side (src-tauri/src/ai/asks.rs) and says `asks-changed` after every
// change; the window and the tray panel show the questions waiting for the owner.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface AppQuestion {
  id: string;
  /** The name the app gives itself. */
  app: string;
  model: string;
  /** Answered on this PC, so the message stays here. */
  local: boolean;
  message: string;
  /** Seconds left to answer when read. */
  left: number;
}

class Asks {
  waiting = $state<AppQuestion[]>([]);
  #following = false;
  #timer: ReturnType<typeof setTimeout> | undefined;

  async follow() {
    if (this.#following) return;
    this.#following = true;
    await listen("asks-changed", () => void this.refresh());
    await this.refresh();
  }
  async refresh() {
    clearTimeout(this.#timer);
    this.waiting = await invoke<AppQuestion[]>("asks_list").catch(() => []);
    // Look again when the next question runs out of time.
    const next = Math.min(...this.waiting.map((q) => q.left));
    if (Number.isFinite(next)) this.#timer = setTimeout(() => void this.refresh(), (next + 1) * 1000);
  }
  decide(id: string, decision: "once" | "always" | "decline") {
    void invoke("asks_decide", { id, decision });
  }
}

export const asks = new Asks();
