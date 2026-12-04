// Reorganize with AI and DreamR as the window sees them: the types the Rust side sends
// (src-tauri/src/ai/reorganize.rs and dreamr.rs), and the helpers their screens share with the
// Mac's ReorganizeChangeRow and DreamReviewSheet.
import { ago } from "./format";
import type { ModelChoice } from "./chats.svelte";

export interface AIMember {
  engine: "claude" | "codex" | "gemini" | "lmStudio";
  model: string;
  effort: string;
  enabled?: boolean;
  copy?: number;
  search?: boolean;
}
/** Which AI does a job: one AI, or the MixR council. */
export interface AIChoice {
  member: AIMember;
  council: boolean;
}
/** The AIs a job can use, with the chosen one's models and efforts. */
export interface AIOptions {
  options: { id: string; label: string; member: AIMember }[];
  models: ModelChoice[];
  efforts: string[];
  recommended: AIChoice | null;
  recommendedName: string | null;
  name: string | null;
}
export interface Change {
  path: string;
  /** The note now; null for a note the AI creates. */
  before: string | null;
  /** The AI's version; null when it deletes the note. */
  after: string | null;
}
export interface Plan {
  changes: Change[];
  summary: string;
  skipped: string[];
}
/** A reorganization or dream that can still be undone. */
export interface Backup {
  id: string;
  kind: string;
  created: string;
  expires: string;
  prompt: string;
  ai: string;
  paths: string[];
}
export type ReorganizePhase =
  | { phase: "choosing" }
  | { phase: "working"; since: number }
  | { phase: "preview"; plan: Plan }
  | { phase: "applied"; backup: Backup };
export type ReorganizeView = ReorganizePhase & {
  selected: string[];
  instruction: string;
  choice: AIChoice | null;
  ai: AIOptions;
  backups: Backup[];
  issue: string;
  progress: string;
};
export interface Dream {
  plan: Plan;
  ai: string;
  created: number;
  notes: number;
  failed: string[];
  privateSkipped: number;
}
export type Frequency = "onDemand" | "daily" | "weekly" | "monthly";
export const frequencies: [Frequency, string][] = [
  ["onDemand", "Only when I ask"],
  ["daily", "Every day"],
  ["weekly", "Every week"],
  ["monthly", "Every month"],
];
export type DreamPhase = { phase: "idle" } | { phase: "dreaming"; step: string; done: number; total: number; since: number };
export type DreamView = DreamPhase & {
  dream: Dream | null;
  issue: string;
  frequency: Frequency;
  choice: AIChoice | null;
  ai: AIOptions;
  last: number | null;
  nextDue: number | null;
  idleMinutes: number;
};

export function changeKind(change: Change): "New" | "Deleted" | "Changed" {
  return change.before === null ? "New" : change.after === null ? "Deleted" : "Changed";
}

export interface DiffRow {
  kind: "+" | "-" | " ";
  text: string;
}

/** A line diff of a change, with unchanged runs longer than six lines shortened. */
export function diffLines(change: Change): DiffRow[] {
  const old = (change.before ?? "").split("\n");
  const fresh = (change.after ?? "").split("\n");
  if (change.before === null) return fresh.map((text) => ({ kind: "+", text }));
  if (change.after === null) return old.map((text) => ({ kind: "-", text }));
  const rows: DiffRow[] = [];
  if (old.length * fresh.length > 4_000_000) {
    // Too large to compare line by line: show the old and new versions whole.
    rows.push(...old.map((text) => ({ kind: "-" as const, text })), ...fresh.map((text) => ({ kind: "+" as const, text })));
  } else {
    // The longest common subsequence, from the end, then walked from the start.
    const n = old.length;
    const m = fresh.length;
    const lcs = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1));
    for (let i = n - 1; i >= 0; i--)
      for (let j = m - 1; j >= 0; j--)
        lcs[i][j] = old[i] === fresh[j] ? lcs[i + 1][j + 1] + 1 : Math.max(lcs[i + 1][j], lcs[i][j + 1]);
    let i = 0;
    let j = 0;
    while (i < n || j < m) {
      if (i < n && j < m && old[i] === fresh[j]) {
        rows.push({ kind: " ", text: fresh[j] });
        i++;
        j++;
      } else if (j < m && (i === n || lcs[i][j + 1] > lcs[i + 1][j])) {
        rows.push({ kind: "+", text: fresh[j++] });
      } else {
        rows.push({ kind: "-", text: old[i++] });
      }
    }
  }
  // Shorten long unchanged runs.
  const out: DiffRow[] = [];
  let run: DiffRow[] = [];
  const flush = () => {
    if (run.length > 6) out.push(...run.slice(0, 2), { kind: " ", text: `  ⋯ ${run.length - 4} unchanged lines` }, ...run.slice(-2));
    else out.push(...run);
    run = [];
  };
  for (const row of rows) {
    if (row.kind === " ") run.push(row);
    else {
      flush();
      out.push(row);
    }
  }
  flush();
  return out;
}

/** "undo until 23 hours from now", as Reorganize says how long a backup is kept. */
export function until(backup: Backup, now = new Date()): string {
  const date = new Date(backup.expires);
  if (Number.isNaN(date.getTime())) return "can be undone for a day";
  return `undo until ${ago(backup.expires, now).replace(/^in /, "")} from now`;
}

/** A note's frontmatter fields, one level deep (as DreamR reads them). */
export function frontmatter(raw: string): Record<string, string> {
  const text = raw.replaceAll("\r\n", "\n");
  if (!text.startsWith("---\n")) return {};
  const end = text.indexOf("\n---", 4);
  if (end < 0) return {};
  const out: Record<string, string> = {};
  for (const line of text.slice(4, end).split("\n")) {
    const colon = line.indexOf(":");
    if (colon < 0 || line.startsWith(" ") || line.startsWith("-")) continue;
    out[line.slice(0, colon)] = line
      .slice(colon + 1)
      .trim()
      .replace(/^["']+|["']+$/g, "");
  }
  return out;
}

/** What a dream does: notes rewritten, new, merged away and moved on the map. */
export function dreamStats(plan: Plan) {
  const kinds = plan.changes.map(changeKind);
  return {
    changed: kinds.filter((k) => k === "Changed").length,
    added: kinds.filter((k) => k === "New").length,
    deleted: kinds.filter((k) => k === "Deleted").length,
    mapped: plan.changes.filter(
      (c) => c.after !== null && frontmatter(c.before ?? "").branch !== frontmatter(c.after).branch,
    ).length,
  };
}
