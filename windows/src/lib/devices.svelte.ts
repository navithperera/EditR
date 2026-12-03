// Settings › Devices and the Other Computer screen read the companion server's state from here.
// The Rust side says `companion-changed` whenever devices, pairing or linked computers change.
import { listen } from "@tauri-apps/api/event";
import { companion, message, type CompanionStatus } from "./bridge";

class Devices {
  status = $state<CompanionStatus | null>(null);
  error = $state("");
  #listening = false;
  #timer: ReturnType<typeof setTimeout> | undefined;

  async load() {
    try {
      this.status = await companion.status();
    } catch (error) {
      this.error = message(error);
    }
  }

  /** Follow the server's changes (once per window). */
  async follow() {
    if (this.#listening) return;
    this.#listening = true;
    await listen("companion-changed", () => {
      clearTimeout(this.#timer);
      this.#timer = setTimeout(() => void this.load(), 50);
    });
    await this.load();
  }

  /** Run a server action and show its error, if any. */
  async run(action: () => Promise<unknown>) {
    this.error = "";
    try {
      await action();
    } catch (error) {
      this.error = message(error);
    }
    await this.load();
  }
}

export const devices = new Devices();

/** "12345678" as "1234 5678"; "123456" as "123 456". */
export function spaced(code: string) {
  const half = Math.ceil(code.length / 2);
  return `${code.slice(0, half)} ${code.slice(half)}`;
}
