<script lang="ts">
  // A red badge beside an AI in chats and Set Up AIs, for its dismissed requests. Clicking it
  // shows them, with Allow, Deny and Dismiss, as the Mac's PermissionBadge.
  import { permissions } from "../../lib/permissions.svelte";
  import Icon from "../Icon.svelte";
  import PermissionCard from "./PermissionCard.svelte";

  /** The AI's name as shown; unset counts every dismissed request. */
  let { name }: { name?: string } = $props();
  let open = $state(false);
  let root: HTMLSpanElement | undefined = $state();
  const waiting = $derived(permissions.setAside(name));
  $effect(() => {
    if (!waiting.length) open = false;
  });
  // Placed under the badge, kept inside the window.
  let at = $state({ left: 0, top: 0 });
  function toggle() {
    open = !open;
    const box = root?.getBoundingClientRect();
    if (box) at = { left: Math.max(8, Math.min(box.left, window.innerWidth - 428)), top: box.bottom + 6 };
  }
  function outside(event: MouseEvent) {
    if (open && root && !root.contains(event.target as Node)) open = false;
  }
</script>

<svelte:window onmousedown={outside} onkeydown={(e) => open && e.key === "Escape" && (open = false)} />

{#if waiting.length}
  <span class="badge-root" bind:this={root}>
    <button
      type="button"
      class="badge"
      aria-label="{waiting.length} permission requests waiting"
      aria-expanded={open}
      title="{waiting.length} permission {waiting.length === 1 ? 'request' : 'requests'} waiting. Click to answer."
      onclick={toggle}><Icon name="hand" size={10} />{waiting.length}</button
    >
    {#if open}
      <div class="popover scroll" style:left="{at.left}px" style:top="{at.top}px" style:max-height="min(520px, calc(100vh - {at.top + 8}px))">
        {#each waiting as request (request.id)}
          <PermissionCard {request} compact setAside />
        {/each}
      </div>
    {/if}
  </span>
{/if}

<style>
  .badge-root {
    position: relative;
    display: inline-flex;
  }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 1px 6px;
    border: none;
    border-radius: 999px;
    background: #d13438;
    color: #fff;
    font-size: 11px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .popover {
    position: fixed;
    z-index: 45;
    width: 420px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    background: var(--surface-solid);
    border: 1px solid var(--hairline);
    border-radius: var(--r-card);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.16);
  }
</style>
