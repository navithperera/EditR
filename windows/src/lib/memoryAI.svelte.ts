// Reorganize with AI and DreamR's state, read from the Rust side (src-tauri/src/ai), where the AI
// keeps working while the window is hidden and scheduled dreams start while the PC is idle. The
// Rust side says `reorganize-changed` and `dreamr-changed` after each change, and
// `memories-rewritten` with the paths it wrote, so an open note closes rather than saving over
// the new version.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { brain } from "./brain.svelte";
import { message } from "./bridge";
import type { AIChoice, DreamView, Frequency, ReorganizeView } from "./reorganize";

class Reorganizer {
  view = $state<ReorganizeView | null>(null);
  /** The Reorganize sheet is showing. */
  shown = $state(false);

  async refresh() {
    try {
      this.view = await invoke<ReorganizeView>("reorganize_view");
    } catch (error) {
      brain.error = message(error);
    }
  }
  /** Reload what can be undone. */
  async loadBackups() {
    if (brain.vault) this.view = await invoke<ReorganizeView>("reorganize_backups");
  }
  /** Open the sheet, with these notes chosen when it isn't busy with others. */
  async open(paths: string[] = []) {
    if (!brain.vault) return;
    await invoke("reorganize_open", { paths });
    this.shown = true;
    this.view = await invoke<ReorganizeView>("reorganize_prepare");
  }
  set(params: { selected?: string[]; instruction?: string; choice?: AIChoice | null; choosing?: boolean; dismissIssue?: boolean }) {
    return invoke("reorganize_set", { params });
  }
  start() {
    return invoke("reorganize_start");
  }
  cancel() {
    return invoke("reorganize_cancel");
  }
  apply() {
    return invoke("reorganize_apply");
  }
  /** Revert a backup; returns the engine's message when notes changed since, to ask first. */
  revert(id: string, force = false) {
    return invoke<string | null>("reorganize_revert", { id, force });
  }
  keep(id: string) {
    return invoke("reorganize_keep", { id });
  }
}

class Dreamer {
  view = $state<DreamView | null>(null);
  /** The Review Dream sheet is showing. */
  reviewing = $state(false);

  get running() {
    return this.view?.phase === "dreaming";
  }
  async refresh() {
    try {
      this.view = await invoke<DreamView>("dreamr_view");
    } catch (error) {
      brain.error = message(error);
    }
  }
  set(params: { frequency?: Frequency; choice?: AIChoice | null }) {
    return invoke("dreamr_set", { params });
  }
  start() {
    if (brain.vault) void invoke("dreamr_start");
  }
  stop() {
    return invoke("dreamr_stop");
  }
  discard() {
    return invoke("dreamr_discard");
  }
  /** Apply the chosen changes; returns what happened, or null with the issue set. */
  apply(paths: string[]) {
    return invoke<string | null>("dreamr_apply", { ids: paths });
  }
}

export const reorganizer = new Reorganizer();
export const dreamer = new Dreamer();

let following = false;
/** Follow both (once per window). */
export async function followMemoryAI() {
  if (following) return;
  following = true;
  await listen("reorganize-changed", () => void reorganizer.refresh());
  await listen("dreamr-changed", () => void dreamer.refresh());
  await listen<string[]>("memories-rewritten", ({ payload }) => {
    if (brain.selection && payload.includes(brain.selection)) brain.selection = null;
  });
  await reorganizer.refresh();
  await dreamer.refresh();
}
