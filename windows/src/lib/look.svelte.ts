// Applies the chosen look to a window: the theme's CSS variables on <html>, the data-style
// attribute that per-style CSS keys on, and Mica and the title-bar theme on the Rust side.
import { system, windowStyle } from "./bridge";
import { fontKeys, loadFont } from "./fonts";
import { prefs, accentKey } from "./prefs.svelte";
import { defaultAccent, variables } from "./theme";

class Look {
  /** Windows' accent colour and whether Mica is available, read once at start. */
  accent = $state(defaultAccent);
  mica = $state(false);
  /** Whether Windows is in dark mode, kept current. */
  systemDark = $state(false);

  get dark() {
    const a = prefs.values.appearance;
    return a === "Midnight" || (a === "System" && this.systemDark);
  }

  async start() {
    const media = matchMedia("(prefers-color-scheme: dark)");
    this.systemDark = media.matches;
    media.addEventListener("change", (e) => (this.systemDark = e.matches));
    try {
      const info = await system();
      if (info.accent !== null) this.accent = info.accent;
      this.mica = info.mica;
    } catch {
      // Outside Tauri (unit tests, a plain browser): the defaults stand.
    }
    // Windows has no accent-changed event the web view hears; checking on focus is enough.
    addEventListener("focus", async () => {
      try {
        const info = await system();
        if (info.accent !== null && info.accent !== this.accent) this.accent = info.accent;
      } catch {
        /* ignore */
      }
    });
  }

  /** Keep <html> and the window in step with the settings. Call inside a component. */
  apply(transparent: boolean) {
    $effect(() => {
      const style = prefs.values.style;
      const vars = variables({
        style,
        dark: this.dark,
        sansHeadings: prefs.values.folioSansHeadings,
        accentRGB: prefs.values[accentKey(style)],
        systemAccent: this.accent,
        mica: transparent && this.mica && style === "native",
      });
      const root = document.documentElement;
      for (const [key, value] of Object.entries(vars)) root.style.setProperty(`--${key}`, value);
      root.dataset.style = style;
      root.style.colorScheme = this.dark ? "dark" : "light";
      const key = prefs.values[fontKeys[style]];
      if (!key) return;

      // A slow import from the previous style must never take over the current one.
      let current = true;
      void loadFont(key).then((family) => {
        if (!current) return;
        for (const token of ["font-body", "font-heading"]) {
          root.style.setProperty("--" + token, family + ", " + vars[token]);
        }
      }).catch(() => {
        // The style’s own fonts are already in place if its private copy went missing.
      });
      return () => { current = false; };
    });
    // A chosen Daylight or Midnight is set on the window; System leaves the window to follow
    // Windows, because the page reads the system's mode from the window. (Forcing the window's
    // theme would make prefers-color-scheme report what was forced, not what Windows uses.)
    let showingMica = false;
    $effect(() => {
      const native = prefs.values.style === "native" && this.mica;
      const appearance = prefs.values.appearance;
      const apply = () => {
        showingMica = native;
        void windowStyle(native, appearance === "System" ? null : appearance === "Midnight").catch(() => {});
      };
      if (!native && showingMica) {
        // Let WebView2 paint the opaque canvas before Windows removes the backdrop.
        let frame = requestAnimationFrame(() => {
          frame = requestAnimationFrame(apply);
        });
        return () => cancelAnimationFrame(frame);
      }
      apply();
    });
  }
}

export const look = new Look();
