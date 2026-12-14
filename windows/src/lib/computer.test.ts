import { expect, it } from "vitest";
import { approvalText, chooseDriver, goLiveRequest, stillCurrent, stopControls, targetFor } from "./computer";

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

it("the task approves the chosen target only", () => {
  const info = { supported: true, automation: true, notepad: { handle: 1 }, screen: { handle: 2, screen: true } };
  expect(targetFor(info, "screen")).toEqual(info.screen);
  expect(targetFor(info, "notepad")).toEqual(info.notepad);
  expect(targetFor({ ...info, screen: undefined }, "screen")).toBeNull();
  expect(targetFor(undefined, "notepad")).toBeNull();
});

it("approvals name the app and what is allowed", () => {
  const base = { id: "a", image: "", full: false, confirm: false, grant: true };
  expect(approvalText({ ...base, app: "Firefox" }).title).toBe("Allow AIs to use Firefox?");
  expect(approvalText({ ...base, app: "Firefox", full: true }).detail).toContain("type");
  expect(approvalText({ ...base, app: "Mail", confirm: true }).title).toBe("Review this action in Mail");
  expect(approvalText({ ...base, app: "Paint", open: true }).title).toBe("Allow AIs to open Paint?");
  expect(approvalText(base).title).toBe("Allow AIs to use Notepad?");
});

it("Go Live starts with Claude Haiku in Direct unless Settings say otherwise", () => {
  const values = { handsFreeKind: "claude", handsFreeModel: "haiku", handsFreeMode: "direct" as const, usrPace: 2, usrStopStyle: "both", usrPointer: true, usrAllowWithoutAsking: false };
  expect(goLiveRequest(values)).toMatchObject({ kind: "claude", model: "haiku", delegation: { mode: "direct" }, unattended: false });
  expect(goLiveRequest({ ...values, handsFreeMode: "tandem", usrPace: 9 }).delegation).toEqual({ mode: "tandem", pace: 4, worker: "haiku" });
  expect(goLiveRequest({ ...values, handsFreeMode: "hybrid" }).delegation).toMatchObject({ mode: "hybrid", pace: 2 });
  expect(goLiveRequest({ ...values, handsFreeKind: "", handsFreeModel: "" })).toMatchObject({ kind: "claude", model: "haiku" });
});
it("Go Live's Tandem uses the executor chosen in Settings", () => {
  const values = { handsFreeKind: "codex", handsFreeModel: "", handsFreeMode: "tandem" as const, handsFreeWorker: "sonnet", usrPace: 2, usrStopStyle: "both", usrPointer: false, usrAllowWithoutAsking: false };
  expect(goLiveRequest(values).delegation).toEqual({ mode: "tandem", pace: 2, worker: "sonnet" });
});
