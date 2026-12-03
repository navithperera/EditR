<script lang="ts">
  // The tray panel's small atlas, with its own view picker: a port of MiniAtlas in
  // macos/EditR/Views/Preferences.swift. Clicking a memory opens it in the main window.
  import { brain } from "../../lib/brain.svelte";
  import { arrange, layoutOf, layouts } from "../../lib/atlas/geometry";
  import { prefs } from "../../lib/prefs.svelte";
  import Segmented from "../Segmented.svelte";
  import AtlasPlot from "./AtlasPlot.svelte";
  import MemoryMap from "./MemoryMap.svelte";

  let { open }: { open: (path: string) => void } = $props();
  let zoom = $state(1);

  // The Mac's four views; the List view is for the main window.
  const options = layouts.filter((l) => l.value !== "List").map((l) => ({ value: l.value, label: l.label, title: l.hint }));
  const layout = $derived.by(() => {
    const chosen = layoutOf(prefs.values.menuAtlasLayout);
    return chosen === "List" ? "Orbit" : chosen;
  });
  const notes = $derived([...brain.notes].sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0)));
  const graph = $derived(arrange(notes, brain.atlasLinks, layout === "Map" ? "Orbit" : layout, brain.atlasSections));
</script>

<div class="stack">
  <Segmented label="Atlas view" value={layout} {options} onchange={(value) => prefs.set("menuAtlasLayout", value)} />
  <div class="plot">
    {#if !brain.notes.length}
      <div class="empty">No memories yet</div>
    {:else if layout === "Map"}
      <MemoryMap compact bind:zoom openSection={(path) => open(path)} />
    {:else}
      {#key layout}
        <AtlasPlot
          {notes}
          {graph}
          folderGuides={false}
          selection={null}
          select={(path) => path && open(path)}
          openSection={(path) => open(path)}
          bind:zoom
          label="Mini Memory Atlas"
        />
      {/key}
    {/if}
  </div>
  <span class="t-caption secondary">Click a memory to open it.</span>
</div>

<style>
  .plot {
    position: relative;
    height: 280px;
    border-radius: var(--r-card);
    background: color-mix(in srgb, var(--text) 5%, transparent);
    overflow: hidden;
  }
</style>
