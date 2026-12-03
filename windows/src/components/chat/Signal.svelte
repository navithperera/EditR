<script lang="ts">
  // Signal rings that broadcast continuously while the chat is on air, as on the Mac.
  import Icon from "../Icon.svelte";

  let { live = false, size = 56 }: { live?: boolean; size?: number } = $props();
</script>

<span class="signal" class:live style:width="{size}px" style:height="{size}px" aria-hidden="true">
  {#each [0, 1, 2] as i (i)}
    <span class="ring" style:animation-delay="{-i * 0.6}s"></span>
  {/each}
  <span class="core"></span>
  <span class="icon"><Icon name={live ? "onAir" : "offAir"} size={20} /></span>
</span>

<style>
  .signal {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    --teal: #30b0c7;
  }
  .ring {
    position: absolute;
    width: 38px;
    height: 38px;
    border-radius: 999px;
    border: 1.5px solid color-mix(in srgb, var(--teal) 15%, transparent);
  }
  .live .ring {
    animation: wave 1.8s linear infinite;
  }
  .core {
    position: absolute;
    width: 28px;
    height: 28px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--teal) 6%, transparent);
  }
  .live .core {
    background: color-mix(in srgb, var(--teal) 18%, transparent);
  }
  .icon {
    position: relative;
    display: inline-flex;
    color: var(--text-2);
  }
  .live .icon {
    color: var(--teal);
  }
  @keyframes wave {
    from {
      width: 24px;
      height: 24px;
      border-color: color-mix(in srgb, var(--teal) 65%, transparent);
    }
    to {
      width: 56px;
      height: 56px;
      border-color: transparent;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .live .ring {
      animation: none;
      border-color: color-mix(in srgb, var(--teal) 40%, transparent);
    }
  }
</style>
