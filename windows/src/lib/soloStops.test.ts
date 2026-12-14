import { expect, it } from "vitest";
import { defaultStops, moveStop, removeStop, stopsFor, stopWord } from "./soloStops";

it("follows the AIs on this PC until stops are set", () => {
  expect(defaultStops(["codex", "claude"]).map((s) => s.model)).toEqual(["haiku", "sonnet", "opus"]);
  expect(defaultStops(["codex"], "gpt").map((s) => s.effort)).toEqual(["low", "medium", "high"]);
  expect(defaultStops([])).toEqual([]);
  const six = Array.from({ length: 6 }, (_, i) => ({ kind: "claude", model: `m${i}`, effort: "" }));
  expect(stopsFor(six, ["claude"])).toHaveLength(5);
  expect(stopsFor([{ kind: "gemini", model: "", effort: "" }], ["claude"])[0].model).toBe("haiku");
});

it("names stops and keeps the start stop when moving or removing", () => {
  expect([0, 1, 2].map((l) => stopWord(l, 3))).toEqual(["Low", "Med", "Max"]);
  expect(stopWord(4, 5)).toBe("Max");
  const s = defaultStops(["claude"]);
  expect(moveStop(s, 1, 1, 0)).toEqual({ stops: [s[1], s[0], s[2]], start: 0 });
  expect(moveStop(s, 0, 1, 0).start).toBe(1);
  expect(moveStop(s, 1, 2, 3).stops).toBe(s);
  expect(removeStop(s, 1, 0)).toEqual({ stops: [s[1], s[2]], start: 0 });
  expect(removeStop(s, 2, 2).start).toBe(1);
});
