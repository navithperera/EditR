import { expect, it } from "vitest";
import { currentTurn, excerpt, liveCommand } from "./voice";
it("ends or mutes only on an exact spoken command", () => {
  expect(liveCommand("Stop!")).toBe("end");
  expect(liveCommand("Pause.")).toBe("mute");
  expect(liveCommand("please stop writing")).toBe("say");
  expect(liveCommand("allow always")).toBe("say");
  expect(liveCommand(" ")).toBe("empty");
});
it("ignores stale microphone events and changed rooms", () => {
  expect(currentTurn("t", "t", "a", "a")).toBe(true);
  expect(currentTurn("t", "old", "a", "a")).toBe(false);
  expect(currentTurn("t", "t", "a", "b")).toBe(false);
  expect(currentTurn("t", "t", "a", null)).toBe(false);
  expect(currentTurn("", "", "a", "a")).toBe(false);
});
it("keeps reports silent and limits spoken text", () => {
  expect(excerpt("Computer Use stopped")).toBe("");
  expect(excerpt("AI-only note")).toBe("");
  expect(excerpt("a".repeat(500))).toHaveLength(320);
});
