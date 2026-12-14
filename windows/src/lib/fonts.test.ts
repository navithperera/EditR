import { expect, it } from "vitest";
import { fontFamily, fontKeys, loadFont } from "./fonts";
import { sanitize } from "./prefs.svelte";

it("round trips a separate font for every style and keeps the editor independent", () => {
  const saved = sanitize({
    nativeInterfaceFont: "Arial", folioInterfaceFont: "Georgia",
    bloomInterfaceFont: "Verdana", retroInterfaceFont: "Tahoma",
    editorFont: "Monospaced", editorSize: 19,
  });
  expect(Object.values(fontKeys).map((key) => saved[key])).toEqual(["Arial", "Tahoma", "Georgia", "Verdana"]);
  expect(saved.editorFont).toBe("Monospaced");
  expect(saved.editorSize).toBe(19);
  expect(sanitize({ retroInterfaceFont: true }).retroInterfaceFont).toBe("");
});

it("quotes system families and only maps valid private keys to local CSS names", async () => {
  expect(await loadFont('Name "one"')).toBe('"Name \\"one\\""');
  const hash = "a".repeat(64);
  expect(fontFamily("file:" + hash + ".otf")).toBe("EditR-" + hash);
  expect(fontFamily("file:../a.ttf")).toBe("");
  expect(fontFamily("bad\nname")).toBe("");
  await expect(loadFont("file:" + hash + ".ttf")).rejects.toThrow("couldn’t load");
});

it("keeps Bloom's seed apart from Native's accent, starting from the old colour", async () => {
  const { accentKey } = await import("./prefs.svelte");
  expect(sanitize({ accentRGB: 0x336699 }).bloomRGB).toBe(0x336699);
  expect(sanitize({ accentRGB: 0x336699, bloomRGB: 0x112233 }).bloomRGB).toBe(0x112233);
  expect(sanitize({}).bloomRGB).toBe(-1);
  expect([accentKey("bloom"), accentKey("native"), accentKey("folio")]).toEqual(["bloomRGB", "accentRGB", "accentRGB"]);
});
