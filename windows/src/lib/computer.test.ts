import { expect, it } from "vitest";
import { chooseDriver, stillCurrent, stopControls } from "./computer";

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

it("offers a stop control or the permanent shortcut for each presentation", () => {
  expect(stopControls("both")).toEqual({ button: true, hint: true, clickable: false });
  expect(stopControls("hint")).toEqual({ button: false, hint: true, clickable: false });
  expect(stopControls("clickableHint")).toEqual({ button: false, hint: true, clickable: true });
  expect(stopControls("button")).toEqual({ button: true, hint: false, clickable: false });
  expect(stopControls("unknown").button).toBe(true);
});

it("defaults to an eligible seat and falls back when it leaves", () => {
  const drivers = ["Claude", "Codex"].map((name) => ({ name, model: "", kind: name.toLowerCase() }));
  const info = { drivers, room: "lab", title: "Lab", log: null };
  expect(chooseDriver(info, "")).toBe(drivers[0]);
  expect(chooseDriver(info, "Codex")).toBe(drivers[1]);
  expect(chooseDriver(info, "missing")).toBe(drivers[0]);
  expect(chooseDriver({ ...info, drivers: [] }, "")).toBeUndefined();
});
