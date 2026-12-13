<script lang="ts">
  import { devicePixelRatio } from "svelte/reactivity/window";
  import { look } from "../lib/look.svelte";
  import { reader, spectrum } from "../lib/retro";

  let { unit = 2 }: { unit?: number } = $props();
  const scale = $derived(devicePixelRatio.current ?? 1);
  const cell = $derived(Math.round(unit * scale) / scale);
  const palette: Record<string, string> = $derived({
    b: "#315db8", c: "#62c9cf", k: look.dark ? "#8fa6da" : "#22223a", w: "#fffae5",
    y: spectrum[0], o: spectrum[2], r: spectrum[4],
  });
</script>

<svg width={21 * cell} height={18 * cell} viewBox="0 0 21 18" shape-rendering="crispEdges" aria-hidden="true">
  {#each reader as row, y}
    {#each row as key, x}
      {#if key !== " "}<rect {x} {y} width="1" height="1" fill={palette[key]} />{/if}
    {/each}
  {/each}
</svg>
