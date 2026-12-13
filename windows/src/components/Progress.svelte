<script lang="ts">
  import { prefs } from "../lib/prefs.svelte";
  import { segments } from "../lib/retro";
  import { MediaQuery } from "svelte/reactivity";
  import PixelActivity from "./PixelActivity.svelte";

  const forced = new MediaQuery("(forced-colors: active)");
  let { done, total, width, label }: { done: number; total: number; width: number; label: string } = $props();
</script>

{#if prefs.values.style !== "retro" || forced.current}
  <progress style:width="{width}px" aria-label={label} max={Math.max(total, 1)} value={done}></progress>
{:else if total > 0}
  <span class="bar" style:width="{width}px" role="progressbar" aria-label={label} aria-valuenow={100 * done / total}>
    {#each segments(done, total, width) as color}<span style:background={color}></span>{/each}
  </span>
{:else}
  <span role="status" aria-label={label}><PixelActivity /></span>
{/if}

<style>
  progress {
    accent-color: var(--primary);
  }
  .bar {
    display: flex;
    gap: 1px;
    height: 7px;
  }
  .bar span {
    flex: 1;
  }
</style>
