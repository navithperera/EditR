<script lang="ts">
  // What shows while an AI thinks or work runs with no measure of progress, in the window's
  // style, as the Mac's ThinkingMark (0.6.8). Native keeps its dots and Retro its pixel crest.
  // Folio rules a fine rust line with a slim nib, lets the ink fade and rules the next; Bloom
  // turns and morphs a seven-lobed shape in a tonal circle. They move only while the window is
  // shown, and hold one still pose under Reduce Motion.
  import { onMount } from "svelte";
  import { prefs } from "../lib/prefs.svelte";
  import PixelActivity from "./PixelActivity.svelte";

  let { tint, compact = false }: { tint?: string; compact?: boolean } = $props();
  const style = $derived(prefs.values.style);
  let canvas = $state<HTMLCanvasElement>();
  /** When the last frame was drawn, or -1 once the still pose is up. */
  let last = 0;
  $effect(() => {
    void [style, tint, compact, canvas];
    last = 0;
  });

  /** A Folio frame: `t` in seconds, or a still pose under 10. */
  function folio(ctx: CanvasRenderingContext2D, w: number, h: number, t: number, ink: string, hairline: string) {
    const period = 1.8;
    const p = t < 10 ? t : (t % period) / period;
    const writing = Math.min(p / 0.6, 1);
    const fade = p < 0.75 ? 1 : Math.max(0, 1 - (p - 0.75) / 0.25);
    const y = h - 4;
    ctx.fillStyle = hairline;
    ctx.fillRect(0, y, w, 1);
    const head = (w - 3) * writing;
    ctx.globalAlpha = fade;
    ctx.fillStyle = ink;
    ctx.fillRect(0, y - 0.25, head, 1.5);
    // The nib stands at the head while it writes, and lifts away as the ink fades.
    ctx.globalAlpha = p < 0.6 ? 1 : fade;
    ctx.beginPath();
    ctx.roundRect(head, y - 9, 3, 11, 1);
    ctx.fill();
    ctx.globalAlpha = 1;
  }

  /** A Bloom frame: seven lobes that turn, swelling and settling, in a tonal circle. */
  function bloom(ctx: CanvasRenderingContext2D, size: number, t: number, ink: string) {
    const c = size / 2;
    ctx.fillStyle = ink;
    ctx.globalAlpha = 0.16;
    ctx.beginPath();
    ctx.arc(c, c, c, 0, Math.PI * 2);
    ctx.fill();
    ctx.globalAlpha = 1;
    const swell = 0.09 + 0.07 * Math.sin((t * 2 * Math.PI) / 1.4);
    const turn = (t * 2 * Math.PI) / 2.4;
    const radius = size * 0.3 * (1 + 0.06 * Math.sin((t * 2 * Math.PI) / 1.4 + Math.PI / 2));
    ctx.beginPath();
    for (let step = 0; step <= 96; step++) {
      const a = (step / 96) * 2 * Math.PI;
      const r = radius * (1 + swell * Math.cos(7 * a));
      const x = c + r * Math.cos(a + turn);
      const y = c + r * Math.sin(a + turn);
      if (step === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.closePath();
    ctx.fill();
  }

  onMount(() => {
    let frame = 0;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const draw = (now: number) => {
      frame = requestAnimationFrame(draw);
      if (!canvas || style === "native" || style === "retro") return;
      const moving = !reduced.matches && !document.hidden;
      if (moving && now - last < 1000 / 30) return;
      if (!moving && last < 0) return;
      last = moving ? now : -1;
      const css = getComputedStyle(canvas);
      const ink = tint || css.getPropertyValue("--primary").trim() || "#a0522d";
      const hairline = css.getPropertyValue("--hairline").trim() || "#8884";
      const scale = devicePixelRatio || 1;
      const w = canvas.clientWidth;
      const h = canvas.clientHeight;
      if (canvas.width !== Math.round(w * scale)) canvas.width = Math.round(w * scale);
      if (canvas.height !== Math.round(h * scale)) canvas.height = Math.round(h * scale);
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.setTransform(scale, 0, 0, scale, 0, 0);
      ctx.clearRect(0, 0, w, h);
      const t = now / 1000 + 10;
      if (style === "folio") folio(ctx, w, h, moving ? t : 0.55, ink, hairline);
      else bloom(ctx, w, moving ? t : 0.3, ink);
    };
    const wake = () => (last = 0);
    reduced.addEventListener("change", wake);
    document.addEventListener("visibilitychange", wake);
    frame = requestAnimationFrame(draw);
    return () => {
      cancelAnimationFrame(frame);
      reduced.removeEventListener("change", wake);
      document.removeEventListener("visibilitychange", wake);
    };
  });
</script>

{#if style === "retro"}
  <PixelActivity writing={!compact} />
{:else if style === "folio"}
  <canvas bind:this={canvas} class="mark" style:width="{compact ? 28 : 40}px" style:height="16px" aria-hidden="true"></canvas>
{:else if style === "bloom"}
  <canvas bind:this={canvas} class="mark" style:width="{compact ? 18 : 28}px" style:height="{compact ? 18 : 28}px" aria-hidden="true"></canvas>
{:else}
  <span class="dots" style:--tint={tint ?? "var(--primary)"} aria-hidden="true"><span></span><span></span><span></span></span>
{/if}

<style>
  .mark {
    display: inline-block;
    flex: none;
  }
  .dots {
    display: inline-flex;
    gap: 4px;
    padding: 8px 12px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--tint) 14%, transparent);
  }
  .dots span {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--tint);
    animation: dot 1.2s ease-in-out infinite;
  }
  .dots span:nth-child(2) {
    animation-delay: 0.2s;
  }
  .dots span:nth-child(3) {
    animation-delay: 0.4s;
  }
  @keyframes dot {
    0%,
    80%,
    100% {
      opacity: 0.3;
    }
    40% {
      opacity: 1;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .dots span {
      animation: none;
      opacity: 0.7;
    }
  }
</style>
