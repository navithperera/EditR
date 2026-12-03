import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";
// The fonts are shared with the Mac app, so they're read from macos/EditR/Fonts. (A file URL's
// path is turned into a Windows path by hand, so the config needs no Node.js type package.)
const fonts = decodeURIComponent(new URL("../macos/EditR/Fonts", import.meta.url).pathname).replace(/^\/([A-Za-z]:)/, "$1");

export default defineConfig({
  plugins: [svelte()],
  resolve: { alias: { $fonts: fonts } },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    fs: { allow: [".", fonts] },
    // The Rust side rebuilds itself; watching its build folder only trips over locked files.
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: { target: "chrome120", outDir: "dist", emptyOutDir: true },
  test: { include: ["src/**/*.test.ts"] },
});
