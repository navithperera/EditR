<script lang="ts">
  // Dictation, as in Claude Code and the Mac's DictationMark (0.6.8): an outline microphone, and
  // while it listens a small meter of five bars that follow your voice. The bars show what the
  // microphone measures, so they move only with sound; Reduce Motion shows a filled microphone.
  import { untrack } from "svelte";
  import { prefs } from "../../lib/prefs.svelte";
  import Icon from "../Icon.svelte";

  let { listening, level = 0 }: { listening: boolean; level?: number } = $props();
  let heard = $state([0, 0, 0, 0, 0]);
  $effect(() => {
    const now = listening ? Math.max(0, Math.min(1, level)) : 0;
    heard = listening ? [...untrack(() => heard).slice(1), now] : [0, 0, 0, 0, 0];
  });
  const retro = $derived(prefs.values.style === "retro");
</script>

{#if listening}
  <span class="meter" class:retro aria-hidden="true">
    {#each heard as h, i (i)}<i style:height="{retro ? Math.round((4 + 14 * h) / 2) * 2 : 4 + 14 * h}px"></i>{/each}
  </span>
  <span class="still" aria-hidden="true"><Icon name="micFill" size={20} /></span>
{:else}
  <Icon name="mic" size={20} />
{/if}

<style>
  .meter {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 2px;
    width: 40px;
    height: var(--composer-row, 30px);
    border-radius: 13px;
    background: color-mix(in srgb, var(--primary) 14%, transparent);
  }
  .meter.retro {
    border-radius: 3px;
  }
  .meter i {
    width: 3px;
    border-radius: 2px;
    background: var(--primary);
    transition: height 0.1s ease-out;
  }
  .meter.retro i {
    border-radius: 0;
  }
  .still {
    display: none;
    color: var(--primary);
  }
  @media (prefers-reduced-motion: reduce) {
    .meter {
      display: none;
    }
    .still {
      display: inline-flex;
    }
  }
</style>
