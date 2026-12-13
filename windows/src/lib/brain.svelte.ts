// The app's state and actions, ported from the Mac's Brain (macos/EditR/App/Brain.swift).
import { listen } from "@tauri-apps/api/event";
import { SvelteSet } from "svelte/reactivity";
import { ask, open as chooseFolder } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { companion, engine, googleDrive, message, watch } from "./bridge";
import { sha256 } from "./format";
import { prefs } from "./prefs.svelte";
import type {
  Area,
  AtlasSection,
  Brief,
  Config,
  Conflict,
  Dashboard,
  Finding,
  InboxDump,
  Meta,
  NoteRow,
  Proposal,
  ReadNote,
  Revision,
  Sheet,
} from "./types";

export const areaNames: Record<Area, string> = {
  home: "Home",
  atlas: "Memory Atlas",
  chat: "Chat",
  review: "Review Queue",
  conflicts: "Conflicts",
  profile: "Profile",
  projects: "Projects",
  knowledge: "Knowledge",
  journal: "Journal",
  timeline: "Timeline",
};
/** The note type each list area shows. */
export const areaKind = (area: Area) => (area === "projects" ? "project" : area);
/** Home, Atlas and Chat are places of their own; every other area opens from Home. */
export const placeOf = (area: Area): Area => (area === "atlas" || area === "chat" ? area : "home");
export const places: Area[] = ["home", "atlas", "chat"];

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** A note open for editing: debounced saves that check the file hasn't changed underneath. */
export class NoteDocument {
  text = $state("");
  meta = $state<Meta>({});
  backlinks = $state<NoteRow[]>([]);
  history = $state<Revision[]>([]);
  loaded = $state(false);
  dirty = $state(false);
  saving = $state(false);
  rejection = $state("");
  saved = "";
  missing = false;
  path = "";
  scope: string[] = [];
  #timer: ReturnType<typeof setTimeout> | undefined;

  brain: Brain;
  constructor(brain: Brain) {
    this.brain = brain;
  }

  async base() {
    return this.missing ? "absent" : sha256(this.saved);
  }

  async load(path: string) {
    try {
      this.path = path;
      this.scope = this.brain.guardArgs;
      const note = await engine<ReadNote>(["notes", "read", "--path", path, ...this.scope]);
      if (!this.dirty) {
        this.saved = note.raw;
        this.text = note.raw;
        this.meta = note.frontmatter ?? {};
        this.backlinks = note.backlinks ?? [];
        this.loaded = true;
      }
      this.history = await engine<Revision[]>(["timeline", "list", "--path", path, ...this.scope]);
    } catch (error) {
      this.brain.error = message(error);
    }
  }

  edit(next: string) {
    if (!this.loaded || this.text === next) return;
    this.text = next;
    this.dirty = true;
    this.brain.drafts.add(this);
    if (this.rejection) return;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => void this.save(), 680);
  }

  async save() {
    if (!this.loaded || !this.dirty || this.saving || this.rejection) return;
    this.saving = true;
    try {
      while (this.text !== this.saved || this.missing) {
        const next = this.text;
        await engine(["notes", "write", "--path", this.path, "--base-sha256", await this.base(), "--content-stdin", ...this.scope], next);
        this.saved = next;
        this.missing = false;
      }
      this.dirty = false;
      this.brain.drafts.delete(this);
      await this.brain.refresh();
    } catch (error) {
      this.rejection = message(error);
      this.brain.error = `${this.path} has an unsaved draft. Use Recover Unsaved Draft to resolve it.\n${this.rejection}`;
    } finally {
      this.saving = false;
    }
  }

  async flush() {
    clearTimeout(this.#timer);
    while (this.saving) await new Promise((r) => setTimeout(r, 25));
    await this.save();
  }

  /** Take the file as it is now as the base, and keep `merged` as the draft to save. */
  rebase(disk: string | null, merged: string) {
    this.missing = disk === null;
    this.saved = disk ?? "";
    this.text = merged;
    this.rejection = "";
  }

  discard() {
    clearTimeout(this.#timer);
    this.dirty = false;
    this.text = this.saved;
    this.rejection = "";
    this.brain.drafts.delete(this);
  }
}

export class Brain {
  config = $state<Config | null>(null);
  notes = $state<NoteRow[]>([]);
  atlasLinks = $state<string[][]>([]);
  atlasSections = $state<AtlasSection[]>([]);
  proposals = $state<Proposal[]>([]);
  conflicts = $state<Conflict[]>([]);
  revisions = $state<Revision[]>([]);
  dumps = $state<InboxDump[]>([]);
  area = $state<Area>("home");
  /** False until the first load finishes, so the choose-a-folder screen doesn't flash. */
  loaded = $state(false);
  selection = $state<string | null>(null);
  sheet = $state<Sheet | null>(null);
  status = $state("");
  error = $state("");
  synced = $state<Date | null>(null);
  stale = $state<NoteRow[]>([]);
  findings = $state<Finding[]>([]);
  changingVault = $state(false);
  /** Settings, shown in the window over the current place. */
  settingsOpen = $state(false);
  /** The linked computer whose memories are open in the window, by id. */
  otherComputer = $state<string | null>(null);
  /** Open Share with Other AIs on its "Bring in memories" tab. */
  bridgeImport = false;
  /** Notes with edits not yet saved, by document. */
  drafts = new SvelteSet<NoteDocument>();
  /** The draft being recovered, which shows the Recover dialog. */
  recovering = $state<NoteDocument | null>(null);
  /** True while the main window is on screen: only then is the folder watched. */
  visible = false;
  /** The tray panel's mini atlas wants links too. */
  menuAtlas = false;
  #refreshID = 0;
  #observed: string | null = null;
  #event: ReturnType<typeof setTimeout> | undefined;

  readonly prompt =
    "Read AGENTS.md and INDEX.md in my active EditR vault. Compare your knowledge with the existing notes. Honor .editrignore and the current write mode. Skip duplicates, add new facts, preserve dated history for updates, and stage ambiguous contradictions for me to review.";

  get vault() {
    return this.config?.vaults.find((v) => v.id === this.config?.active_vault_id) ?? null;
  }
  get guardArgs(): string[] {
    const vault = this.vault;
    return vault ? ["--vault-id", vault.id] : [];
  }
  get mode() {
    return this.config?.write_mode ?? "approval";
  }

  async start() {
    await listen("vault-changed", () => this.enqueueRefresh());
    await this.refresh();
  }

  async refresh() {
    const id = ++this.#refreshID;
    try {
      const snapshot = await engine<Dashboard>(
        this.area === "atlas" || this.menuAtlas ? ["dashboard", "--include-links", "true"] : ["dashboard"],
      );
      if (id !== this.#refreshID) return;
      const c = snapshot.config;
      if (this.config?.active_vault_id !== c.active_vault_id) {
        this.selection = null;
        this.atlasLinks = [];
        this.atlasSections = [];
      }
      // Assign only real changes, so lists and open menus aren't redrawn for nothing.
      let changed = false;
      let notesChanged = false;
      let proposalsChanged = false;
      if (!same(this.config, c)) this.config = c;
      this.loaded = true;
      void this.watch();
      if (!same(this.notes, snapshot.notes)) ((this.notes = snapshot.notes), (changed = true), (notesChanged = true));
      if (snapshot.links && !same(this.atlasLinks, snapshot.links)) ((this.atlasLinks = snapshot.links), (changed = true));
      if (snapshot.sections && !same(this.atlasSections, snapshot.sections)) ((this.atlasSections = snapshot.sections), (changed = true));
      if (!same(this.proposals, snapshot.proposals)) ((this.proposals = snapshot.proposals), (changed = true), (proposalsChanged = true));
      if (!same(this.conflicts, snapshot.conflicts)) ((this.conflicts = snapshot.conflicts), (changed = true));
      if (!same(this.revisions, snapshot.revisions)) ((this.revisions = snapshot.revisions), (changed = true));
      if (snapshot.dumps && !same(this.dumps, snapshot.dumps)) ((this.dumps = snapshot.dumps), (changed = true));
      if (changed || !this.synced || Date.now() - this.synced.getTime() > 60_000) this.synced = new Date();
      // Paired phones read through the main window's view of the vault, and hear what changed.
      if (!this.menuAtlas) {
        void companion
          .sync({
            vaultId: c.active_vault_id ?? null,
            vaultName: this.vault?.name ?? null,
            proposals: snapshot.proposals.length,
            conflicts: snapshot.conflicts.length,
            levels: c.clients ?? {},
            notesChanged,
            proposalsChanged,
          })
          .catch(() => {});
      }
    } catch (error) {
      if (id === this.#refreshID) {
        this.error = message(error);
        this.loaded = true;
      }
    }
  }

  /** Watch the memory folder while the main window is on screen. */
  async watch() {
    const path = this.visible ? (this.vault?.path ?? null) : null;
    if (this.#observed === path) return;
    this.#observed = path;
    try {
      await watch(path);
    } catch (error) {
      this.status = `EditR can't watch this folder for changes: ${message(error)}`;
    }
  }

  enqueueRefresh() {
    clearTimeout(this.#event);
    this.#event = setTimeout(() => void this.refresh(), 250);
  }

  setVisible(value: boolean) {
    if (this.visible === value) return;
    this.visible = value;
    void this.watch();
  }

  /** Go to an area, clearing what was selected in the last one. */
  go(area: Area) {
    if (this.area === area && area !== "home") return;
    this.area = area;
    this.selection = null;
    if (area === "atlas") void this.refresh();
  }

  /** Show Settings on one of its panes. */
  openSettings(pane: string) {
    prefs.set("settingsPane", pane);
    this.settingsOpen = true;
  }

  /** Run an engine change in the open vault, then refresh. */
  async change(args: string[], input?: string, then?: () => void) {
    const switchesVault = args[0] === "vault";
    if (this.changingVault) return;
    if (switchesVault) this.changingVault = true;
    try {
      if (switchesVault && !(await this.flushDrafts())) return;
      await engine([...args, ...this.guardArgs], input);
      await this.refresh();
      then?.();
    } catch (error) {
      this.error = message(error);
    } finally {
      if (switchesVault) this.changingVault = false;
    }
  }

  setting(key: string, value: string) {
    return this.change(["config", "set", "--key", key, "--value", value]);
  }

  async flushDrafts(recover = true): Promise<boolean> {
    for (const doc of [...this.drafts]) {
      await doc.flush();
      if (doc.dirty && recover) this.recovering = doc;
      if (doc.dirty) return false;
    }
    return this.drafts.size === 0;
  }

  /** Choose a folder to create a vault in ("init"), open ("open"), or move memories to ("move"). */
  async choose(action: "init" | "open" | "move", cloud = false) {
    const defaultPath = cloud ? ((await googleDrive()) ?? undefined) : undefined;
    const picked = await chooseFolder({
      directory: true,
      multiple: false,
      defaultPath,
      title:
        action === "move"
          ? "Choose an empty folder or create a new one for your memories"
          : action === "init"
            ? "Choose a folder for your memories"
            : "Choose a folder of memories or an Obsidian vault",
    });
    if (typeof picked !== "string") return;
    if (action === "move") {
      const original = this.vault?.path ?? "";
      this.status = "Copying and verifying memories…";
      await this.change(["vault", "move-memories", "--dest", picked], undefined, async () => {
        const moved = this.vault?.path ?? picked;
        this.status = `Memories now live in ${moved}.`;
        const show = await ask(
          `EditR verified every copied file and now uses ${moved} for the atlas, search and connected AIs. Your history is preserved.\n\nThe original files are still in ${original}. Remove them once you have checked the new folder.`,
          { title: "Memory Library Moved", kind: "info", okLabel: "Show New Folder", cancelLabel: "OK" },
        );
        if (show) await openPath(moved);
      });
    } else {
      const name = picked.split(/[\\/]/).filter(Boolean).pop() ?? "Memories";
      await this.change(["vault", action, "--path", picked, "--name", name]);
    }
  }

  openNote(path: string) {
    const type = this.notes.find((n) => n.path === path)?.type;
    const area = (["profile", "projects", "knowledge", "journal"] as Area[]).find((a) => areaKind(a) === type);
    this.area = area ?? "knowledge";
    this.selection = path;
    this.sheet = null;
  }

  async copy(text: string) {
    await navigator.clipboard.writeText(text);
  }

  async copyBrief() {
    try {
      const brief = await engine<Brief>(["briefing", "export", ...this.guardArgs]);
      await this.copy(brief.markdown);
      this.status = `Copied about ${brief.estimated_tokens} tokens.`;
    } catch (error) {
      this.error = message(error);
    }
  }

  /** Approve every pending proposal, oldest first, and summarize what stayed in the queue. */
  async approveAll(): Promise<string | null> {
    try {
      const result = await engine<{ approved: number; failed: { target_path: string }[] }>([
        "proposals",
        "approve-all",
        ...this.guardArgs,
      ]);
      let summary = `Approved ${result.approved} ${result.approved === 1 ? "change" : "changes"}.`;
      if (result.failed.length) {
        const n = result.failed.length;
        summary += ` ${n} stayed in the queue because ${n === 1 ? "its note" : "their notes"} changed after they were proposed: ${result.failed.map((f) => f.target_path).join(", ")}.`;
      }
      await this.refresh();
      return summary;
    } catch (error) {
      this.error = message(error);
      return null;
    }
  }

  /** Stage the note-format upgrade and date re-filing for review. Returns a sentence for the owner. */
  async tidyUp(): Promise<string> {
    try {
      const result = await engine<{ staged: { path: string }[] }>(["migrate", ...this.guardArgs]);
      const notes = new Set(result.staged.map((s) => s.path)).size;
      await this.refresh();
      if (notes === 0) return (this.status = "Your notes are already tidy.");
      this.area = "review";
      return (this.status = `Suggested changes to ${notes} ${notes === 1 ? "note" : "notes"}. Review them in the Review Queue; nothing changes until you approve.`);
    } catch (error) {
      this.error = message(error);
      return message(error);
    }
  }

  /** Check the vault; with `stageFixes`, also stage proposals for what a rule can fix. */
  async audit(stageFixes = false) {
    try {
      const report = await engine<{ stale_projects: NoteRow[]; findings: Finding[]; staged?: { path: string }[] }>([
        "audit",
        ...(stageFixes ? ["--stage-fixes", "true"] : []),
        ...this.guardArgs,
      ]);
      this.stale = report.stale_projects;
      this.findings = report.findings;
      if (report.staged) {
        const n = report.staged.length;
        this.status = n === 0 ? "Nothing to fix automatically." : `Staged fixes for ${n} ${n === 1 ? "note" : "notes"} in the Review Queue.`;
        await this.refresh();
      }
      this.sheet = "audit";
    } catch (error) {
      this.error = message(error);
    }
  }
}

export const brain = new Brain();
