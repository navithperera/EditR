<script lang="ts">
  // A count with − before it and + after it, such as how many of an AI take part, as the Mac's
  // CountControl.
  import Icon from "../Icon.svelte";

  let { title, value, min, max, onchange }: { title: string; value: number; min: number; max: number; onchange: (value: number) => void } =
    $props();
</script>

<span class="count" role="group" aria-label={title}>
  <button type="button" aria-label="Fewer {title}" title="Fewer {title}" disabled={value <= min} onclick={() => onchange(Math.max(min, value - 1))}
    ><Icon name="subtractCircle" /></button
  >
  <span class="value" aria-live="polite">{value}</span>
  <button type="button" aria-label="More {title}" title="More {title}" disabled={value >= max} onclick={() => onchange(Math.min(max, value + 1))}
    ><Icon name="addCircle" /></button
  >
</span>

<style>
  .count {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .value {
    min-width: 16px;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  button {
    display: inline-flex;
    padding: 2px;
    border: none;
    background: none;
    color: var(--primary);
    border-radius: 999px;
  }
  button:disabled {
    color: var(--text-2);
    opacity: 0.5;
  }
  button:not(:disabled):hover {
    background: var(--secondary-container);
  }
</style>
