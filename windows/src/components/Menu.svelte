<script lang="ts" module>
  import type { IconName } from "../lib/icons";
  export type MenuItem =
    | {
        label: string;
        icon?: IconName;
        action: () => void;
        danger?: boolean;
        disabled?: boolean;
        checked?: boolean;
        /** A keyboard shortcut shown at the right, as Windows menus do. */
        shortcut?: string;
      }
    | "separator";
</script>

<script lang="ts">
  // A drop-down menu: Windows 11's MenuFlyout in Native, a raised list in Folio and Bloom.
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    items,
    label,
    title,
    align = "left",
    trigger,
    triggerClass = "",
  }: {
    items: MenuItem[];
    label: string;
    title?: string;
    align?: "left" | "right";
    trigger: Snippet;
    triggerClass?: string;
  } = $props();

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  let list: HTMLDivElement | undefined = $state();

  function choose(item: Exclude<MenuItem, "separator">) {
    open = false;
    item.action();
  }
  function outside(event: MouseEvent) {
    if (open && root && !root.contains(event.target as Node)) open = false;
  }
  function key(event: KeyboardEvent) {
    if (!open) return;
    if (event.key === "Escape") {
      event.stopPropagation();
      open = false;
      return;
    }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const buttons = [...(list?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    const next = buttons[(at + (event.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length];
    next?.focus();
  }
  $effect(() => {
    if (open) list?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  });
</script>

<svelte:window onmousedown={outside} onkeydown={key} />

<div class="menu" bind:this={root}>
  <button
    type="button"
    class="trigger {triggerClass}"
    aria-haspopup="menu"
    aria-expanded={open}
    aria-label={label}
    {title}
    onclick={() => (open = !open)}>{@render trigger()}</button
  >
  {#if open}
    <div class="list" class:right={align === "right"} role="menu" aria-label={label} bind:this={list}>
      {#each items as item, i (i)}
        {#if item === "separator"}
          <div class="separator" role="separator"></div>
        {:else}
          <button type="button" role="menuitem" class:danger={item.danger} disabled={item.disabled} onclick={() => choose(item)}>
            <span class="glyph">
              {#if item.checked}<Icon name="check" />{:else if item.icon}<Icon name={item.icon} />{/if}
            </span>
            <span>{item.label}</span>
            {#if item.shortcut}<span class="shortcut">{item.shortcut}</span>{/if}
          </button>
        {/if}
      {/each}
    </div>
  {/if}
</div>

<style>
  .menu {
    position: relative;
    display: inline-flex;
  }
  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: none;
    border: none;
    padding: 4px 6px;
    border-radius: var(--r-control);
  }
  .trigger:hover {
    background: var(--secondary-container);
  }
  .list {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    z-index: 40;
    min-width: 200px;
    max-width: 360px;
    padding: 4px;
    background: var(--surface-solid);
    border: 1px solid var(--hairline);
    border-radius: var(--r-card);
    box-shadow: 0 8px 16px rgba(0, 0, 0, 0.14);
    animation: drop var(--ease);
  }
  :global([data-style="folio"]) .list,
  :global([data-style="bloom"]) .list {
    background: var(--surface-high);
  }
  .right {
    left: auto;
    right: 0;
  }
  .list button {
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
  .list button:not(:disabled):hover,
  .list button:focus-visible {
    background: var(--secondary-container);
    outline: none;
  }
  .list button:disabled {
    opacity: 0.45;
  }
  .glyph {
    display: inline-flex;
    width: 16px;
  }
  .shortcut {
    margin-left: auto;
    padding-left: 24px;
    font-size: 12px;
    color: var(--text-2);
  }
  .danger {
    color: var(--danger);
  }
  .separator {
    height: 1px;
    margin: 4px 0;
    background: var(--hairline);
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
</style>
