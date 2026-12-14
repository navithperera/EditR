<script lang="ts">
  // The Live button's face in the window's style, with a red dot that pulses while on air, as the
  // Mac's LiveMark (0.6.8). Native keeps the waveform. Retro is a camera's tally light: a pixel
  // record dot and LIVE in mono that, live, pulses at eight ticks a second and throws a ring of
  // pixels outward. Folio is a fine-ruled pill that fills with rust, its dot swelling with a ring
  // spreading like ink. Bloom springs open into a pill with a pulsing dot, bars that follow your
  // voice and a glow that swells as you speak. Only a live session moves; Reduce Motion holds a
  // steady red dot.
  import { prefs } from "../../lib/prefs.svelte";
  import { spectrum } from "../../lib/retro";
  import Icon from "../Icon.svelte";

  let { on, level = 0 }: { on: boolean; level?: number } = $props();
  const style = $derived(prefs.values.style);
  const red = spectrum[5];
  const dot = ["0110", "1111", "1111", "0110"];
  const heard = $derived(Math.max(0, Math.min(1, level)));
</script>

{#if style === "retro"}
  <span class="retro" class:on style:--red={red}>
    <span class="tally" aria-hidden="true">
      {#if on}{#each [[-1, 0], [1, 0], [0, -1], [0, 1], [-0.7, -0.7], [0.7, -0.7], [-0.7, 0.7], [0.7, 0.7]] as [dx, dy], i (i)}<i class="spark" style:--dx={dx} style:--dy={dy}></i>{/each}{/if}
      {#each dot as row, r (r)}{#each row.split("") as cell, c (c)}{#if cell === "1"}<b style:left="{5 + c * 2}px" style:top="{5 + r * 2}px"></b>{/if}{/each}{/each}
    </span>
    <span class="word">LIVE</span>
  </span>
{:else if style === "folio"}
  <span class="folio" class:on style:--red={red}>
    <span class="ink" aria-hidden="true"><span class="ring"></span><span class="dot"></span></span>
    <span class="word">Live</span>
  </span>
{:else if style === "bloom"}
  <span class="bloom" class:on style:--red={red} style:--heard={heard}>
    {#if on}
      <span class="pulse" aria-hidden="true"></span>
      <span class="bars" aria-hidden="true">{#each [0.6, 1, 0.75] as share (share)}<i style:height="{5 + 11 * heard * share}px"></i>{/each}</span>
      <span class="word">Live</span>
    {:else}
      <Icon name="waveform" size={18} />
    {/if}
  </span>
{:else}
  <span class="native" class:on><Icon name="waveform" size={22} /></span>
{/if}

<style>
  .retro,
  .folio,
  .bloom,
  .native {
    display: inline-flex;
    align-items: center;
    height: var(--composer-row, 30px);
    flex: none;
    white-space: nowrap;
  }
  .native {
    justify-content: center;
    width: var(--composer-row, 30px);
    color: var(--text-2);
  }
  .native.on {
    color: #ff9500;
    animation: breathe 1.2s ease-in-out infinite;
  }

  /* Retro: a tally light on the pixel grid. */
  .retro {
    gap: 5px;
    padding: 0 9px 0 5px;
    border: 1px solid var(--hairline);
    border-radius: 3px;
    color: var(--text-2);
    font-family: var(--font-mono, monospace);
    font-size: 11px;
    letter-spacing: 0.08em;
  }
  .retro.on {
    border-color: var(--red);
    color: var(--text);
  }
  .tally {
    position: relative;
    width: 18px;
    height: 18px;
  }
  .tally b {
    position: absolute;
    width: 2px;
    height: 2px;
    background: var(--text-2);
  }
  .retro.on .tally b {
    background: var(--red);
    animation: tick 1s steps(1) infinite;
  }
  .spark {
    position: absolute;
    left: 8px;
    top: 8px;
    width: 2px;
    height: 2px;
    background: var(--red);
    opacity: 0;
    animation: spark 1s steps(1) infinite;
  }
  @keyframes tick {
    0% {
      opacity: 1;
    }
    62.5% {
      opacity: 0.35;
    }
  }
  @keyframes spark {
    0% {
      opacity: 0.55;
      transform: translate(calc(var(--dx) * 5px), calc(var(--dy) * 5px));
    }
    12.5% {
      opacity: 0.42;
      transform: translate(calc(var(--dx) * 7px), calc(var(--dy) * 7px));
    }
    25% {
      opacity: 0.29;
      transform: translate(calc(var(--dx) * 9px), calc(var(--dy) * 9px));
    }
    37.5% {
      opacity: 0.16;
      transform: translate(calc(var(--dx) * 11px), calc(var(--dy) * 11px));
    }
    50% {
      opacity: 0;
    }
  }

  /* Folio: a fine-ruled pill that fills with rust. */
  .folio {
    gap: 5px;
    padding: 0 10px;
    border-radius: 999px;
    box-shadow: inset 0 0 0 1px var(--hairline);
    color: var(--text-2);
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 1.2px;
    text-transform: uppercase;
  }
  .folio.on {
    background: var(--primary);
    box-shadow: none;
    color: var(--on-primary);
  }
  .ink {
    position: relative;
    width: 14px;
    height: 14px;
    display: grid;
    place-items: center;
  }
  .ink .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1.2px var(--primary);
  }
  .folio.on .dot {
    background: var(--red);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--on-primary) 90%, transparent);
    animation: swell 1.6s ease-in-out infinite;
  }
  .ring {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 7px;
    height: 7px;
    margin: -3.5px 0 0 -3.5px;
    border-radius: 50%;
    border: 1px solid var(--red);
    opacity: 0;
  }
  .folio.on .ring {
    animation: ink 1.6s linear infinite;
  }
  @keyframes swell {
    0%,
    25%,
    100% {
      transform: scale(1);
    }
    12.5% {
      transform: scale(1.35);
    }
  }
  @keyframes ink {
    0% {
      opacity: 0.7;
      transform: scale(1);
    }
    100% {
      opacity: 0;
      transform: scale(2.7);
    }
  }

  /* Bloom: a tonal circle that springs open into a filled pill. */
  .bloom {
    justify-content: center;
    gap: 6px;
    min-width: var(--composer-row, 30px);
    border-radius: 999px;
    background: var(--secondary-container);
    color: var(--text);
    transition: padding 0.35s cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  .bloom.on {
    padding: 0 10px;
    background: var(--primary);
    color: var(--on-primary);
    font-size: 12px;
    font-weight: 600;
    box-shadow: 0 0 0 calc(2px + 5px * var(--heard)) color-mix(in srgb, var(--primary) 22%, transparent);
    transition:
      padding 0.35s cubic-bezier(0.34, 1.56, 0.64, 1),
      box-shadow 0.12s ease-out;
  }
  .pulse {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--red);
    animation: pulse 1.2s ease-out infinite;
  }
  .bars {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 16px;
  }
  .bars i {
    width: 3px;
    border-radius: 2px;
    background: var(--on-primary);
    transition: height 0.12s ease-out;
  }
  @keyframes pulse {
    0% {
      box-shadow: 0 0 0 0 color-mix(in srgb, var(--red) 40%, transparent);
    }
    100% {
      box-shadow: 0 0 0 5px transparent;
    }
  }
  @keyframes breathe {
    50% {
      opacity: 0.55;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .native.on,
    .retro.on .tally b,
    .spark,
    .folio.on .dot,
    .folio.on .ring,
    .pulse {
      animation: none;
    }
    .bars i {
      height: 7px !important;
    }
    .bloom.on {
      box-shadow: none;
    }
  }
</style>
