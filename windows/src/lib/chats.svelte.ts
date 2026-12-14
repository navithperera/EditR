// The Chat tab's state, read from the app's Rust side (src-tauri/src/ai), where chats live so they
// keep going while the window is closed. The Rust side says `chat-changed` after every change to
// a chat, `saved-chats-changed` after a chat is saved, and `ai-setup-changed` after Set Up AIs
// changes. Saved chats are read through the engine, as on the Mac.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { brain } from "./brain.svelte";
import { engine, message } from "./bridge";
import type { Budget, CouncilEvent, Outcome } from "./chat";

export interface Post {
  spoken?: boolean;
  id: number;
  sender: string;
  message: string;
  date: string;
  kind: "owner" | "ai" | "onDevice";
}
export interface ChatSummary {
  id: string;
  title: string;
  council: boolean;
  live: boolean;
  onAir: boolean;
  busy: boolean;
  /** No AIs, nothing said and nothing typed: New Chat reuses it. */
  unused: boolean;
  running: boolean;
  autosave: boolean;
  members: string[];
  typing: string[];
  latest: number;
  /** Solo: one AI answers, chosen with the effort slider. */
  solo?: boolean;
  /** The saved chat this one continues or saves as. */
  chatId?: string | null;
}
/** Solo's effort slider: each stop a model with its effort, lowest first. */
export interface SoloView {
  on: boolean;
  level: number | null;
  start: number;
  stops: { name: string; effort: string; word: string }[];
  member: string | null;
}
export interface ModelChoice {
  slug: string;
  name: string;
  /** Listed under More Models: an older model of its line, as on the Mac. */
  older?: boolean;
  /** What Claude Code notes beside it, such as "Requires usage credits". */
  note?: string;
}

/** A model's label in a menu, with any note. */
export function modelLabel(m: ModelChoice) {
  return m.note ? `${m.name} · ${m.note}` : m.name;
}

/** Model menu items, newest first and older ones under More Models, as on the Mac. */
export function modelMenu<M extends ModelChoice, I>(models: M[], item: (m: M) => I, heading: (label: string) => I, separator: I): I[] {
  const newest = models.filter((m) => !m.older);
  const older = models.filter((m) => m.older);
  return older.length ? [...newest.map(item), separator, heading("More Models"), ...older.map(item)] : models.map(item);
}
export interface Person {
  name: string;
  onDevice: boolean;
  hosted: boolean;
  posts: number;
  typing: boolean;
  listening: boolean;
  leads: boolean;
  read: number | null;
  posted: number | null;
  member?: { kind: string; model: string; effort?: string; search?: boolean; efforts?: string[]; models?: ModelChoice[] };
}
export interface Members {
  people: Person[];
  /** Each AI EditR runs; the command-line ones carry their models, with how many of each are
   * in the chat, and the model their picker shows first. */
  kinds: { key: string; title: string; onDevice: boolean; count: number; models?: (ModelChoice & { count: number })[]; model?: string }[];
  addable: { key: string; title: string; models: ModelChoice[] }[];
  maxSeats: number;
  onAir: boolean;
  invite: string;
  removed: string[];
  lmStudio: boolean;
}
export interface ChatView {
  chat: ChatSummary;
  posts: Post[];
  code: string;
  invite: string;
  stayTuned: boolean;
  issue: string;
  draft: string;
  autosave: boolean;
  chatId: string | null;
  chatTitle: string;
  chatProject: string;
  removed: string[];
  messageLimit: number;
  maxSeats: number;
  council: { on: boolean; running: boolean; live: CouncilEvent[]; seconds: number | null; outcomes: Record<string, Outcome> };
  /** Solo, Group or Council. */
  mode?: "solo" | "group" | "council";
  solo?: SoloView;
  members: Members;
}
export interface RosterMember {
  engine: "claude" | "codex" | "gemini" | "lmStudio";
  model: string;
  effort: string;
  enabled: boolean;
  copy?: number;
  search?: boolean;
}
export interface RosterRow {
  member: RosterMember;
  id: string;
  name: string;
  baseName: string;
  searches: boolean;
  canSearch: boolean;
  efforts: string[];
  models: ModelChoice[];
  seats: number;
}
export interface Leadership {
  cooldown: number;
  inertia: number;
}
export interface AISetup {
  roster: RosterRow[];
  budget: Budget;
  leadership: Leadership;
  summary: string;
  levelName: string;
  tools: string[];
  lmModels: string[];
}
export interface SavedChat {
  id: string;
  title: string;
  project: string;
  path: string;
  created: string;
  updated: string;
  posts: number;
  participants: string[];
}
export interface SavedChatContent extends SavedChat {
  messages: Post[];
}

class Chats {
  list = $state<ChatSummary[]>([]);
  shown = $state<string | null>(null);
  view = $state<ChatView | null>(null);
  anyLive = $state(false);
  anyTyping = $state(false);
  setup = $state<AISetup | null>(null);
  saved = $state<SavedChat[]>([]);
  /** A saved chat being read, shown instead of the open chat. */
  opened = $state<SavedChatContent | null>(null);
  error = $state("");
  #following = false;
  #timer: ReturnType<typeof setTimeout> | undefined;

  /** Follow the chats' changes (once per window). */
  async follow() {
    if (this.#following) return;
    this.#following = true;
    await listen("chat-changed", () => {
      clearTimeout(this.#timer);
      this.#timer = setTimeout(() => void this.refresh(), 60);
    });
    await listen("saved-chats-changed", () => void this.reloadSaved());
    await listen("ai-setup-changed", () => void this.loadSetup(false));
    await this.refresh();
    await this.loadSetup(false);
  }

  async refresh() {
    try {
      const state = await invoke<{ chats: ChatSummary[]; shown: string; anyLive: boolean; anyTyping: boolean }>("chats_list");
      this.list = state.chats;
      this.shown = state.shown;
      this.anyLive = state.anyLive;
      this.anyTyping = state.anyTyping;
      if (brain.area === "chat") this.view = await invoke<ChatView>("chat_show", { id: this.shown });
    } catch (error) {
      this.error = message(error);
    }
  }

  /** Run one action in a chat (the shown one unless given). */
  async act<T = unknown>(action: string, params: Record<string, unknown> = {}, id: string | null = this.shown): Promise<T | undefined> {
    try {
      return await invoke<T>("chat_action", { id, action, params });
    } catch (error) {
      this.error = message(error);
      return undefined;
    } finally {
      void this.refresh();
    }
  }

  /** Keep what the owner is typing, so it's there when they come back (no refresh). */
  async keepDraft(id: string, text: string) {
    try {
      await invoke("chat_action", { id, action: "draft", params: { text } });
    } catch {
      // The chat closed meanwhile; nothing to keep.
    }
  }

  openVoice = false;
  async open() {
    this.opened = null;
    await this.act("open", {}, null);
  }
  async select(id: string) {
    this.opened = null;
    await this.act("select", {}, id);
  }
  async close(id: string) {
    await this.act("close", {}, id);
  }

  async loadSetup(refresh: boolean) {
    try {
      this.setup = await invoke<AISetup>("ai_setup", { refresh });
    } catch (error) {
      this.error = message(error);
    }
  }
  async changeSetup(action: string, params: Record<string, unknown>) {
    try {
      this.setup = await invoke<AISetup>("ai_setup_change", { action, params });
    } catch (error) {
      this.error = message(error);
    }
  }
  /** Change one member of Set Up AIs' roster. */
  async changeMember(index: number, change: Partial<RosterMember>) {
    if (!this.setup) return;
    const roster = this.setup.roster.map((r) => ({ ...r.member }));
    roster[index] = { ...roster[index], ...change };
    await this.changeSetup("roster", { roster });
  }
  async moveMember(from: number, to: number) {
    if (!this.setup || from === to) return;
    const roster = this.setup.roster.map((r) => ({ ...r.member }));
    const [moved] = roster.splice(from, 1);
    roster.splice(to, 0, moved);
    await this.changeSetup("roster", { roster });
  }

  // Saved chats, in the memory folder's _chats.

  get projects(): string[] {
    return [...new Set(this.saved.map((c) => c.project).filter(Boolean))].sort();
  }
  async reloadSaved() {
    if (!brain.vault) {
      this.saved = [];
      return;
    }
    try {
      this.saved = await engine<SavedChat[]>(["chats", "list", ...brain.guardArgs]);
      if (this.opened && !this.saved.some((c) => c.id === this.opened!.id)) this.opened = null;
    } catch (error) {
      this.error = message(error);
    }
  }
  async openSaved(id: string) {
    try {
      this.opened = await engine<SavedChatContent>(["chats", "read", "--id", id, ...brain.guardArgs]);
    } catch (error) {
      this.error = message(error);
    }
  }
  /** Rename, move, rename a project or delete, then show the result. */
  async changeSaved(args: string[]) {
    try {
      await engine(["chats", ...args, ...brain.guardArgs]);
      await this.reloadSaved();
      if (this.opened && this.saved.some((c) => c.id === this.opened!.id)) await this.openSaved(this.opened.id);
    } catch (error) {
      this.error = message(error);
    }
  }
  /** Delete saved chats, to the Recycle Bin, as Settings › History's Delete History does. */
  async deleteSaved(ids: string[]) {
    try {
      for (const id of ids) await engine(["chats", "delete", "--id", id, ...brain.guardArgs]);
      // Open chats among them close, as on the Mac.
      for (const open of this.list.filter((c) => c.chatId && ids.includes(c.chatId))) await this.close(open.id);
    } catch (error) {
      this.error = message(error);
    }
    await this.reloadSaved();
  }
  /** Go on air with a saved chat's messages. */
  async continueSaved(id: string) {
    try {
      const chat = await engine<SavedChatContent>(["chats", "read", "--id", id, ...brain.guardArgs]);
      this.opened = null;
      await this.act("resume", { chat }, null);
    } catch (error) {
      this.error = message(error);
    }
  }
}

export const chats = new Chats();
