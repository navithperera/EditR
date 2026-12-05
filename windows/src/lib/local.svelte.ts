// EditR's own AI on this PC (Phi-4-mini) and the other on-device models, read from the Rust side
// (src-tauri/src/local). Nothing is downloaded without the owner pressing Download. The Rust side
// says `local-changed` as a download moves or finishes, and `local-progress` with what the model
// is doing ("Comparing memory 3 of 12…", empty when done).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { brain } from "./brain.svelte";
import { message } from "./bridge";
import { prefs } from "./prefs.svelte";
import type { AIChoice, AIOptions } from "./reorganize";

export type AssetKey = "phi" | "runtime" | "embedder" | "whisper";

export interface LocalAsset {
  key: AssetKey;
  /** Bytes once downloaded. */
  size: number;
  installed: boolean;
  /** What it runs on, downloaded first. */
  needs: AssetKey | null;
}

/** A graphics card Phi-4-mini can run on, fastest first. */
export interface GraphicsCard {
  luid: string;
  name: string;
  /** Bytes of its own memory. */
  memory: number;
  /** A separate card rather than the processor's graphics. */
  discrete: boolean;
}

/** The choices for running Phi-4-mini: Automatic, each card, the processor; offered only on a PC
 *  with a separate card, where the choice matters. */
export function adapterOptions(cards: GraphicsCard[]): { value: string; label: string }[] {
  if (!cards.some((c) => c.discrete)) return [];
  return [
    { value: "auto", label: `Automatic (${cards[0].name})` },
    ...cards.map((c) => ({ value: c.luid, label: c.discrete ? c.name : `${c.name} (built into the processor)` })),
    { value: "cpu", label: "The processor (slowest)" },
  ];
}

export interface LocalStatus {
  assets: LocalAsset[];
  folder: string;
  downloading: { key: AssetKey; done: number; total: number } | null;
  error: string;
  busy: boolean;
  name: string;
  adapters: GraphicsCard[];
  /** "auto", "cpu" or a card's LUID. */
  adapter: string;
  /** What the loaded model runs on: a card's LUID, "cpu", or null when it isn't loaded. */
  runningOn: string | null;
  /** The connected AI that files memory imports, or null for Phi-4-mini on this PC. */
  importAI: AIChoice | null;
  /** The picker's choices for it. */
  importOptions?: AIOptions;
  /** The connected AI's name, or null. */
  importName?: string | null;
}

/** Bytes still to download for `key`, counting what it needs that isn't here yet. */
export function toDownload(assets: LocalAsset[], key: AssetKey): number {
  const asset = assets.find((a) => a.key === key);
  if (!asset || asset.installed) return 0;
  return asset.size + (asset.needs ? toDownload(assets, asset.needs) : 0);
}

/** Changes still without a readable title: waiting proposals first, then the latest 25 revisions. */
export function untitled(
  proposals: { proposal_id: string; reason: string; title?: string | null }[],
  revisions: { commit: string; message: string; title?: string | null }[],
  done: Set<string>,
) {
  return [
    ...proposals.filter((p) => !p.title && !done.has(p.proposal_id)).map((p) => ({ id: p.proposal_id, hint: p.reason, proposal: true })),
    ...revisions
      .slice(0, 25)
      .filter((r) => !r.title && !done.has(r.commit))
      .map((r) => ({ id: r.commit, hint: r.message, proposal: false })),
  ];
}

class LocalAI {
  status = $state<LocalStatus | null>(null);
  /** What the model is doing now, or empty. */
  progress = $state("");
  /** The last download asked for, whose failure the status holds. */
  tried = $state<AssetKey | null>(null);
  #listening = false;
  /** Background titling under way, stopped when the owner asks for something. */
  #titling: Promise<void> | null = null;
  /** Changes already titled or that can't be, so they aren't asked about again. */
  #done = new Set<string>();

  async start() {
    if (this.#listening) return;
    this.#listening = true;
    await listen("local-changed", () => void this.refresh());
    await listen<string>("local-progress", (event) => (this.progress = event.payload));
    await this.refresh();
  }
  async refresh() {
    try {
      this.status = await invoke<LocalStatus>("local_status");
    } catch (error) {
      brain.error = message(error);
    }
  }

  get name() {
    return this.status?.name ?? "Phi-4-mini";
  }
  installed(key: AssetKey) {
    return this.status?.assets.find((a) => a.key === key)?.installed ?? false;
  }
  /** Phi-4-mini and its runtime are downloaded. */
  get ready() {
    return this.installed("phi") && this.installed("runtime");
  }
  /** A connected AI files memory imports instead of Phi-4-mini. */
  get importsConnected() {
    return !!this.status?.importAI;
  }
  /** Who files memory imports: the connected AI chosen, or Phi-4-mini. */
  get importer() {
    return (this.importsConnected && this.status?.importName) || this.name;
  }
  /** Imports can be filed now rather than waiting in the Inbox. */
  get importsReady() {
    return this.importsConnected || this.ready;
  }
  /** What the Add buttons say about where an import goes. */
  get importTitle() {
    if (this.importsConnected) return `${this.importer} files it into your notes. The memories are sent to it.`;
    return this.ready ? `${this.name} files it into your notes on this PC.` : `Without ${this.name} downloaded, it waits in your Inbox.`;
  }
  /** File memory imports with a connected AI, or with Phi-4-mini on this PC (null). */
  async setImportAI(choice: AIChoice | null) {
    await invoke("local_set_import_ai", { choice });
    await this.refresh();
  }
  /** Working on something the owner asked for; background titling doesn't count. */
  get busy() {
    return (this.status?.busy ?? false) && !this.#titling;
  }
  /** Bytes still to download for `key`. */
  remaining(key: AssetKey) {
    return this.status ? toDownload(this.status.assets, key) : 0;
  }

  async download(key: AssetKey) {
    this.tried = key;
    try {
      await invoke("local_download", { key });
    } catch {
      // The reason is kept in the status, shown beside the download.
    }
    await this.refresh();
  }
  stopDownload() {
    return invoke("local_stop_download");
  }
  async remove(key: AssetKey) {
    try {
      await invoke("local_remove", { key });
    } catch (error) {
      brain.error = message(error);
    }
    await this.refresh();
  }
  /** Run Phi-4-mini on another card, or the processor, from its next request. */
  async chooseAdapter(choice: string) {
    await invoke("local_choose_adapter", { choice });
    await this.refresh();
  }
  /** Show Settings › On-Device AI, where the models are downloaded. */
  openSettings() {
    prefs.set("settingsPane", "local");
    brain.settingsOpen = true;
  }
  /** Stop the work under way. */
  cancel() {
    return invoke("local_cancel");
  }

  /** File an export into notes, or keep it in the Inbox without the model. Returns what to say. */
  organize(raw: string, source: string | null, conversation: string) {
    return this.#work(() =>
      invoke<string>("local_organize", { scope: brain.guardArgs, raw, source, conversation: conversation || null }),
    );
  }
  /** File every export waiting in the Inbox. */
  organizeInbox() {
    const dumps = brain.dumps.map((d) => d.path);
    return this.#work(() => invoke<string>("local_organize_inbox", { scope: brain.guardArgs, dumps, direct: brain.mode === "direct" }));
  }
  /** Organize Branches in the Atlas map. */
  organizeBranches() {
    return this.#work(() => invoke<string>("local_organize_branches", { scope: brain.guardArgs, direct: brain.mode === "direct" }));
  }
  /** A section for the statements that clearly fit one, keyed by their position. */
  suggestSections(statements: string[], preferences: boolean) {
    return invoke<Record<string, string>>("local_suggest_sections", { statements, preferences });
  }
  /**
   * Give recent changes and waiting proposals short readable titles in the background while the
   * window is open, as the Mac does: each once, a few at a time, refreshing when any are written.
   */
  titleChanges() {
    if (this.#titling || !this.ready || this.busy || !brain.vault) return;
    const items = untitled(brain.proposals, brain.revisions, this.#done).slice(0, 3);
    if (!items.length) return;
    this.#titling = (async () => {
      try {
        const done = await invoke<{ titled: string[]; untitled: string[] }>("local_title_changes", { scope: brain.guardArgs, items });
        for (const id of [...done.titled, ...done.untitled]) this.#done.add(id);
        if (done.titled.length) await brain.refresh();
      } catch {
        // Busy with something else, or the model failed: try these again later.
      } finally {
        this.#titling = null;
      }
    })();
  }

  async #work(job: () => Promise<string>) {
    if (this.#titling) {
      await invoke("local_cancel");
      await this.#titling;
    }
    brain.error = "";
    try {
      const said = await job();
      if (said) brain.status = said;
      await brain.refresh();
    } catch (error) {
      brain.error = message(error);
    }
  }
}

export const local = new LocalAI();
