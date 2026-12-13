import { describe, expect, it } from "vitest";
import { hex, hue, kindColour, oklch, readableAccent, shade, systemAccent, variables, type ThemeInput } from "./theme";

const base: ThemeInput = { style: "native", dark: false, sansHeadings: false, accentRGB: systemAccent, systemAccent: 0x0078d4, mica: true };

describe("colour maths", () => {
  it("writes colours as hex", () => {
    expect(hex(0x0078d4)).toBe("#0078d4");
    expect(hex(0)).toBe("#000000");
  });
  it("finds OKLCH hues", () => {
    // Pure red sits near 29°, blue near 264° in OKLCH.
    expect(hue(0xff0000)).toBeCloseTo(29.2, 0);
    expect(hue(0x0000ff)).toBeCloseTo(264.1, 0);
  });
  it("keeps OKLCH colours inside sRGB", () => {
    for (const h of [0, 90, 180, 270]) expect(oklch(0.7, 0.4, h)).toMatch(/^#[0-9a-f]{6}$/);
    expect(oklch(1, 0, 0)).toBe("#ffffff");
  });
  it("darkens pale accents for light pages only", () => {
    expect(readableAccent(0xffff00, false)).not.toBe("#ffff00");
    expect(readableAccent(0xffff00, true)).toBe("#ffff00");
    expect(readableAccent(0x004080, false)).toBe("#004080");
    expect(readableAccent(0x0078d4, false)).not.toBe("#0078d4");
    expect(readableAccent(0, true)).toBe("#a2a2a2");
  });
  it("shades towards white and black", () => {
    expect(shade(0x808080, 1)).toBe("#ffffff");
    expect(shade(0x808080, -1)).toBe("#000000");
  });
});

describe("variables", () => {
  it("lets Mica show through Native", () => {
    expect(variables(base).canvas).toBe("transparent");
    expect(variables({ ...base, mica: false }).canvas).toBe("#f3f3f3");
    expect(variables({ ...base, mica: false, dark: true }).canvas).toBe("#202020");
  });
  it("uses Windows' accent shades in Native", () => {
    expect(variables(base).primary).toBe(shade(0x0078d4, -0.2));
    expect(variables({ ...base, dark: true }).primary).toBe(shade(0x0078d4, 0.45));
    expect(variables({ ...base, accentRGB: 0xff8800 }).primary).toBe(readableAccent(0xff8800, false));
  });
  it("uses the Mac's Folio values", () => {
    const light = variables({ ...base, style: "folio" });
    const dark = variables({ ...base, style: "folio", dark: true });
    expect(light.canvas).toBe("#faf9f5");
    expect(dark.canvas).toBe("#1c1b18");
    expect(light.primary).toBe("#9b432b");
    expect(dark.primary).toBe("#f1ad70");
    expect(light["kind-profile"]).toBe("#d97757");
    expect(light["font-heading"]).toContain("Newsreader");
    expect(variables({ ...base, style: "folio", sansHeadings: true })["font-heading"]).toContain("Plus Jakarta Sans");
    expect(light["r-card"]).toBe("8px");
  });
  it("derives Bloom from the seed colour", () => {
    const blue = variables({ ...base, style: "bloom", accentRGB: 0x0000ff });
    const red = variables({ ...base, style: "bloom", accentRGB: 0xff0000 });
    expect(blue.primary).not.toBe(red.primary);
    expect(blue["button-radius"]).toBe("999px");
    expect(variables({ ...base, style: "bloom", dark: true }).canvas).not.toBe(variables({ ...base, style: "bloom" }).canvas);
  });
  it("gives every style the same variables", () => {
    const keys = Object.keys(variables(base)).sort();
    expect(Object.keys(variables({ ...base, style: "folio" })).sort()).toEqual(keys);
    expect(Object.keys(variables({ ...base, style: "bloom" })).sort()).toEqual(keys);
  });
  it("names kind colours", () => {
    expect(kindColour("project")).toBe("var(--kind-project)");
    expect(kindColour("anything")).toBe("var(--kind-other)");
  });
});

describe("Retro", () => {
  it("has the same tokens as Native and ignores accent, Mica and Folio headings", () => {
    for (const dark of [false, true]) {
      const input = { ...base, style: "retro" as const, dark };
      const v = variables(input);
      expect(Object.keys(v).sort()).toEqual(Object.keys(variables(base)).sort());
      expect(v).toEqual(variables({ ...input, accentRGB: 123, mica: false, sansHeadings: true }));
      expect(v.canvas).toBe(dark ? "#15151b" : "#f7f6f2");
      expect(v.text).toBe(dark ? "#f2f0e9" : "#191919");
      expect(v.primary).toBe(dark ? "#ffb642" : "#ad3016");
      expect(v["on-primary"]).toBe(dark ? "#19191d" : "#fffcf4");
      expect(v["button-radius"]).toBe("3px");
      expect(v["kind-knowledge"]).toBe(v.tertiary);
      expect(v["kind-journal"]).toBe(v.positive);
    }
  });
});

it("keeps action labels legible for saturated, pale and dark accents", () => {
  const luminance = (colour: string) => {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(colour.slice(i, i + 2), 16) / 255)
      .map((c) => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  for (const style of ["native", "bloom", "folio", "retro"] as const) {
    for (const dark of [true, false]) {
      for (const accentRGB of [0, 0xffffff, 0xffff00, 0xff8800, 0x0078d4, 0x00ff00, 0xff00ff, 0x0000ff]) {
        const v = variables({ ...base, style, dark, accentRGB });
        const a = luminance(v.primary);
        const b = luminance(v["on-primary"]);
        expect((Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)).toBeGreaterThanOrEqual(4.5);
      }
    }
  }
});
