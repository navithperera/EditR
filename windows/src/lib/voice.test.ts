import { describe, expect, it } from "vitest";
import { currentTurn, excerpt, goLiveCommand, liveCommand } from "./voice";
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

describe("Go Live commands", () => {
  it("answers approvals only while one is showing", () => {
    expect(goLiveCommand("Allow.", [], true).kind).toBe("allow");
    expect(goLiveCommand("allow always", [], true).kind).toBe("always");
    expect(goLiveCommand("Deny", [], true).kind).toBe("deny");
    expect(goLiveCommand("allow", [], false)).toEqual({ kind: "say", text: "allow" });
  });
  it("controls the turn and Live", () => {
    expect(goLiveCommand("Pause").kind).toBe("pause");
    expect(goLiveCommand("ok, continue").kind).toBe("continue");
    expect(goLiveCommand("Stop.").kind).toBe("stop");
    expect(goLiveCommand("end live").kind).toBe("end");
    expect(goLiveCommand("  ").kind).toBe("empty");
  });
  it("picks options by name or number", () => {
    const options = ["Report.docx", "Notes.txt"];
    expect(goLiveCommand("notes.txt", options)).toEqual({ kind: "option", option: "Notes.txt" });
    expect(goLiveCommand("option 2", options)).toEqual({ kind: "option", option: "Notes.txt" });
    expect(goLiveCommand("the first one", options)).toEqual({ kind: "option", option: "Report.docx" });
    expect(goLiveCommand("option 3", options).kind).toBe("say");
    expect(goLiveCommand("open the report and print it", options)).toEqual({ kind: "say", text: "open the report and print it" });
  });
});
