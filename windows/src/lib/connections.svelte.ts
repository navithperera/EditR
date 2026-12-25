// The AI apps EditR can connect to its memories by itself, as the Mac's AIConnections (0.6.8).
// The engine changes each app's settings file (`editr-engine connect add|remove --app`), keeps
// a copy of the file as it was ending .before-editr, and reads them back for the status shown.
// Claude Code is changed through its own `claude mcp` command.
import { invoke } from "@tauri-apps/api/core";
import { engine, message } from "./bridge";
import { prefs } from "./prefs.svelte";

export type AppKey = "claude" | "claude-desktop" | "codex" | "antigravity";
export interface ConnectApp {
  key: AppKey;
  name: string;
  /** What to do after connecting for the app to see EditR. */
  restart: string;
  /** Its key in Settings › Connected AIs › Permission requests, when it has hooks. */
  hook?: string;
}
export const apps: ConnectApp[] = [
  { key: "claude", name: "Claude Code", restart: "Start a new Claude Code session to use it.", hook: "claude" },
  { key: "claude-desktop", name: "Claude Desktop", restart: "Quit and reopen Claude Desktop to use it." },
  { key: "codex", name: "Codex and ChatGPT", restart: "Start a new Codex session, or reopen ChatGPT, to use it.", hook: "codex" },
  { key: "antigravity", name: "Antigravity", restart: "Start a new Antigravity conversation to use it.", hook: "antigravity" },
];

/** What the engine read from one app's settings. */
export interface ConnectState {
  file: string;
  connected: boolean;
  current: boolean;
  command?: string | null;
  error?: string | null;
}

/** The status line under an app's name. */
export function statusOf(state: ConnectState | undefined, present: boolean): string {
  if (state?.error) return state.error;
  if (!state) return present ? "Checking…" : "Not found on this PC";
  if (state.current) return "Connected";
  if (state.connected) return "Connected to an older copy of EditR";
  return present ? "Not connected" : "Not found on this PC";
}

class Connections {
  found = $state<AppKey[]>([]);
  states = $state<Record<string, ConnectState>>({});
  hooks = $state<Record<string, boolean>>({});
  working = $state<AppKey[]>([]);
  notes = $state<Partial<Record<AppKey, { text: string; failed: boolean }>>>({});
  loaded = $state(false);
  /** Where EditR found each app's command. */
  paths = $state<Partial<Record<AppKey, string | null>>>({});
  #cli: string | null = null;

  state(app: AppKey) {
    return this.states[app];
  }
  /** Connected to an older copy of EditR, as after EditR moves. */
  stale(app: AppKey) {
    const s = this.states[app];
    return !!s && s.connected && !s.current;
  }
  connected(app: AppKey) {
    return !!this.states[app]?.current;
  }

  /** Look for the apps on this PC and read their settings. */
  async refresh() {
    try {
      const { found, cli, paths } = await invoke<{ found: AppKey[]; cli: string | null; paths: Partial<Record<AppKey, string | null>> }>(
        "ai_connectable",
      );
      this.#cli = cli;
      this.paths = paths;
      this.states = await engine<Record<string, ConnectState>>(["connect", "status"]);
      this.hooks = await engine<Record<string, boolean>>(["hooks", "status"]).catch(() => ({}));
      // An app EditR is already connected to counts as found, so it can be disconnected.
      this.found = apps.map((a) => a.key).filter((k) => found.includes(k) || this.states[k]?.connected);
    } catch (error) {
      for (const app of apps) this.notes[app.key] = { text: message(error), failed: true };
    }
    this.loaded = true;
  }

  /** Whether to offer the setup sheet: once, when an app could be connected, and again whenever
   *  an app still runs an older copy of EditR. */
  async shouldOffer() {
    await this.refresh();
    if (this.found.some((k) => this.stale(k))) return true;
    if (prefs.values.connectAIsSeen) return false;
    return this.found.some((k) => !this.connected(k));
  }

  connect(app: ConnectApp) {
    return this.#change(app, ["connect", "add", "--app", app.key], `Connected. ${app.restart}`);
  }
  disconnect(app: ConnectApp) {
    return this.#change(app, ["connect", "remove", "--app", app.key], `Disconnected. ${app.name} no longer reads your memories.`);
  }
  async #change(app: ConnectApp, args: string[], done: string) {
    this.working = [...this.working, app.key];
    if (app.key === "claude" && this.#cli) args = [...args, "--cli", this.#cli];
    try {
      this.states = await engine<Record<string, ConnectState>>(args);
      this.notes[app.key] = { text: done, failed: false };
    } catch (error) {
      this.notes[app.key] = { text: message(error), failed: true };
    } finally {
      this.working = this.working.filter((k) => k !== app.key);
    }
  }

  /** Send the app's permission requests to EditR, or stop. */
  async setHook(app: ConnectApp, on: boolean) {
    if (!app.hook) return;
    try {
      this.hooks = await engine<Record<string, boolean>>(["hooks", on ? "install" : "remove", "--app", app.hook]);
    } catch (error) {
      this.notes[app.key] = { text: message(error), failed: true };
    }
  }
}

export const connections = new Connections();
