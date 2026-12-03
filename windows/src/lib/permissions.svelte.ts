// Permission requests from AI coding apps, answered in EditR. The request centre lives in the
// app's Rust side (src-tauri/src/ai/permissions.rs), which listens whenever EditR runs and says
// `permissions-changed` after every change; the window and the tray panel show its requests.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { message } from "./bridge";

export interface PermissionRequest {
  id: string;
  app: "claude" | "codex" | "antigravity";
  /** The app's name: Claude Code, Codex or Antigravity. */
  name: string;
  tool: string;
  title: string;
  detail: string;
  cwd: string;
  /** Seconds the app waits in all, and left when read. */
  total: number;
  left: number;
  explanation: string | null;
  explaining: boolean;
  dismissed: boolean;
}

/** Whether a request's app is the AI shown under `name`, such as Codex for "GPT-5.6-Terra". */
export function appMatches(app: string, name: string): boolean {
  const n = name.toLowerCase();
  if (app === "claude") return n.includes("claude");
  if (app === "codex") return n.includes("codex") || n.includes("chatgpt") || n.startsWith("gpt");
  if (app === "antigravity") return n.includes("antigravity") || n.includes("gemini");
  return false;
}

class Permissions {
  pending = $state<PermissionRequest[]>([]);
  issue = $state("");
  error = $state("");
  /** When `pending` was read, for counting down. */
  read = $state(Date.now());
  #following = false;

  /** Requests still on top of every screen. */
  get visible() {
    return this.pending.filter((r) => !r.dismissed);
  }
  /** Dismissed requests from the AI shown as `name`, or from every AI. */
  setAside(name?: string) {
    return this.pending.filter((r) => r.dismissed && (name === undefined || appMatches(r.app, name)));
  }

  async follow() {
    if (this.#following) return;
    this.#following = true;
    await listen("permissions-changed", () => void this.refresh());
    await this.refresh();
  }
  async refresh() {
    try {
      const state = await invoke<{ pending: PermissionRequest[]; issue: string }>("permissions_list");
      this.pending = state.pending;
      this.issue = state.issue;
      this.read = Date.now();
    } catch (error) {
      this.error = message(error);
    }
  }
  /** Allow, deny (with a note), or hand back to the app's own prompt (`allow` null). */
  answer(id: string, allow: boolean | null, note = "") {
    void invoke("permission_answer", { id, allow, note });
  }
  dismiss(id: string) {
    void invoke("permission_dismiss", { id });
  }
  explain(id: string) {
    void invoke("permission_explain", { id });
  }
  configure(wait: number, explainer: string) {
    void invoke("permissions_configure", { wait, explainer }).catch(() => {});
  }
}

export const permissions = new Permissions();
