import { describe, expect, it } from "vitest";
import { defaults, sanitize } from "./prefs.svelte";
import { setupInstructions, setupSnippet } from "./setup";

describe("app settings", () => {
  it("keeps Home layout independent of style, appearance and editor choices", () => {
    expect(sanitize({ style: "retro" }).homeTiles).toBe(false);
    expect(sanitize({ homeTiles: "true" }).homeTiles).toBe(false);
    const saved = { style: "retro", homeTiles: true, appearance: "Midnight", editorMode: "Split" };
    for (const style of ["retro", "native", "folio", "bloom"]) {
      expect(sanitize({ ...saved, style })).toMatchObject({ ...saved, style });
    }
  });
  it("fills in what's missing and drops wrong types", () => {
    expect(sanitize({})).toEqual(defaults);
    const saved = sanitize({ editorSize: "big", style: "bloom", showInspector: false, unknown: 1 });
    expect(saved.editorSize).toBe(14);
    expect(saved.style).toBe("bloom");
    expect(saved.showInspector).toBe(false);
    expect("unknown" in saved).toBe(false);
  });
  it("turns the removed Dusk appearance into Midnight", () => {
    expect(sanitize({ appearance: "Dusk" }).appearance).toBe("Midnight");
    expect(sanitize({ appearance: "Sepia" }).appearance).toBe("System");
    expect(sanitize({ style: "liquid" }).style).toBe("native");
  });
});

describe("setup code", () => {
  const engine = String.raw`C:\Users\someone\AppData\Local\EditR\editr-engine.exe`;
  it("escapes the Windows path in JSON", () => {
    const code = setupSnippet("Claude Desktop", engine);
    expect(JSON.parse(code)).toEqual({ mcpServers: { editr: { args: ["mcp"], command: engine } } });
    expect(code).toContain(String.raw`C:\\Users`);
  });
  it("adds the stdio type for Claude Code", () => {
    expect(JSON.parse(setupSnippet("Claude Code", engine)).mcpServers.editr.type).toBe("stdio");
  });
  it("gives Codex a TOML literal string, which needs no escaping", () => {
    expect(setupSnippet("ChatGPT & Codex", engine)).toBe(`[mcp_servers.editr]\ncommand = '${engine}'\nargs = ["mcp"]`);
    expect(setupInstructions("ChatGPT & Codex")).toContain(String.raw`%USERPROFILE%\.codex\config.toml`);
  });
});
