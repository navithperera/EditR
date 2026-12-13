<script lang="ts">
  // Lines of a change, numbered, with insertions in green and deletions in red.
  import type { DiffLine } from "../lib/types";

  let { lines }: { lines: DiffLine[] } = $props();
</script>

<div class="diff scroll selectable mono">
  {#each lines as line, i (i)}
    <div class="line {line.kind}">
      <span class="number">{line.old_line ?? line.new_line ?? 0}</span>
      <span class="mark">{line.kind === "insert" ? "+" : line.kind === "delete" ? "−" : " "}</span>
      <span class="text">{line.text.replace(/[\r\n]+$/, "")}</span>
    </div>
  {/each}
</div>

<style>
  .diff {
    height: 100%;
    min-height: 0;
    font-size: 12px;
    line-height: 1.5;
    border: 1px solid var(--hairline);
    border-radius: var(--r-card);
    background: var(--paper);
  }
  .mark {
    width: 1ch;
    user-select: none;
  }
  .line {
    display: flex;
    gap: 10px;
    padding: 0 6px;
    min-width: max-content;
  }
  .number {
    flex: none;
    min-width: 3ch;
    text-align: right;
    color: var(--text-2);
  }
  .text {
    white-space: pre;
  }
  .insert {
    background: color-mix(in srgb, var(--positive) 15%, transparent);
  }
  .delete {
    background: color-mix(in srgb, var(--danger) 15%, transparent);
  }
</style>
