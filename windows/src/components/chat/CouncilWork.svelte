<script lang="ts">
  // How the council reached one of its answers: who led, how long it took, and every step, folded
  // away until asked for. Also each step's row, which the working card reuses.
  import { councilSummary, type CouncilEvent, type Outcome } from "../../lib/chat";
  import Icon from "../Icon.svelte";

  let { outcome = null, events = [] }: { outcome?: Outcome | null; events?: CouncilEvent[] } = $props();
  let open = $state(false);
  let expanded = $state<Record<number, boolean>>({});
  const steps = $derived(outcome ? outcome.events : events);
</script>

{#snippet rows(list: CouncilEvent[])}
  {#each list as event, i (i)}
    <div class="event t-caption">
      <span class="who">
        {#if event.role === "leader"}<span class="crown"><Icon name="crown" size={12} /></span>{/if}
        <strong>{event.role === "system" ? "Council" : event.speaker}</strong>
        <span class="secondary">round {event.round}</span>
      </span>
      <button
        type="button"
        class="text selectable"
        class:clamped={!expanded[i]}
        class:secondary={event.role === "system"}
        onclick={() => (expanded[i] = !expanded[i])}>{event.text}</button
      >
    </div>
  {/each}
{/snippet}

{#if outcome}
  <div class="work">
    <span class="t-caption secondary">{councilSummary(outcome)}</span>
    <button type="button" class="disclosure t-caption" aria-expanded={open} onclick={() => (open = !open)}>
      <span class="chevron" class:open><Icon name="chevronDown" size={12} /></span>
      How the council worked
    </button>
    {#if open}<div class="events">{@render rows(steps)}</div>{/if}
  </div>
{:else}
  <div class="events">{@render rows(steps)}</div>
{/if}

<style>
  .work {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    padding-left: 36px;
  }
  .disclosure {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0;
    border: none;
    background: none;
    color: var(--text);
  }
  .chevron {
    display: inline-flex;
    rotate: -90deg;
    transition: rotate var(--ease);
  }
  .chevron.open {
    rotate: 0deg;
  }
  .events {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-top: 6px;
  }
  .event {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .who {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .crown {
    display: inline-flex;
    color: #e6b800;
  }
  .text {
    padding: 0;
    border: none;
    background: none;
    text-align: left;
    white-space: pre-wrap;
    color: inherit;
    font: inherit;
    cursor: auto;
  }
  .text.secondary {
    color: var(--text-2);
  }
  .clamped {
    display: -webkit-box;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
</style>
