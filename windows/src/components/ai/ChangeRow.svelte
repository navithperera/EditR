<script lang="ts">
  // One proposed change, as the Mac's ReorganizeChangeRow: its kind and path, opening to a line
  // diff with insertions in green and deletions in red.
  import { changeKind, diffLines, type Change } from "../../lib/reorganize";
  import Icon from "../Icon.svelte";

  let { change }: { change: Change } = $props();
  let open = $state(true);
  const kind = $derived(changeKind(change));
  const lines = $derived(open ? diffLines(change) : []);
</script>

<div class="change">
  <button type="button" class="head" aria-expanded={open} onclick={() => (open = !open)}>
    <span class="chevron" class:open><Icon name="chevronDown" size={14} /></span>
    <span class="kind t-caption {kind.toLowerCase()}">{kind}</span>
    <span class="mono t-callout path">{change.path}</span>
  </button>
  {#if open}
    <div class="lines mono selectable">
      {#each lines as line, i (i)}
        <div class="line" class:added={line.kind === "+"} class:removed={line.kind === "-"} class:same={line.kind === " "}>{line.text || " "}</div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .change {
    flex: 1;
    min-width: 0;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 2px 0;
    border: none;
    background: none;
    text-align: left;
    color: var(--text);
  }
  .chevron {
    display: inline-flex;
    transform: rotate(-90deg);
    transition: transform var(--ease);
    color: var(--text-2);
  }
  .chevron.open {
    transform: none;
  }
  .kind {
    padding: 2px 6px;
    border-radius: 999px;
    font-weight: 600;
  }
  .new {
    color: var(--positive);
    background: color-mix(in srgb, var(--positive) 18%, transparent);
  }
  .deleted {
    color: var(--danger);
    background: color-mix(in srgb, var(--danger) 18%, transparent);
  }
  .changed {
    color: var(--primary);
    background: color-mix(in srgb, var(--primary) 18%, transparent);
  }
  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lines {
    margin: 6px 0 0 22px;
    padding: 6px 0;
    font-size: 12px;
    line-height: 1.45;
    overflow-x: auto;
  }
  .line {
    padding: 0 6px;
    white-space: pre;
    min-width: max-content;
  }
  .added {
    background: color-mix(in srgb, var(--positive) 15%, transparent);
  }
  .removed {
    background: color-mix(in srgb, var(--danger) 15%, transparent);
  }
  .same {
    color: var(--text-2);
  }
</style>
