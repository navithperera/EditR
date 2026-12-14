import { expect, it } from "vitest";
import { chatList, history, toClear } from "./chatList";
import type { ChatSummary, SavedChat } from "./chats.svelte";

const open = (id: string, title: string, extra: Partial<ChatSummary> = {}): ChatSummary => ({
  id, title, council: false, live: true, onAir: false, busy: false, unused: false, running: false, autosave: true,
  members: [], typing: [], latest: 0, ...extra,
});
const saved = (id: string, title: string, updated: string, project = ""): SavedChat => ({
  id, title, project, path: "", created: updated, updated, posts: 2, participants: [],
});

it("lists open chats first, then saved chats newest first, then projects", () => {
  const list = chatList(
    [open("r1", "Open one", { chatId: "s2" }), open("r2", "New chat", { unused: true })],
    [saved("s1", "Old", "2026-12-01T00:00:00Z"), saved("s2", "Open one", "2026-12-10T00:00:00Z"),
      saved("s3", "Newer", "2026-12-05T00:00:00Z"), saved("s4", "Plan", "2026-12-02T00:00:00Z", "Work"),
      saved("s5", "Hands-free", "2026-12-12T00:00:00Z", "Go Live")],
  );
  expect(list.recents.map((r) => r.id)).toEqual(["r1", "s3", "s1"]);
  expect(list.recents[0].kind === "open" && list.recents[0].saved?.id).toBe("s2");
  expect(list.projects).toEqual([{ name: "Work", rows: [expect.objectContaining({ id: "s4" })] }]);
  expect(chatList([open("r1", "Open one")], [saved("s4", "Plan", "x", "Work")], "work").recents).toEqual([]);
  expect(chatList([], [saved("s4", "Plan", "x", "Work")], "work").projects[0].rows).toHaveLength(1);
});

it("keeps Go Live sessions in History and clears by span and kind", () => {
  const all = [saved("a", "Chat", "2026-12-14T11:30:00Z"), saved("b", "Live", "2026-12-14T08:00:00Z", "Go Live"), saved("c", "Old", "2026-10-01T00:00:00Z")];
  expect(history(all, "goLive").map((s) => s.id)).toEqual(["b"]);
  expect(history(all, "chats").map((s) => s.id)).toEqual(["a", "c"]);
  const now = Date.parse("2026-12-14T12:00:00Z");
  expect(toClear(all, "hour", "both", now).map((s) => s.id)).toEqual(["a"]);
  expect(toClear(all, "day", "goLive", now).map((s) => s.id)).toEqual(["b"]);
  expect(toClear(all, "all", "chats", now).map((s) => s.id)).toEqual(["a", "c"]);
});
