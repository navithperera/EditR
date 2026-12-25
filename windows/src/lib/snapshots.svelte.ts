// Snapshots of the memory folder and its history in a folder the owner chooses, such as an external
// drive: made each day when turned on, the newest 14 kept. The engine writes and restores them
// (`editr-engine backup`). The Mac's is macos/EditR/App/Snapshots.swift.
import { ask, open, save } from "@tauri-apps/plugin-dialog";
import { brain } from "./brain.svelte";
import { engine, message } from "./bridge";
import { snapshotDue } from "./checkUp";
import { prefs } from "./prefs.svelte";

export const keep = 14;
export interface Snapshot {
  file: string;
  when: string;
  bytes: number;
}

class Snapshots {
  entries = $state<Snapshot[]>([]);
  working = $state(false);
  issue = $state("");

  get folder() {
    return prefs.values.snapshotFolder;
  }

  async choose() {
    const picked = await open({
      directory: true,
      multiple: false,
      title: "Choose a folder for snapshots, on another disk such as an external drive",
    });
    if (typeof picked !== "string") return;
    prefs.set("snapshotFolder", picked);
    this.issue = "";
    await this.load();
  }

  /** Read what's in the folder. False when it isn't there, as when its drive is unplugged. */
  async load(): Promise<boolean> {
    if (!this.folder) return false;
    try {
      this.entries = await engine<Snapshot[]>(["backup", "list", "--folder", this.folder]);
      return true;
    } catch {
      this.entries = [];
      return false;
    }
  }

  async make() {
    if (this.working || !this.folder) return;
    this.working = true;
    try {
      if (!(await this.load())) {
        this.issue = `${this.folder} isn't available. Connect its drive, or choose another folder.`;
        return;
      }
      await engine(["backup", "create", "--folder", this.folder, "--keep", String(keep), ...brain.guardArgs]);
      prefs.set("snapshotLast", Date.now());
      this.issue = "";
      await this.load();
    } catch (error) {
      this.issue = `Couldn't make a snapshot: ${message(error)}`;
    } finally {
      this.working = false;
    }
  }

  /** Make the day's snapshot if it's on and one is due. Quiet when the folder's drive is away. */
  async runIfDue() {
    if (!prefs.values.snapshotDaily || this.working || !snapshotDue(prefs.values.snapshotLast, Date.now())) return;
    if (await this.load()) await this.make();
  }

  /** Unpack a snapshot into a new folder, then offer to use it as the memory folder. */
  async restore() {
    if (this.working) return;
    const file = await open({
      multiple: false,
      defaultPath: this.folder || undefined,
      title: "Choose a snapshot to restore",
      filters: [{ name: "EditR snapshots", extensions: ["gz"] }],
    });
    if (typeof file !== "string") return;
    const dest = await save({ title: "Name a new folder for the restored memories", defaultPath: "Restored Memories" });
    if (!dest) return;
    this.working = true;
    try {
      const restored = await engine<{ folder: string; history: string | null }>(["backup", "restore", "--file", file, "--dest", dest]);
      this.issue = "";
      const name = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;
      const history = restored.history ? ` Their history is beside it, in ${name(restored.history)}, which Git can open.` : "";
      const use = await ask(
        `The memories are in ${restored.folder}.${history}\n\nUse the restored folder as your memory folder? Your current one stays as it is.`,
        { title: "Snapshot Restored", kind: "info", okLabel: "Use Restored Folder", cancelLabel: "Not Now" },
      );
      if (use) await brain.change(["vault", "open", "--path", restored.folder, "--name", name(dest)]);
    } catch (error) {
      this.issue = `Couldn't restore: ${message(error)}`;
    } finally {
      this.working = false;
    }
  }
}

export const snapshots = new Snapshots();
