import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { message } from "./bridge";
import type { Inventory } from "./models";

class Studio {
  data = $state<Inventory>();
  busy = $state("");
  issue = $state("");
  percent = $state(0);
  private version = 0;

  async refresh() {
    const version = ++this.version;
    try {
      const data = await invoke<Inventory>("studio_inventory");
      if (version === this.version) this.data = data;
    } catch (e) {
      if (version === this.version) this.issue = message(e);
    }
  }
  status(key: string) {
    if (key.startsWith("ollama:") || key.startsWith("editr:")) return "";
    if (!this.data) return "Checking…";
    if (this.data.error) return "Offline";
    const model = this.data.models.find((m) => m.key === key);
    return !model ? "Missing" : model.loaded_instances.length ? "Loaded" : "Unloaded";
  }
  async change(action: string, key: string, confirmed?: string) {
    if (this.busy) return;
    this.busy = action;
    this.issue = "";
    this.percent = 0;
    let stop: (() => void) | undefined;
    try {
      if (action === "download") stop = await listen<number>("studio-progress", (e) => (this.percent = e.payload));
      return await invoke<string>("studio_change", { action, key, confirmed });
    } catch (e) {
      this.issue = message(e);
    } finally {
      stop?.();
      await this.refresh();
      this.busy = "";
    }
  }
}
export const studio = new Studio();
