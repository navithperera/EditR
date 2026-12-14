// The chat list as the Mac's 0.6.7 shows it, like Claude Code's: one Recents list, open chats
// first, then saved chats newest first, with projects after. An untouched new chat isn't listed
// (New stays selected while it shows), a saved chat that's open is listed once, and Go Live
// sessions leave the list for Settings › History.
import type { ChatSummary, SavedChat } from "./chats.svelte";

/** The project Go Live's sessions are saved in, as on the Mac. */
export const GO_LIVE = "Go Live";

export type Row =
  | { kind: "open"; id: string; title: string; chat: ChatSummary; saved?: SavedChat }
  | { kind: "saved"; id: string; title: string; saved: SavedChat };

const newest = (a: SavedChat, b: SavedChat) => b.updated.localeCompare(a.updated);
const matches = (query: string, ...texts: string[]) => {
  const q = query.trim().toLowerCase();
  return !q || texts.some((t) => t.toLowerCase().includes(q));
};

export function chatList(open: ChatSummary[], saved: SavedChat[], query = "") {
  const byId = new Map(saved.map((s) => [s.id, s]));
  const openRows: Row[] = open
    .filter((c) => !c.unused && matches(query, c.title))
    .map((c) => ({ kind: "open" as const, id: c.id, title: c.title, chat: c, saved: c.chatId ? byId.get(c.chatId) : undefined }));
  const openSaved = new Set(open.map((c) => c.chatId).filter(Boolean));
  const listed = saved.filter((s) => s.project !== GO_LIVE && !openSaved.has(s.id) && matches(query, s.title, s.project));
  const savedRow = (s: SavedChat): Row => ({ kind: "saved", id: s.id, title: s.title, saved: s });
  const recents = [...openRows, ...listed.filter((s) => !s.project).sort(newest).map(savedRow)];
  const names = [...new Set(listed.filter((s) => s.project).map((s) => s.project))].sort((a, b) => a.localeCompare(b));
  const projects = names.map((name) => ({ name, rows: listed.filter((s) => s.project === name).sort(newest).map(savedRow) }));
  return { recents, projects };
}

/** Saved chats for Settings › History: chats or Go Live sessions, newest first. */
export function history(saved: SavedChat[], kind: "chats" | "goLive", query = "") {
  return saved
    .filter((s) => (kind === "goLive") === (s.project === GO_LIVE) && matches(query, s.title, s.project))
    .sort(newest);
}

export type Span = "hour" | "day" | "week" | "month" | "all";
export const spans: Record<Span, string> = { hour: "Past hour", day: "Past 24 hours", week: "Past 7 days", month: "Past 4 weeks", all: "All time" };
export type Clear = "both" | "chats" | "goLive";
export const clears: Record<Clear, string> = { both: "Chats and Go Live", chats: "Chats only", goLive: "Go Live only" };

/** The saved chats Delete History removes: changed within the span, of the kind chosen. */
export function toClear(saved: SavedChat[], span: Span, clear: Clear, now = Date.now()) {
  const ago = { hour: 3600e3, day: 86400e3, week: 7 * 86400e3, month: 28 * 86400e3, all: Infinity }[span];
  return saved.filter((s) => {
    if (clear !== "both" && (clear === "goLive") !== (s.project === GO_LIVE)) return false;
    if (span === "all") return true;
    const at = Date.parse(s.updated);
    return Number.isFinite(at) && now - at <= ago;
  });
}
