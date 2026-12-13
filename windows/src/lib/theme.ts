// EditR's four looks, as on the Mac (macos/EditR/Views/Theme.swift). Native follows Windows 11's
// own apps: Segoe UI Variable, Fluent colours and Mica, with Windows' accent colour. Folio and
// Bloom use exactly the Mac's values. Every screen reads the result as CSS variables.

export type Style = "native" | "folio" | "bloom" | "retro";

export const styles: { id: Style; title: string; summary: string }[] = [
  {
    id: "native",
    title: "Native",
    summary: "Looks like Windows' own apps: Segoe UI, Mica and your PC's accent colour.",
  },
  {
    id: "folio",
    title: "Folio",
    summary: "Warm editorial minimalism: parchment paper, serif headings, crisp hairlines and earthy accents.",
  },
  {
    id: "bloom",
    title: "Bloom",
    summary: "Material You: soft tonal colours from your accent colour, rounded pills and lively motion.",
  },
  {
    id: "retro",
    title: "Retro",
    summary: "Graphic type, crisp edges and stepped pixel illustrations.",
  },
];

export interface ThemeInput {
  style: Style;
  dark: boolean;
  /** Folio headings in the sans-serif instead of the serif. */
  sansHeadings: boolean;
  /** The chosen accent as 0xRRGGBB, or -1 to follow Windows' accent colour. */
  accentRGB: number;
  /** Windows' accent colour, 0xRRGGBB. */
  systemAccent: number;
  /** Whether Mica shows behind the window (Native on Windows 11). */
  mica: boolean;
}

export const systemAccent = -1;
/** Windows' default blue, when the system's accent can't be read. */
export const defaultAccent = 0x0078d4;

// MARK: Colour maths (OKLCH), the same as the Mac's.

const lin = (x: number) => (x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4));
const gamma = (x: number) => {
  const v = Math.min(1, Math.max(0, x));
  return v <= 0.0031308 ? v * 12.92 : 1.055 * Math.pow(v, 1 / 2.4) - 0.055;
};
function oklab(r: number, g: number, b: number): [number, number, number] {
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}
function rgb(L: number, a: number, b: number): [number, number, number] {
  const l = Math.pow(L + 0.3963377774 * a + 0.2158037573 * b, 3);
  const m = Math.pow(L - 0.1055613458 * a - 0.0638541728 * b, 3);
  const s = Math.pow(L - 0.0894841775 * a - 1.291485548 * b, 3);
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
}
const channels = (value: number): [number, number, number] => [
  ((value >> 16) & 255) / 255,
  ((value >> 8) & 255) / 255,
  (value & 255) / 255,
];
const css = ([r, g, b]: [number, number, number]) =>
  "#" + [r, g, b].map((v) => Math.round(v * 255).toString(16).padStart(2, "0")).join("");
export const hex = (value: number) => css(channels(value));

/** The hue of an sRGB colour in OKLCH, in degrees. */
export function hue(value: number): number {
  const [r, g, b] = channels(value);
  const [, a, bb] = oklab(lin(r), lin(g), lin(b));
  const h = (Math.atan2(bb, a) * 180) / Math.PI;
  return h < 0 ? h + 360 : h;
}

/** An OKLCH colour, with chroma lowered until it fits in sRGB. */
export function oklch(l: number, c: number, h: number): string {
  const rad = (h * Math.PI) / 180;
  let chroma = c;
  for (let i = 0; i < 24; i++) {
    const [r, g, b] = rgb(l, chroma * Math.cos(rad), chroma * Math.sin(rad));
    if ([r, g, b].every((v) => v >= -0.0005 && v <= 1.0005)) return css([gamma(r), gamma(g), gamma(b)]);
    chroma *= 0.85;
  }
  const [r, g, b] = rgb(l, 0, 0);
  return css([gamma(r), gamma(g), gamma(b)]);
}

/**
 * A Material tone from the seed: 0 (black) to 100 (white). Tones are CIELAB lightness, turned
 * into luminance and then OKLab lightness, avoiding pure black and white, as on the Mac.
 */
export function tone(
  seedHue: number,
  t: number,
  { neutral = false, variant = false, chroma, hueShift = 0 }: { neutral?: boolean; variant?: boolean; chroma?: number; hueShift?: number } = {},
): string {
  const c = chroma ?? (neutral ? (variant ? 0.018 : 0.008) : 0.13);
  const y = t > 8 ? Math.pow((t + 16) / 116, 3) : t / 903.3;
  const l = Math.min(0.985, Math.max(0.16, Math.cbrt(y)));
  return oklch(l, c, seedHue + hueShift);
}

/** Match Appearance.swift in linear light, including very dark accents in Midnight. */
export function readableAccent(value: number, dark: boolean): string {
  const [r, g, b] = channels(value).map(lin);
  const y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  if (dark ? y >= 0.36 : y <= 0.14) return hex(value);
  const fraction = dark ? (0.36 - y) / (1 - y) : (y - 0.14) / y;
  const adjust = (c: number) => gamma(c * (1 - fraction) + (dark ? fraction : 0));
  return css([adjust(r), adjust(g), adjust(b)]);
}

/** Mix a colour towards white (amount > 0) or black (amount < 0), as Windows' accent shades do. */
export function shade(value: number, amount: number): string {
  const [r, g, b] = channels(value);
  const to = amount > 0 ? 1 : 0;
  const k = Math.abs(amount);
  return css([r + (to - r) * k, g + (to - g) * k, b + (to - b) * k]);
}

// MARK: The theme as CSS variables.

export type Variables = Record<string, string>;

const kinds = ["profile", "project", "knowledge", "journal"] as const;

export function variables(input: ThemeInput): Variables {
  const { style, dark } = input;
  const accent = input.accentRGB < 0 ? input.systemAccent : input.accentRGB;
  const seed = hue(accent);
  const t = (value: number, options?: Parameters<typeof tone>[2]) => tone(seed, value, options);
  const v: Variables = {};
  const folio = (light: number, darkValue: number) => hex(dark ? darkValue : light);

  if (style === "native") {
    // Windows 11 Fluent colours. Accent fills use the darker shade on light pages and the
    // lighter one on dark pages, as Windows does.
    v.canvas = input.mica ? "transparent" : dark ? "#202020" : "#f3f3f3";
    v.surface = dark ? "rgba(255,255,255,0.05)" : "rgba(255,255,255,0.7)";
    v["surface-solid"] = dark ? "#2b2b2b" : "#fbfbfb";
    v["surface-high"] = dark ? "rgba(255,255,255,0.0605)" : "rgba(255,255,255,0.7)";
    v.paper = dark ? "#1f1f1f" : "#ffffff";
    v.text = dark ? "#ffffff" : "rgba(0,0,0,0.894)";
    v["text-2"] = dark ? "rgba(255,255,255,0.786)" : "rgba(0,0,0,0.606)";
    v.hairline = dark ? "rgba(255,255,255,0.0837)" : "rgba(0,0,0,0.0803)";
    v["control-stroke"] = dark ? "rgba(255,255,255,0.093)" : "rgba(0,0,0,0.0578)";
    const fill = input.accentRGB < 0 ? parseInt(shade(accent, dark ? 0.45 : -0.2).slice(1), 16) : accent;
    v.primary = readableAccent(fill, dark);
    v["on-primary"] = dark ? "#000000" : "#ffffff";
    v["primary-container"] = `color-mix(in srgb, ${hex(accent)} ${dark ? 22 : 12}%, transparent)`;
    v["on-primary-container"] = v.text;
    v["secondary-container"] = dark ? "rgba(255,255,255,0.0605)" : "rgba(0,0,0,0.0373)";
    v.tertiary = dark ? "#b4a0ff" : "#8764b8";
    v.positive = dark ? "#6ccb5f" : "#0f7b0f";
    v.caution = dark ? "#fce100" : "#9d5d00";
    v.danger = dark ? "#ff99a4" : "#c42b1c";
    const native = { profile: "#e3008c", project: "#ca5010", knowledge: "#0078d4", journal: "#8764b8" };
    for (const k of kinds) v[`kind-${k}`] = dark ? shade(parseInt(native[k].slice(1), 16), 0.3) : native[k];
    v["kind-other"] = "#8a8886";
  } else if (style === "folio") {
    v.canvas = folio(0xfaf9f5, 0x1c1b18);
    v.surface = folio(0xf5f4ed, 0x252420);
    v["surface-solid"] = v.surface;
    v["surface-high"] = folio(0xefeee6, 0x2e2d28);
    v.paper = v["surface-high"];
    v.text = folio(0x141413, 0xf0eee6);
    v["text-2"] = folio(0x5e5d59, 0xa8a59c);
    v.hairline = folio(0xe5e4df, 0x3a3934);
    v["control-stroke"] = v.hairline;
    v.primary = folio(0x9b432b, 0xf1ad70);
    v["on-primary"] = folio(0xfffcf8, 0x311c14);
    v["primary-container"] = folio(0xf6e3da, 0x3d2d21);
    v["on-primary-container"] = folio(0x6b2f1b, 0xf3d0a9);
    v["secondary-container"] = folio(0xefeee6, 0x2e2d28);
    v.tertiary = folio(0x355f79, 0x98c3dd);
    v.positive = folio(0x496437, 0xb4cca2);
    v.caution = "#c4963f";
    v.danger = dark ? "#e38a73" : "#b5462a";
    const palette = { profile: folio(0xd97757, 0xdf8648), project: "#c4963f", knowledge: "#6a9bcc", journal: "#788c5d" };
    for (const k of kinds) v[`kind-${k}`] = palette[k];
    v["kind-other"] = "#8a877e";
  } else if (style === "retro") {
    v.canvas = dark ? "#15151b" : "#f7f6f2";
    v.surface = dark ? "#1d1d24" : "#fcfbf8";
    v["surface-solid"] = v.surface;
    v["surface-high"] = dark ? "#272730" : "#efeee9";
    v.paper = v.canvas;
    v.text = dark ? "#f2f0e9" : "#191919";
    v["text-2"] = dark ? "#b7b5ad" : "#605e58";
    v.hairline = dark ? "#42424b" : "#dcd9d0";
    v["control-stroke"] = v.hairline;
    v.primary = dark ? "#ffb642" : "#ad3016";
    v["on-primary"] = dark ? "#19191d" : "#fffcf4";
    v["primary-container"] = dark ? "#413319" : "#ffe9af";
    v["on-primary-container"] = dark ? "#ffe3a5" : "#452b0d";
    v["secondary-container"] = dark ? "#293049" : "#e3ebfc";
    v.tertiary = dark ? "#96b9ff" : "#244b99";
    v.positive = dark ? "#81d6b0" : "#156449";
    v.caution = dark ? "#ffb642" : "#895400";
    v.danger = dark ? "#ff9988" : "#ad3016";
    v["kind-profile"] = "#e6532d";
    v["kind-project"] = "#e99a09";
    v["kind-knowledge"] = v.tertiary;
    v["kind-journal"] = v.positive;
    v["kind-other"] = v["text-2"];
  } else {
    v.canvas = t(dark ? 6 : 98, { neutral: true });
    v.surface = t(dark ? 13 : 94, { neutral: true, chroma: 0.022 });
    v["surface-solid"] = v.surface;
    v["surface-high"] = t(dark ? 17 : 92, { neutral: true });
    v.paper = v["surface-high"];
    v.text = t(dark ? 90 : 10, { neutral: true });
    v["text-2"] = t(dark ? 80 : 30, { neutral: true, variant: true });
    v.hairline = t(dark ? 30 : 80, { neutral: true, variant: true });
    v["control-stroke"] = v.hairline;
    v.primary = t(dark ? 80 : 40);
    v["on-primary"] = t(dark ? 20 : 99, { chroma: 0.02 });
    v["primary-container"] = t(dark ? 30 : 90, { chroma: 0.07 });
    v["on-primary-container"] = t(dark ? 90 : 10, { chroma: 0.06 });
    v["secondary-container"] = t(dark ? 30 : 90, { chroma: 0.03, hueShift: 15 });
    v.tertiary = t(dark ? 80 : 40, { hueShift: 60 });
    v.positive = t(dark ? 80 : 40, { hueShift: 140 - seed });
    v.caution = t(dark ? 80 : 45, { hueShift: 70 - seed });
    v.danger = t(dark ? 80 : 40, { hueShift: 25 - seed });
    const shifts = { profile: 0, project: 60, knowledge: 180, journal: 270 };
    for (const k of kinds) v[`kind-${k}`] = t(dark ? 75 : 50, { hueShift: shifts[k] });
    v["kind-other"] = t(50, { neutral: true });
  }

  // Shape: Fluent's 4 px controls and 8 px cards; the Mac's values for Folio and Bloom.
  v["r-control"] = style === "bloom" ? "14px" : style === "folio" ? "6px" : "4px";
  v["r-card"] = style === "bloom" ? "16px" : "8px";
  v["r-container"] = style === "bloom" ? "28px" : style === "folio" ? "16px" : "8px";
  v["r-field"] = style === "bloom" ? "24px" : style === "folio" ? "8px" : "4px";
  v["r-chip"] = style === "folio" ? "4px" : "999px";

  if (style === "retro") {
    v["r-control"] = v["r-card"] = v["r-container"] = v["r-field"] = "3px";
    v["r-chip"] = "2px";
  }

  // Type.
  const segoe = '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';
  const sans = '"Plus Jakarta Sans", "Segoe UI", sans-serif';
  v["font-body"] = style === "native" ? segoe : sans;
  v["font-heading"] =
    style === "native"
      ? '"Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif'
      : style === "folio" && !input.sansHeadings
        ? '"Newsreader", Georgia, serif'
        : sans;
  v["font-mono"] =
    style === "native" ? '"Cascadia Mono", "Cascadia Code", Consolas, monospace' : '"JetBrains Mono", Consolas, monospace';
  v["heading-weight"] = style === "native" ? "600" : style === "bloom" ? "700" : input.sansHeadings ? "600" : "500";
  v["heading-tracking"] = style === "native" ? "0" : "-0.4px";
  v["heading-size-boost"] = style === "folio" && !input.sansHeadings ? "2px" : "0px";
  v["body-size"] = style === "bloom" ? "15px" : "14px";
  v["body-line"] = style === "folio" ? "1.6" : style === "bloom" ? "1.5" : "1.43";
  v["eyebrow-font"] = style === "native" ? segoe : '"JetBrains Mono", Consolas, monospace';
  v["eyebrow-weight"] = style === "native" ? "600" : "500";
  v["eyebrow-size"] = style === "native" ? "11px" : "11px";
  v["eyebrow-tracking"] = style === "folio" ? "1.2px" : style === "bloom" ? "0.6px" : "0.3px";

  // Buttons.
  v["button-height"] = style === "bloom" ? "36px" : style === "folio" ? "28px" : "32px";
  v["button-pad"] = style === "bloom" ? "16px" : "12px";
  v["button-radius"] = style === "bloom" ? "999px" : v["r-control"];
  v["button-weight"] = style === "bloom" ? "600" : style === "folio" ? "500" : "400";

  // Motion: Fluent's quick ease, Folio's ease-out 0.16 s, Bloom's lively spring.
  v.ease =
    style === "bloom"
      ? "350ms cubic-bezier(0.34, 1.4, 0.64, 1)"
      : style === "folio"
        ? "160ms cubic-bezier(0, 0, 0.58, 1)"
        : "167ms cubic-bezier(0, 0, 0, 1)";
  if (style === "retro") {
    v["font-body"] = v["font-heading"] = '"Avenir Next", ' + sans;
    v["heading-weight"] = "700";
    v["button-weight"] = "600";
    v.ease = "140ms ease-out";
  }
  return v;
}

/** The colour for a memory kind, as a CSS variable reference. */
export function kindColour(type: string): string {
  return (kinds as readonly string[]).includes(type) ? `var(--kind-${type})` : "var(--kind-other)";
}
