import { fontData } from "./bridge";

export const fontKeys = {
  native: "nativeInterfaceFont",
  retro: "retroInterfaceFont",
  folio: "folioInterfaceFont",
  bloom: "bloomInterfaceFont",
} as const;

// Avoid collisions with installed fonts that share the same family name.
export function fontFamily(key: string): string {
  if (!key || /[\x00-\x1f\x7f]/.test(key)) return "";
  if (key.startsWith("file:")) {
    return /^file:[a-f0-9]{64}\.(ttf|otf)$/.test(key) ? "EditR-" + key.slice(5, 69) : "";
  }
  return '"' + key.replace(/["\\]/g, "\\$&") + '"';
}

const loaded = new Map<string, Promise<void>>();

export async function loadFont(key: string) {
  const family = fontFamily(key);
  if (!family) throw new Error("Choose another font.");
  if (key.startsWith("file:")) {
    if (!loaded.has(key)) {
      const loading = fontData(key).then(async (bytes) => {
        const face = await new FontFace(family, bytes).load();
        document.fonts.add(face);
      });
      loaded.set(key, loading);
    }
    try {
      await loaded.get(key);
    } catch {
      loaded.delete(key);
      throw new Error("EditR couldn’t load this font. Add it again or choose another font.");
    }
  }
  return family;
}
