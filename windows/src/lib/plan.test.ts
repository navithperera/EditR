import { expect, it } from "vitest";
import { describe, needsFocus } from "./plan";
it("shows the exact action and literal in the local review", () => {
  expect(describe({ kind: "type", value: "Hi,\nthen type." })).toBe('Type "Hi,\\nthen type."');
  expect(describe({ kind: "keys", value: ["ctrl", "a"] })).toBe("Press ctrl + a");
  expect(describe({ kind: "click", value: ["A", "right", 1] })).toBe("Right-click A");
  expect(describe({ kind: "click", value: ["A", "left", 2] })).toBe("Double-click A");
  expect(describe({ kind: "until", value: [-3, "Start"] })).toBe("Scroll up until Start");
  expect(describe({ kind: "wait", value: 400 })).toBe("Wait 0.4 s");
});
it("reviews foreground needs across the whole task", () => {
  expect(needsFocus([{ kind: "scroll", value: [3, ""] }, { kind: "waitFor", value: "End" }])).toBe(false);
  expect(needsFocus([{ kind: "wait", value: 500 }, { kind: "type", value: "Hi" }])).toBe(true);
  expect(needsFocus([{ kind: "scroll", value: [3, "editor"] }])).toBe(true);
});
