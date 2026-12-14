<script lang="ts">
  // Solo's model and effort, in a chip under the message box as in Claude Code. Clicking it opens
  // the effort slider: each stop is a model with its own effort, lowest first, from Settings ›
  // Chats. The words under it name the stops by effort (Min · Low · Med · High · Max), and the
  // next message goes to the stop the slider settles on, which picks up the conversation so far.
  import { chats, type SoloView } from "../../lib/chats.svelte";
  import { brain } from "../../lib/brain.svelte";
  import Button from "../Button.svelte";
  import Icon from "../Icon.svelte";

  let { solo, disabled = false }: { solo: SoloView; disabled?: boolean } = $props();
  let open = $state(false);
  let moving = $state<number | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const level = $derived(moving ?? solo.level ?? solo.start);
  const stop = $derived(solo.stops[Math.min(level, solo.stops.length - 1)]);
  const label = $derived(stop ? stop.name + (stop.effort ? " · " + stop.effort : "") : "No AI");

  // The new model joins once the slider settles, so dragging across stops starts nothing.
  function slide(value: number) {
    moving = value;
    clearTimeout(timer);
    timer = setTimeout(() => {
      void chats.act("level", { level: value }).finally(() => (moving = null));
    }, 450);
  }
  function close(event: KeyboardEvent) {
    if (event.key === "Escape") open = false;
  }
</script>

<div class="solo">
  <button type="button" class="chip t-caption" aria-expanded={open} aria-haspopup="dialog" disabled={disabled || !solo.stops.length}
    title="The model answering in Solo, and its effort. Click for the effort slider." onclick={() => (open = !open)}>
    <span class="name">{label}</span><Icon name="chevronDown" size={10} />
  </button>
  {#if open}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="card pop" role="dialog" aria-label="Effort" tabindex="-1" onkeydown={close}>
      <div class="head">
        <strong>{stop?.name ?? "No AI"}</strong>
        <span class="secondary t-caption">{stop?.effort ? stop.effort + " effort" : "its usual effort"}</span>
      </div>
      {#if solo.stops.length > 1}
        <input type="range" min="0" max={solo.stops.length - 1} step="1" value={level}
          aria-label="Effort" aria-valuetext={stop ? `${stop.word}: ${label}` : ""} oninput={(e) => slide(e.currentTarget.valueAsNumber)} />
        <div class="words t-caption secondary" aria-hidden="true">
          {#each solo.stops as s, i (i)}<span class:on={i === level}>{s.word}</span>{/each}
        </div>
      {/if}
      <div class="row">
        <Button disabled={level === solo.start} onclick={() => slide(solo.start)}>Back to Usual</Button>
        <Button onclick={() => { open = false; brain.openSettings("ais"); }}>Stops…</Button>
      </div>
    </div>
  {/if}
</div>

<style>
  .solo { position: relative; }
  .chip { display: inline-flex; align-items: center; justify-content: center; gap: 4px; max-width: 220px; height: var(--composer-row, 30px); padding: 0 10px; border-radius: 999px; border: 1px solid var(--hairline, #8884); background: transparent; color: inherit; }
  .chip:hover:not(:disabled) { background: var(--surface-high, #8882); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pop { position: absolute; bottom: calc(100% + 6px); right: 0; z-index: 20; width: 280px; padding: 12px; display: grid; gap: 8px; }
  .head { display: grid; gap: 2px; }
  input[type="range"] { width: 100%; }
  .words { display: flex; justify-content: space-between; }
  .words .on { color: var(--text, inherit); font-weight: 600; }
  .row { display: flex; gap: 8px; justify-content: flex-end; }
</style>
