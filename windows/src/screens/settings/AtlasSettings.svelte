<script lang="ts">
  // Settings › Atlas. The atlas itself arrives in phase 3; its settings are kept from now on.
  import { prefs } from "../../lib/prefs.svelte";
  import Segmented from "../../components/Segmented.svelte";
  import Switch from "../../components/Switch.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  // The Mac's values and hints; List is new on Windows.
  const layouts = [
    { value: "Orbit", label: "Orbit", hint: "Drag to rotate · Pinch or use the zoom buttons · Click a memory to select it" },
    { value: "Canopy", label: "Canopy", hint: "Each branch grows from the memory it links to · Drag to pan · Click to select" },
    { value: "Clusters", label: "Clusters", hint: "Grouped by memory type · Drag to pan · Click a memory to select it" },
    { value: "Map", label: "Map", hint: "Your memories as categories and branches · Drag to pan · Click to rename, move or edit" },
    { value: "List", label: "List", hint: "Every memory in a list, grouped by category · Click a memory to select it" },
  ];
  const layout = $derived(layouts.find((l) => l.value === prefs.values.atlasLayout) ?? layouts[0]);
</script>

<Section footer="The Memory Atlas draws your memories as a map, grouped by category. It arrives in phase 3 of EditR for Windows.">
  <Segmented label="View" value={layout.value} options={layouts} onchange={(value) => prefs.set("atlasLayout", value)} />
  <span class="t-caption secondary">{layout.hint}</span>
</Section>

<Section>
  <Switch
    title="Show view buttons above the atlas"
    detail="Switch between Orbit, Canopy, Clusters, Map and List with one click."
    checked={prefs.values.atlasShowsLayoutPicker}
    onchange={(value) => prefs.set("atlasShowsLayoutPicker", value)}
  />
  <Switch
    title="Show folder lines"
    detail="Dotted lines join memories saved in the same folder, in Orbit and Clusters."
    checked={prefs.values.atlasFolderGuides}
    onchange={(value) => prefs.set("atlasFolderGuides", value)}
  />
</Section>

<Section footer="Orbit never spins on its own when animation effects are off in Windows' Settings › Accessibility › Visual effects.">
  <Switch
    title="Keep Orbit spinning after a drag"
    detail="Let go mid-drag and the globe carries on turning, slowing to a stop. Grab it or click a memory to stop it."
    checked={prefs.values.atlasMomentumOn}
    onchange={(value) => prefs.set("atlasMomentumOn", value)}
  />
  <div class:disabled={!prefs.values.atlasMomentumOn} title="Light stops soon after you let go; Heavy glides on for longer.">
    <Labeled title="Momentum">
      <span class="t-caption secondary">Light</span>
      <input
        type="range"
        min="0.1"
        max="1"
        step="0.05"
        aria-label="Momentum"
        disabled={!prefs.values.atlasMomentumOn}
        value={prefs.values.atlasMomentum}
        oninput={(e) => prefs.set("atlasMomentum", Number(e.currentTarget.value))}
      />
      <span class="t-caption secondary">Heavy</span>
    </Labeled>
  </div>
  <Labeled title="Orbit turns" detail="Follow the pointer, or turn the other way, like pushing a globe from behind.">
    <div class="narrow">
      <Segmented
        label="Orbit turns"
        value={prefs.values.atlasFollowsPointer}
        options={[
          { value: true, label: "With the pointer" },
          { value: false, label: "Against it" },
        ]}
        onchange={(value) => prefs.set("atlasFollowsPointer", value)}
      />
    </div>
  </Labeled>
</Section>

<style>
  input[type="range"] {
    width: 200px;
    accent-color: var(--primary);
  }
  .disabled {
    opacity: 0.5;
  }
  .narrow {
    width: 280px;
  }
</style>
