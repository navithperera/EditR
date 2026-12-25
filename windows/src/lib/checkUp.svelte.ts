// Check Up: every check that would explain a problem in one line, run together. The engine checks
// the memory folder, index, history and disks (`editr-engine doctor`); the app checks the MCP
// helper, the AI apps and their connections, and LM Studio.
import { invoke } from "@tauri-apps/api/core";
import { brain } from "./brain.svelte";
import { engine, enginePath, message } from "./bridge";
import { appCheck, diagnostics, helperCheck, studioCheck, type Check } from "./checkUp";
import { apps, connections } from "./connections.svelte";
import { studio } from "./studio.svelte";

class CheckUp {
  rows = $state<Check[]>([]);
  running = $state(false);
  #finished = new Date();

  async run() {
    if (this.running) return;
    this.running = true;
    const [folder, helper] = await Promise.all([
      engine<{ checks: Check[] }>(["doctor", ...brain.guardArgs]).then(
        (result) => result.checks,
        (error): Check[] => [{ id: "engine", status: "fail", title: "Memory folder", detail: message(error) }],
      ),
      Promise.all([invoke<boolean>("checkup_helper").catch(() => false), enginePath().catch(() => "its folder")]),
      connections.refresh(),
      studio.refresh(),
    ]);
    const found = apps.map((app) =>
      appCheck({
        key: app.key,
        name: app.name,
        error: connections.state(app.key)?.error,
        stale: connections.stale(app.key),
        connected: connections.connected(app.key),
        found: connections.found.includes(app.key),
        path: connections.paths[app.key],
      }),
    );
    this.rows = [...folder, helperCheck(...helper), ...found, studio.data ? studioCheck(studio.data) : null].filter((row) => row !== null);
    this.#finished = new Date();
    this.running = false;
  }

  async copy() {
    const { text, home } = await invoke<{ text: string; home: string }>("checkup_about");
    await brain.copy(diagnostics(text, this.#finished, this.rows, brain.vault?.path ?? "", home));
  }
}

export const checkUp = new CheckUp();
