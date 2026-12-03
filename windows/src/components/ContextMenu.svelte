<script lang="ts">
  // A right-click menu at the pointer, drawn like Menu's list. Closes on a choice, Escape or a
  // click elsewhere.
  import Icon from "./Icon.svelte";
  import type { MenuItem } from "./Menu.svelte";

  let { items, x, y, label, onclose }: { items: MenuItem[]; x: number; y: number; label: string; onclose: () => void } = $props();

  let list: HTMLDivElement | undefined = $state();
  let left = $state(0);
  let top = $state(0);
  // Kept inside the window.
  $effect(() => {
    const box = list?.getBoundingClientRect();
    left = Math.max(4, Math.min(x, window.innerWidth - (box?.width ?? 200) - 4));
    top = Math.max(4, Math.min(y, window.innerHeight - (box?.height ?? 100) - 4));
    list?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  });

  function choose(item: Exclude<MenuItem, "separator">) {
    onclose();
    item.action();
  }
  function outside(event: MouseEvent) {
    if (list && !list.contains(event.target as Node)) onclose();
  }
  function key(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.stopPropagation();
      onclose();
      return;
    }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const buttons = [...(list?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    buttons[(at + (event.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length]?.focus();
  }
</script>

<svelte:window onmousedown={outside} onkeydown={key} onblur={onclose} />

<div class="list" role="menu" aria-label={label} style:left="{left}px" style:top="{top}px" bind:this={list}>
  {#each items as item, i (i)}
    {#if item === "separator"}
      <div class="separator" role="separator"></div>
    {:else}
      <button type="button" role="menuitem" class:danger={item.danger} disabled={item.disabled} onclick={() => choose(item)}>
        <span class="glyph">
          {#if item.checked}<Icon name="check" />{:else if item.icon}<Icon name={item.icon} />{/if}
        </span>
        <span>{item.label}</span>
      </button>
    {/if}
  {/each}
</div>

<style>
  .list {
    position: fixed;
    z-index: 60;
    min-width: 200px;
    max-width: 360px;
    padding: 4px;
    background: var(--surface-solid);
    border: 1px solid var(--hairline);
    border-radius: var(--r-card);
    box-shadow: 0 8px 16px rgba(0, 0, 0, 0.14);
  }
  :global([data-style="folio"]) .list,
  :global([data-style="bloom"]) .list {
    background: var(--surface-high);
  }
  button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 32px;
    padding: 0 10px;
    border: none;
    background: none;
    border-radius: var(--r-control);
    text-align: left;
    font-size: 14px;
  }
  button:not(:disabled):hover,
  button:focus-visible {
    background: var(--secondary-container);
    outline: none;
  }
  button:disabled {
    opacity: 0.45;
  }
  .glyph {
    display: inline-flex;
    width: 16px;
  }
  .danger {
    color: var(--danger);
  }
  .separator {
    height: 1px;
    margin: 4px 0;
    background: var(--hairline);
  }
</style>
