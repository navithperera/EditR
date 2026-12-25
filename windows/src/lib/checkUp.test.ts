import { describe, expect, it } from "vitest";
import { appCheck, diagnostics, helperCheck, snapshotDate, snapshotDue, studioCheck, worst, type Check } from "./checkUp";
import type { Inventory } from "./models";

const app = { key: "codex", name: "Codex", stale: false, connected: false, found: true };
const studio = (over: Partial<Inventory>): Inventory => ({ models: [], available: 0, status: "running", error: "", ollama: [], phi: false, ...over });

describe("Check Up", () => {
  it("says what each AI app needs", () => {
    expect(appCheck({ ...app, connected: true, path: "C:\\bin\\codex.exe" })).toMatchObject({ status: "ok", detail: "Connected. Runs C:\\bin\\codex.exe." });
    expect(appCheck({ ...app, connected: true })?.fix).toBeUndefined();
    expect(appCheck(app)).toMatchObject({ status: "ok", fix: "connectedAIs" });
    expect(appCheck({ ...app, stale: true })?.status).toBe("warn");
    expect(appCheck({ ...app, error: "Can't read config.toml" })).toMatchObject({ status: "warn", detail: "Can't read config.toml" });
    expect(appCheck({ ...app, found: false })?.detail).toContain("Not found");
    expect(appCheck({ ...app, key: "claude-desktop", found: false })).toBeNull();
  });

  it("offers to start LM Studio only when that would help", () => {
    expect(studioCheck(studio({ status: "notInstalled", error: "off" }))).toBeNull();
    expect(studioCheck(studio({ status: "serverOff", error: "off" }))).toMatchObject({ status: "warn", fix: "startLMStudio" });
    expect(studioCheck(studio({ status: "closed", error: "off" }))).toMatchObject({ status: "ok", fix: "startLMStudio" });
    expect(studioCheck(studio({ error: "HTTP 500" }))).toEqual({ id: "lmstudio", title: "LM Studio", status: "warn", detail: "HTTP 500" });
    expect(studioCheck(studio({}))?.detail).toBe("Its server is on, with 0 models.");
  });

  it("sums up by the worst check", () => {
    const row = (status: Check["status"]): Check => ({ id: status, status, title: "", detail: "" });
    expect(worst([row("ok")])).toBe("ok");
    expect(worst([row("ok"), row("warn")])).toBe("warn");
    expect(worst([row("warn"), row("fail"), row("ok")])).toBe("fail");
  });

  it("keeps names and places out of diagnostics", () => {
    const rows: Check[] = [
      { id: "engine", status: "fail", title: "Memory folder", detail: "Missing: c:\\users\\sam (work)\\Smith Family\\x.md" },
      { id: "history", status: "fail", title: "History", detail: "fatal: C:/Users/Sam (Work)/AppData/shadow.git" },
      { id: "unreadable", status: "warn", title: "Files EditR can't read", detail: "people/priya.md: broken" },
      helperCheck(false, "C:\\Users\\Sam (Work)\\AppData\\editr-engine.exe"),
    ];
    const text = diagnostics("EditR 1", new Date(0), rows, "C:\\Users\\Sam (Work)\\Smith Family\\", "C:\\Users\\Sam (Work)");
    expect(text).not.toMatch(/sam|smith|priya/i);
    expect(text).toContain("[FAIL] Memory folder: Missing: <memory folder>\\x.md");
    expect(text).toContain("~/AppData/shadow.git");
    expect(text).toContain("Checked 1970-01-01T00:00:00.000Z");
    expect(diagnostics("EditR 1", new Date(0), rows.slice(2, 3), "", "")).toContain("Names left out.");
  });
});

describe("snapshots", () => {
  it("are due a day after the last, or when the clock went back", () => {
    const day = 86_400_000;
    expect(snapshotDue(0, 5 * day)).toBe(true);
    expect(snapshotDue(5 * day, 6 * day - 1)).toBe(false);
    expect(snapshotDue(5 * day, 6 * day)).toBe(true);
    expect(snapshotDue(9 * day, 6 * day)).toBe(true);
  });
  it("show when they were made", () => {
    expect(snapshotDate("2026-12-19 143005")).toContain("2026");
    expect(snapshotDate("odd name")).toBe("odd name");
  });
});
