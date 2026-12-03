<script lang="ts">
  // A setting's title and explanation on the left, its control on the right.
  import type { Snippet } from "svelte";

  let { title, detail, children }: { title: string; detail?: string; children: Snippet } = $props();
</script>

<div class="labeled">
  <span class="text">
    <span>{title}</span>
    {#if detail}<span class="t-caption secondary">{detail}</span>{/if}
  </span>
  <span class="control">{@render children()}</span>
</div>

<style>
  .labeled {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .control {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
  }
</style>
