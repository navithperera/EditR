// Small text helpers shared by several screens.

/** "Today · 14:05" style dates for history entries, like the Mac's relative dates. */
export function when(iso: string, now = new Date()): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(now) - day(date)) / 86_400_000);
  const relative =
    days === 0
      ? "Today"
      : days === 1
        ? "Yesterday"
        : days > 1 && days < 7
          ? `${days} days ago`
          : date.toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
  return `${relative} · ${date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })}`;
}

/** "5 minutes ago", "yesterday", like the Mac's `.relative(presentation: .named)`. */
export function ago(iso: string, now = new Date()): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  const seconds = Math.round((date.getTime() - now.getTime()) / 1000);
  const words = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
  const steps: [Intl.RelativeTimeFormatUnit, number][] = [
    ["year", 31_536_000],
    ["month", 2_592_000],
    ["week", 604_800],
    ["day", 86_400],
    ["hour", 3600],
    ["minute", 60],
  ];
  for (const [unit, size] of steps) {
    if (Math.abs(seconds) >= size) return words.format(Math.round(seconds / size), unit);
  }
  return words.format(0, "second");
}

/** The time of day, for "Up to date as of 14:05". */
export function clock(date: Date): string {
  return date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
}

/** A new note's file from its name and folder, as the Mac's New Note sheet makes it. */
export function notePath(title: string, folder: string): string {
  const name = title
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean)
    .join("-");
  return name ? `${folder}/${name}.md` : "";
}

/** "1 change" or "3 changes". */
export function count(n: number, one: string, many = one + "s"): string {
  return `${n} ${n === 1 ? one : many}`;
}

/** A Markdown note without its YAML front matter, line by line, as the preview shows it. */
export function bodyLines(raw: string): string[] {
  const lines = raw.split(/\r?\n/);
  if (lines[0] === "---") {
    const end = lines.indexOf("---", 1);
    if (end > 0) return lines.slice(end + 1);
  }
  return lines;
}

export type Span =
  | { kind: "text"; text: string }
  | { kind: "strong"; text: string }
  | { kind: "em"; text: string }
  | { kind: "code"; text: string }
  | { kind: "wikilink"; target: string; text: string }
  | { kind: "link"; href: string; text: string };

/** Inline Markdown in one line: **bold**, *italic*, `code`, [[wikilinks]] and [links](url). */
export function inline(line: string): Span[] {
  const spans: Span[] = [];
  const pattern = /\[\[([^\]]+)\]\]|\[([^\]]+)\]\(([^)\s]+)\)|`([^`]+)`|\*\*([^*]+)\*\*|\*([^*]+)\*|_([^_]+)_/g;
  let last = 0;
  for (const match of line.matchAll(pattern)) {
    const at = match.index ?? 0;
    if (at > last) spans.push({ kind: "text", text: line.slice(last, at) });
    if (match[1] !== undefined) {
      const [target, label] = match[1].split("|");
      spans.push({ kind: "wikilink", target, text: label ?? target });
    } else if (match[2] !== undefined) {
      spans.push({ kind: "link", text: match[2], href: match[3] });
    } else if (match[4] !== undefined) {
      spans.push({ kind: "code", text: match[4] });
    } else if (match[5] !== undefined) {
      spans.push({ kind: "strong", text: match[5] });
    } else {
      spans.push({ kind: "em", text: match[6] ?? match[7] });
    }
    last = at + match[0].length;
  }
  if (last < line.length) spans.push({ kind: "text", text: line.slice(last) });
  return spans;
}

/** Split a list typed with commas, as the note details form does. */
export function list(text: string): string[] {
  return text
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean);
}

/** A SHA-256 hex digest, for the engine's `--base-sha256` checks. */
export async function sha256(text: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** AIs a memory export can come from, as the Mac's organizer knows them, with words that name them. */
export const sources: { id: string; name: string; needles: string[] }[] = [
  { id: "chatgpt", name: "ChatGPT", needles: ["chatgpt", "openai"] },
  { id: "gemini", name: "Gemini", needles: ["gemini"] },
  { id: "claude", name: "Claude", needles: ["claude"] },
  { id: "copilot", name: "Copilot", needles: ["copilot"] },
  { id: "perplexity", name: "Perplexity", needles: ["perplexity"] },
  { id: "grok", name: "Grok", needles: ["grok"] },
  { id: "meta-ai", name: "Meta AI", needles: ["meta ai"] },
  { id: "mistral", name: "Le Chat", needles: ["le chat", "mistral"] },
  { id: "deepseek", name: "DeepSeek", needles: ["deepseek"] },
];

/** The AI named earliest in an export, so "Memory export from Gemini" wins over a later mention
 *  of another AI in the memories themselves. */
export function detectSource(raw: string): string | null {
  const head = raw.slice(0, 600).toLowerCase();
  let best: { at: number; id: string } | null = null;
  for (const source of sources) {
    for (const needle of source.needles) {
      const at = head.indexOf(needle);
      if (at >= 0 && (!best || at < best.at)) best = { at, id: source.id };
    }
  }
  return best?.id ?? null;
}

/** A memory check finding's kind as the Mac labels it. */
export function findingLabel(kind: string): string {
  const labels: Record<string, string> = {
    status_contradiction: "Status",
    near_duplicate: "Duplicate",
    combined_statement: "Combined",
    outside_heading: "No category",
    missing_related: "Missing link",
    date_anomaly: "Date",
    ambiguous_person: "Unnamed person",
  };
  return labels[kind] ?? kind;
}

/** A download size the way Windows shows it: "118 MB", "3.4 GB". */
export function size(bytes: number): string {
  const mb = bytes / 1e6;
  if (mb < 1) return "under 1 MB";
  if (mb < 1000) return `${Math.round(mb)} MB`;
  return `${(mb / 1000).toFixed(1)} GB`;
}
