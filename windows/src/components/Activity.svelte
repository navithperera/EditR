<script lang="ts">
  import { prefs } from "../lib/prefs.svelte";
  import PixelActivity from "./PixelActivity.svelte";
  import ThinkingMark from "./ThinkingMark.svelte";

  let { size = 16 }: { size?: number } = $props();
</script>

{#if prefs.values.style === "retro"}
  <PixelActivity />
{:else if prefs.values.style === "folio" || prefs.values.style === "bloom"}
  <!-- Work with no measure of progress shows the style's thinking mark, as on the Mac 0.6.8. -->
  <ThinkingMark compact />
{:else}
  <span class="spinner" style:width="{size}px" style:height="{size}px" aria-hidden="true"></span>
{/if}

<style>
  .spinner {
    display: inline-block;
    border-radius: 999px;
    border: 2px solid var(--secondary-container);
    border-top-color: var(--primary);
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .spinner {
      animation: none;
    }
  }
</style>
