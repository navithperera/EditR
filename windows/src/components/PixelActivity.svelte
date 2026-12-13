<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";
  import { pixels } from "../lib/retro";

  let { writing = false }: { writing?: boolean } = $props();
  const reduced = new MediaQuery("(prefers-reduced-motion: reduce)");
  let beat = $state(2);
  let visible = $state(!document.hidden);
  let onScreen = $state(false);
  let graphic: SVGSVGElement;

  // Settings can cover a still-mounted chat. Stop its timer until it is visible again.
  $effect(() => {
    const observer = new IntersectionObserver(([entry]) => (onScreen = entry.isIntersecting));
    observer.observe(graphic);
    return () => observer.disconnect();
  });

  $effect(() => {
    if (reduced.current || !visible || !onScreen) {
      beat = 2;
      return;
    }
    const timer = setInterval(() => (beat = (beat + 1) % 8), 125);
    return () => clearInterval(timer);
  });
</script>

<svelte:document onvisibilitychange={() => (visible = !document.hidden)} />

<svg bind:this={graphic} width={writing ? 39 : 16} height="16" shape-rendering="crispEdges" aria-hidden="true">
  {#each pixels(beat, writing) as pixel}
    <rect {...pixel} width="4" height="4" />
  {/each}
</svg>
