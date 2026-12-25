// What Settings › Check Up shows and Copy Diagnostics copies, apart from the window so it can be
// tested. The Mac's is macos/EditR/App/CheckUp.swift.
import { studioExplanation, type Inventory } from "./models";

export type Status = "ok" | "warn" | "fail";
/** What a check offers to fix it. */
export type Fix = "startLMStudio" | "connectedAIs";
export interface Check {
  id: string;
  status: Status;
  title: string;
  detail: string;
  fix?: Fix;
}

export function worst(rows: Check[]): Status {
  return rows.some((r) => r.status === "fail") ? "fail" : rows.some((r) => r.status === "warn") ? "warn" : "ok";
}

export function helperCheck(answered: boolean, path: string): Check {
  const base = { id: "mcp", title: "Helper for AI apps" };
  return answered
    ? { ...base, status: "ok", detail: "Starts and answers." }
    : { ...base, status: "fail", detail: `EditR's helper at ${path} didn't answer. Reinstall EditR, then reconnect your AI apps.` };
}

/** One AI app: found, and connected to this copy of EditR. Null for an app without a command that
 *  isn't on this PC. */
export function appCheck(app: {
  key: string;
  name: string;
  error?: string | null;
  stale: boolean;
  connected: boolean;
  found: boolean;
  path?: string | null;
}): Check | null {
  const row = { id: `ai-${app.key}`, title: app.name };
  if (app.error) return { ...row, status: "warn", detail: app.error, fix: "connectedAIs" };
  if (app.stale)
    return { ...row, status: "warn", detail: "Connected to an older copy of EditR, as after EditR moves. Reconnect it.", fix: "connectedAIs" };
  if (!app.found) {
    // An app that isn't installed is fine; say where EditR looked in case it is.
    if (app.key === "claude-desktop") return null;
    return { ...row, status: "ok", detail: "Not found. Looked in your PATH and the folders its installer uses.", fix: "connectedAIs" };
  }
  const runs = app.path ? ` Runs ${app.path}.` : "";
  return app.connected
    ? { ...row, status: "ok", detail: `Connected.${runs}` }
    : { ...row, status: "ok", detail: `Found, not connected.${runs}`, fix: "connectedAIs" };
}

/** LM Studio, when it's on this PC: whether its server is on. */
export function studioCheck(data: Inventory): Check | null {
  const row = { id: "lmstudio", title: "LM Studio" };
  if (data.status === "notInstalled") return null;
  if (data.status !== "running")
    return { ...row, status: data.status === "serverOff" ? "warn" : "ok", detail: studioExplanation(data.status), fix: "startLMStudio" };
  if (data.error) return { ...row, status: "warn", detail: data.error };
  const n = data.models.length;
  return { ...row, status: "ok", detail: `Its server is on, with ${n} ${n === 1 ? "model" : "models"}.` };
}

/** A report to paste into a bug report: versions and each check's result, without the memory
 *  folder's location (it can name people or projects), note names or the owner's home folder. */
export function diagnostics(about: string, checked: Date, rows: Check[], vault: string, home: string): string {
  const lines = rows.map((r) => {
    // This row names notes, which can name people or projects.
    const detail = r.id === "unreadable" ? "Names left out." : r.detail;
    return `[${r.status.toUpperCase()}] ${r.title}: ${detail}`;
  });
  let text = [about, `Checked ${checked.toISOString()}`, "", ...lines].join("\n");
  for (const [path, name] of [
    [vault, "<memory folder>"],
    [home, "~"],
  ]) {
    const bare = path.replace(/[\\/]+$/, "");
    // Windows ignores case, and Git writes paths with forward slashes.
    const pattern = bare.split(/[\\/]/).map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("[\\\\/]+");
    if (bare) text = text.replace(new RegExp(pattern, "gi"), () => name);
  }
  return text;
}

/** Whether a day has passed since the last snapshot. A clock set back counts as due. */
export function snapshotDue(last: number, now: number): boolean {
  return now - last >= 86_400_000 || last > now;
}

/** "19 Dec 2026, 14:30" from the engine's "2026-12-19 143005". */
export function snapshotDate(when: string): string {
  const parts = /^(\d{4})-(\d\d)-(\d\d) (\d\d)(\d\d)(\d\d)$/.exec(when)?.slice(1).map(Number);
  if (!parts) return when;
  const [year, month, day, hour, minute, second] = parts;
  return new Date(year, month - 1, day, hour, minute, second).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}
