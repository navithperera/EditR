import { expect, it } from "vitest";
import { stillCurrent } from "./computer";

it("clears an old preview if the window moves, closes or changes displays", () => {
  const notepad = { left: -400, dpi: 144, pid: 100, monitor: [-1200, 0, 0, 900] };
  const info = { notepad, supported: true, automation: true };
  expect(stillCurrent(info, info)).toBe(true);
  expect(stillCurrent(info, { ...info, supported: false })).toBe(false);
  expect(stillCurrent(info, { ...info, notepad: null })).toBe(false);
  for (const change of [{ left: -399 }, { dpi: 96 }, { pid: 101 }, { monitor: [0, 0, 1200, 900] }]) {
    expect(stillCurrent(info, { ...info, notepad: { ...notepad, ...change } })).toBe(false);
  }
});
