<script lang="ts">
  // Shown after choosing a memory folder: connect the AI apps on this PC, or set up later in
  // Settings › Connected AIs, as the Mac's ConnectAIsSetup (0.6.8). Shown again when EditR has
  // moved and an app still runs the old copy.
  import { apps, connections } from "../../lib/connections.svelte";
  import { prefs } from "../../lib/prefs.svelte";
  import Activity from "../Activity.svelte";
  import Button from "../Button.svelte";
  import Dialog from "../Dialog.svelte";
  import ConnectionRow from "./ConnectionRow.svelte";

  let { onclose }: { onclose: () => void } = $props();
  const shown = $derived(apps.filter((a) => connections.found.includes(a.key)));
  const missing = $derived(apps.filter((a) => !connections.found.includes(a.key)));
  const moved = $derived(shown.some((a) => connections.stale(a.key)));
  $effect(() => {
    if (!connections.loaded) void connections.refresh();
  });
  function finish() {
    prefs.set("connectAIsSeen", true);
    onclose();
  }
</script>

<Dialog label={moved ? "Reconnect your AI apps" : "Connect your AI apps"} onclose={finish} width={520}>
  <h2 class="t-title3">{moved ? "Reconnect your AI apps" : "Connect your AI apps"}</h2>
  <p class="secondary">
    {moved
      ? "EditR has moved, so some apps still look for it in the old place. Reconnect them to keep using your memories."
      : "Connected apps can read your memories and suggest changes, following the rules in Settings › Connected AIs. EditR adds itself to each app's settings and keeps a copy of the file as it was."}
  </p>
  {#if !connections.loaded}
    <p class="row secondary"><Activity /> Looking for AI apps…</p>
  {:else if !shown.length}
    <p class="secondary">No AI apps EditR can connect were found. Install Claude Code, Claude Desktop, Codex or Antigravity, then connect it in Settings › Connected AIs.</p>
  {:else}
    <div class="card list">
      {#each shown as app (app.key)}<ConnectionRow {app} offersHook />{/each}
    </div>
    {#if missing.length}<p class="t-caption secondary">Not found on this PC: {missing.map((a) => a.name).join(", ")}.</p>{/if}
  {/if}
  <p class="t-caption secondary">You can connect, disconnect or copy a setup code any time in Settings › Connected AIs.</p>
  {#snippet footer()}
    <Button kind="primary" onclick={finish}>Done</Button>
    <Button onclick={finish}>Set Up Later</Button>
  {/snippet}
</Dialog>

<style>
  .list {
    display: grid;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
</style>
