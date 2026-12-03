// Colours and fonts for the atlas canvases, read from the theme's CSS variables. A canvas can't
// fade a CSS variable, so each colour is resolved once to RGB (whatever form the theme wrote it
// in: hex, oklch or color-mix) and faded with rgba().
export type RGB = [number, number, number];

export interface Paint {
  accent: RGB;
  text: RGB;
  secondary: RGB;
  surface: RGB;
  kinds: Record<string, RGB>;
  other: RGB;
  font: string;
  dark: boolean;
}

const probe = typeof document === "undefined" ? null : document.createElement("canvas").getContext("2d", { willReadFrequently: true });

/** Any CSS colour as RGB, by painting one pixel with it, over `under` when it's see-through. */
export function rgbOf(color: string, under?: string): RGB {
  if (!probe) return [128, 128, 128];
  probe.clearRect(0, 0, 1, 1);
  if (under) {
    probe.fillStyle = under;
    probe.fillRect(0, 0, 1, 1);
  }
  probe.fillStyle = "#000";
  probe.fillStyle = color;
  probe.fillRect(0, 0, 1, 1);
  const [r, g, b] = probe.getImageData(0, 0, 1, 1).data;
  return [r, g, b];
}

export const rgba = ([r, g, b]: RGB, alpha = 1) => `rgba(${r}, ${g}, ${b}, ${Math.max(0, Math.min(1, alpha))})`;

/** The current theme's colours, as the element sees them. */
export function readPaint(element: Element, dark: boolean): Paint {
  const style = getComputedStyle(element);
  const v = (name: string, fallback: string) => style.getPropertyValue(name).trim() || fallback;
  // Native's colours are layers over Mica, so they're resolved over Windows' base colour.
  const base = rgbOf(v("--canvas", dark ? "#202020" : "#f3f3f3"), dark ? "#202020" : "#f3f3f3");
  const ground = `rgb(${base.join(", ")})`;
  const kinds: Record<string, RGB> = {};
  for (const k of ["profile", "project", "knowledge", "journal"]) kinds[k] = rgbOf(v(`--kind-${k}`, "#888"), ground);
  return {
    accent: rgbOf(v("--primary", "#0078d4"), ground),
    text: rgbOf(v("--text", dark ? "#fff" : "#000"), ground),
    secondary: rgbOf(v("--text-2", "#666"), ground),
    surface: rgbOf(v("--surface", dark ? "#2b2b2b" : "#fff"), ground),
    kinds,
    other: rgbOf(v("--kind-other", "#8a8886"), ground),
    font: v("--font-body", "'Segoe UI Variable', 'Segoe UI', sans-serif"),
    dark,
  };
}

export const kindRGB = (paint: Paint, kind: string) => paint.kinds[kind] ?? paint.other;

/** A canvas sized for the screen's pixel density; returns the 2D context in CSS pixels. */
export function fit(canvas: HTMLCanvasElement, width: number, height: number): CanvasRenderingContext2D | null {
  const ratio = window.devicePixelRatio || 1;
  const w = Math.max(1, Math.round(width * ratio));
  const h = Math.max(1, Math.round(height * ratio));
  if (canvas.width !== w) canvas.width = w;
  if (canvas.height !== h) canvas.height = h;
  const ctx = canvas.getContext("2d");
  ctx?.setTransform(ratio, 0, 0, ratio, 0, 0);
  ctx?.clearRect(0, 0, width, height);
  return ctx;
}

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}
export const intersects = (a: Box, b: Box) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
export const contains = (outer: Box, inner: Box) =>
  inner.x >= outer.x && inner.y >= outer.y && inner.x + inner.w <= outer.x + outer.w && inner.y + inner.h <= outer.y + outer.h;

/** A rounded rectangle path. */
export function rounded(ctx: CanvasRenderingContext2D, b: Box, r: number) {
  ctx.beginPath();
  ctx.roundRect(b.x, b.y, b.w, b.h, Math.min(r, b.h / 2, b.w / 2));
}

/** The pointer's speed over its last moments, in pixels a second, for Orbit's momentum. */
export class Velocity {
  private samples: { t: number; x: number; y: number }[] = [];
  add(t: number, x: number, y: number) {
    this.samples.push({ t, x, y });
    while (this.samples.length > 2 && t - this.samples[0].t > 100) this.samples.shift();
  }
  get(now: number): [number, number] {
    const recent = this.samples.filter((s) => now - s.t <= 100);
    if (recent.length < 2) return [0, 0];
    const a = recent[0];
    const b = recent[recent.length - 1];
    const dt = (b.t - a.t) / 1000;
    return dt > 0 ? [(b.x - a.x) / dt, (b.y - a.y) / dt] : [0, 0];
  }
  clear() {
    this.samples = [];
  }
}
