<script lang="ts">
  // The Home, Atlas and Chat switch at the top centre of the window, as on the Mac: click a place,
  // or press and slide across. The pill follows the pointer and the place under it opens when you
  // let go, just after the pill arrives.
  import { places } from "../lib/brain.svelte";
  import type { Area } from "../lib/types";

  let { selection, choose }: { selection: Area; choose: (area: Area) => void } = $props();

  const names: Record<string, string> = { home: "Home", atlas: "Atlas", chat: "Chat" };
  const segment = 64;
  const inset = 3;
  let pressed = $state<Area | null>(null);
  let movedAt = 0;
  let root: HTMLDivElement | undefined = $state();
  const shown = $derived(pressed ?? selection);
  const index = $derived(Math.max(0, places.indexOf(shown)));

  function placeAt(clientX: number): Area {
    const left = root?.getBoundingClientRect().left ?? 0;
    const i = Math.floor((clientX - left - inset) / segment);
    return places[Math.min(Math.max(i, 0), places.length - 1)];
  }
  function down(event: PointerEvent) {
    if (event.button !== 0) return;
    root?.setPointerCapture(event.pointerId);
    move(event);
  }
  function move(event: PointerEvent) {
    if (!root?.hasPointerCapture(event.pointerId)) return;
    const place = placeAt(event.clientX);
    if (place !== shown) {
      pressed = place;
      movedAt = performance.now();
    }
  }
  function up(event: PointerEvent) {
    if (!root?.hasPointerCapture(event.pointerId)) return;
    root.releasePointerCapture(event.pointerId);
    const place = placeAt(event.clientX);
    const wait = Math.max(0, 200 - (performance.now() - movedAt));
    setTimeout(() => {
      if (place !== selection) choose(place);
      pressed = null;
    }, wait);
  }
  function key(event: KeyboardEvent) {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    choose(places[(places.indexOf(selection) + step + places.length) % places.length]);
  }
</script>

<div
  class="switch"
  role="tablist"
  aria-label="Place"
  tabindex="0"
  title="Home: your memories and everything you can do with them. Atlas: the map of your memories. Chat: work with your AIs. Click one, or press and slide across."
  bind:this={root}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={() => (pressed = null)}
  onkeydown={key}
  style:width="{segment * places.length + inset * 2}px"
>
  <span class="pill" style:transform="translateX({index * segment}px)" style:width="{segment}px"></span>
  {#each places as place, i (place)}
    <span class="place" role="tab" title="{names[place]} (Ctrl+{i + 1})" aria-selected={place === selection} style:width="{segment}px">{names[place]}</span>
  {/each}
</div>

<style>
  .switch {
    position: relative;
    display: flex;
    height: 32px;
    padding: 0 3px;
    align-items: center;
    border-radius: 999px;
    background: var(--secondary-container);
    border: 1px solid var(--control-stroke);
    touch-action: none;
  }
  :global([data-style="retro"]) .switch,
  :global([data-style="retro"]) .pill {
    border-radius: var(--r-control);
  }
  :global([data-style="retro"]) .pill {
    background: var(--primary-container);
    border-color: var(--primary);
    box-shadow: none;
  }
  :global([data-style="retro"]) .place[aria-selected="true"] {
    color: var(--on-primary-container);
    font-weight: 700;
  }
  :global([data-style="native"]) .switch {
    border-radius: 6px;
  }
  .pill {
    position: absolute;
    left: 3px;
    top: 3px;
    bottom: 3px;
    border-radius: 999px;
    background: var(--surface-solid);
    border: 1px solid var(--control-stroke);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.1);
    transition: transform 200ms cubic-bezier(0.2, 0.9, 0.3, 1);
  }
  :global([data-style="native"]) .pill {
    border-radius: 4px;
  }
  :global([data-style="native"]) .pill::after {
    content: "";
    position: absolute;
    left: 50%;
    bottom: 2px;
    width: 14px;
    height: 3px;
    margin-left: -7px;
    border-radius: 2px;
    background: var(--primary);
  }
  :global([data-style="bloom"]) .pill {
    background: var(--primary-container);
    border-color: transparent;
    box-shadow: none;
  }
  :global([data-style="folio"]) .pill {
    background: var(--canvas);
    border-color: var(--hairline);
    box-shadow: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .pill {
      transition: none;
    }
  }
  .place {
    position: relative;
    text-align: center;
    font-size: 13px;
    color: var(--text);
  }
  :global([data-style="bloom"]) .place[aria-selected="true"] {
    color: var(--on-primary-container);
    font-weight: 600;
  }
</style>
