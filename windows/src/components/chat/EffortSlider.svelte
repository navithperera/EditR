<script lang="ts">
  // The council's effort: one slider from Quick to Thorough, as on the Mac. Each band clicks into
  // place with a pop and its icon bounces; reaching Thorough sets off a burst of sparks and a light
  // that keeps sweeping the bar while it stays at full effort. Native draws a white knob, Folio an
  // ink dot, Bloom Material's slim handle that narrows while held. (No haptic tap: Windows has no
  // API for one.)
  import { untrack } from "svelte";
  import { band, budgetSummary, detents, levelName, type Budget } from "../../lib/chat";
  import type { IconName } from "../../lib/icons";
  import Icon from "../Icon.svelte";

  let { budget, onchange }: { budget: Budget; onchange: (budget: Budget) => void } = $props();

  let level = $state(0.4);
  let dragging = $state(false);
  let popped = $state<number | null>(null);
  let burst = $state(0);
  let bounce = $state(0);
  let track: HTMLDivElement | undefined = $state();
  $effect(() => {
    if (!dragging) level = budget.level;
  });

  const simple = $derived(budget.mode === "simple");
  const maxed = $derived(simple && level >= 0.9);
  const shown = $derived({ ...budget, mode: "simple" as const, level });
  const icon: IconName = $derived(
    !simple ? "options" : level < 0.2 ? "quick" : level < 0.45 ? "boltFill" : level < 0.7 ? "balanced" : level < 0.9 ? "deep" : "sparkles",
  );
  const modeTitles = { simple: "Effort", rounds: "Rounds", time: "Time", usage: "Usage" };

  let lastBand = untrack(() => band(budget.level));
  function set(next: number, commit: boolean) {
    level = Math.min(1, Math.max(0, next));
    const now = band(level);
    if (now !== lastBand) {
      const index = Math.max(now, lastBand) - 1;
      if (index >= 0) {
        popped = index;
        setTimeout(() => popped === index && (popped = null), 180);
      }
      if (now === detents.length && lastBand < now) burst++;
      bounce++;
      lastBand = now;
    }
    if (commit) onchange({ ...budget, mode: "simple", level });
  }
  function at(event: PointerEvent) {
    const box = track!.getBoundingClientRect();
    return (event.clientX - box.left) / Math.max(box.width, 1);
  }
  function down(event: PointerEvent) {
    track!.setPointerCapture(event.pointerId);
    dragging = true;
    set(at(event), false);
  }
  function move(event: PointerEvent) {
    if (dragging) set(at(event), false);
  }
  function up() {
    if (!dragging) return;
    dragging = false;
    set(level, true);
  }
  function key(event: KeyboardEvent) {
    const step = event.key === "ArrowRight" || event.key === "ArrowUp" ? 0.1 : event.key === "ArrowLeft" || event.key === "ArrowDown" ? -0.1 : 0;
    if (!step) return;
    event.preventDefault();
    set(level + step, true);
  }
</script>

<div class="effort" title="How much effort the council may spend: more rounds, time and usage give better answers">
  <div class="top">
    {#key bounce}<span class="glyph"><Icon name={icon} size={16} /></span>{/key}
    <span class="name">{simple ? levelName(level) : `Custom: ${modeTitles[budget.mode]}`}</span>
    {#if maxed}<span class="eyebrow full">Full effort</span>{/if}
    <span class="spacer"></span>
    <span class="t-caption secondary summary">{simple ? budgetSummary(shown) : budgetSummary(budget)}</span>
  </div>
  <div
    class="track-area"
    class:dim={!simple}
    class:dragging
    bind:this={track}
    role="slider"
    tabindex="0"
    aria-label="Effort"
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={Math.round(level * 100)}
    aria-valuetext="{levelName(level)}, {budgetSummary(shown)}"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onkeydown={key}
  >
    <span class="track"></span>
    <span class="fill" style:width="max(var(--bar), {level * 100}%)">
      {#if maxed}<span class="sheen"></span>{/if}
    </span>
    {#each detents as detent, i (detent)}
      <span class="detent" class:on={level >= detent} class:pop={popped === i} style:left="{detent * 100}%"></span>
    {/each}
    <span class="thumb" class:dragging class:maxed style:left="{level * 100}%"></span>
    {#key burst}
      {#if burst}
        <span class="sparks" style:left="{level * 100}%">
          {#each Array.from({ length: 12 }, (_, i) => i) as i (i)}
            <span
              class="spark"
              style:--angle="{(i / 12) * 360 + (i % 3) * 12}deg"
              style:--distance="{22 + (i % 4) * 7}px"
              style:--colour={["var(--primary)", "var(--tertiary)", "var(--positive)"][i % 3]}
              style:--size="{i % 2 ? 5 : 7}px"
            ></span>
          {/each}
        </span>
      {/if}
    {/key}
  </div>
  <div class="ends t-caption2 secondary">
    <span>Quick</span><span>Balanced</span><span class:hot={maxed}>Thorough</span>
  </div>
</div>

<style>
  .effort {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    --bar: 6px;
  }
  :global([data-style="bloom"]) .effort {
    --bar: 12px;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .glyph {
    display: inline-flex;
    color: var(--primary);
    animation: bounce 0.35s cubic-bezier(0.3, 1.6, 0.5, 1);
  }
  :global([data-style="folio"]) .glyph {
    animation: none;
  }
  .name {
    font-weight: 500;
  }
  .full {
    color: var(--primary);
    animation: grow 0.3s cubic-bezier(0.3, 1.6, 0.5, 1);
  }
  .summary {
    font-variant-numeric: tabular-nums;
  }
  .track-area {
    position: relative;
    height: 26px;
    outline: none;
    touch-action: none;
  }
  .track-area.dim {
    opacity: 0.45;
  }
  .track-area:focus-visible .thumb {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
  .track,
  .fill {
    position: absolute;
    left: 0;
    top: 50%;
    height: var(--bar);
    margin-top: calc(var(--bar) / -2);
    border-radius: 999px;
  }
  .track {
    right: 0;
    background: var(--secondary-container);
  }
  :global([data-style="native"]) .track {
    background: var(--control-stroke);
  }
  .fill {
    background: var(--primary);
    overflow: hidden;
    transition: width 0.25s cubic-bezier(0.3, 1.3, 0.5, 1);
  }
  .track-area.dragging .fill {
    transition: none;
  }
  .sheen {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 18px;
    background: rgba(255, 255, 255, 0.45);
    filter: blur(6px);
    animation: sweep 2.2s linear infinite;
  }
  :global([data-style="folio"]) .sheen {
    display: none;
  }
  .detent {
    position: absolute;
    top: 50%;
    width: 4px;
    height: 4px;
    margin: -2px 0 0 -2px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--text-2) 45%, transparent);
    transition: scale 0.18s cubic-bezier(0.3, 1.8, 0.5, 1);
  }
  .detent.on {
    background: color-mix(in srgb, var(--on-primary) 85%, transparent);
  }
  .detent.pop {
    scale: 2.2;
  }
  .thumb {
    position: absolute;
    top: 50%;
    width: 20px;
    height: 20px;
    margin: -10px 0 0 -10px;
    border-radius: 999px;
    background: #fff;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.22);
    transition:
      width 0.2s,
      height 0.2s,
      margin 0.2s,
      left 0.25s cubic-bezier(0.3, 1.3, 0.5, 1);
  }
  .thumb.dragging {
    width: 24px;
    height: 24px;
    margin: -12px 0 0 -12px;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.22);
    transition: none;
  }
  .thumb.maxed::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: 999px;
    border: 2px solid var(--primary);
    animation: ring 1.4s ease-out infinite;
  }
  :global([data-style="folio"]) .thumb {
    width: 14px;
    height: 14px;
    margin: -7px 0 0 -7px;
    background: var(--text);
    box-shadow: 0 0 0 2px var(--canvas);
  }
  :global([data-style="folio"]) .thumb.dragging {
    scale: 1.15;
  }
  :global([data-style="folio"]) .thumb.maxed::after {
    display: none;
  }
  :global([data-style="bloom"]) .thumb {
    width: 5px;
    height: 26px;
    margin: -13px 0 0 -2.5px;
    background: var(--primary);
    box-shadow: none;
  }
  :global([data-style="bloom"]) .thumb.dragging {
    width: 3px;
    margin-left: -1.5px;
  }
  :global([data-style="bloom"]) .thumb.maxed::after {
    inset: -4px -8px;
    border: none;
    background: color-mix(in srgb, var(--primary) 25%, transparent);
    animation: glow 1.8s ease-in-out infinite;
  }
  .sparks {
    position: absolute;
    top: 50%;
    pointer-events: none;
  }
  .spark {
    position: absolute;
    width: var(--size);
    height: var(--size);
    margin: calc(var(--size) / -2);
    background: var(--colour);
    clip-path: polygon(50% 0, 62% 38%, 100% 50%, 62% 62%, 50% 100%, 38% 62%, 0 50%, 38% 38%);
    animation: fly 0.9s cubic-bezier(0.2, 0.7, 0.3, 1) forwards;
  }
  .ends {
    display: flex;
    justify-content: space-between;
  }
  .hot {
    color: var(--primary);
  }
  @keyframes bounce {
    40% {
      translate: 0 -3px;
      scale: 1.15;
    }
  }
  @keyframes grow {
    from {
      scale: 0.6;
      opacity: 0;
    }
  }
  @keyframes sweep {
    from {
      left: -24px;
    }
    to {
      left: calc(100% + 24px);
    }
  }
  @keyframes ring {
    from {
      scale: 1;
      opacity: 0.8;
    }
    to {
      scale: 1.5;
      opacity: 0;
    }
  }
  @keyframes glow {
    50% {
      scale: 1.25;
      opacity: 0.4;
    }
  }
  @keyframes fly {
    from {
      transform: rotate(var(--angle)) translateX(0);
      opacity: 1;
    }
    to {
      transform: rotate(var(--angle)) translateX(var(--distance));
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .glyph,
    .full,
    .sheen,
    .spark,
    .thumb.maxed::after {
      animation: none;
    }
    .sparks {
      display: none;
    }
  }
</style>
