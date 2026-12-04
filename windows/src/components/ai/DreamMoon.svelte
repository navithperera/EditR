<script lang="ts">
  // DreamR's mark, as on the Mac: a crescent moon whose stars twinkle while it dreams. Still when
  // motion is reduced.
  import Icon from "../Icon.svelte";

  let { active = false, size = 44 }: { active?: boolean; size?: number } = $props();
</script>

<span class="moon" class:active style:width="{size}px" style:height="{size}px" aria-hidden="true">
  <span class="crescent"><Icon name="moonFill" size={size - 8} /></span>
  <span class="star one" style:font-size="{Math.max(7, size / 5)}px">✦</span>
  <span class="star two" style:font-size="{Math.max(5, size / 7.5)}px">✦</span>
</span>

<style>
  .moon {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
  }
  .crescent {
    display: inline-flex;
    color: var(--primary);
    transform: rotate(-18deg);
  }
  .star {
    position: absolute;
    color: var(--tertiary);
    line-height: 1;
  }
  .one {
    right: 4%;
    top: 6%;
  }
  .two {
    right: -2%;
    top: 44%;
  }
  .active .one {
    animation: twinkle 1.4s ease-in-out infinite;
  }
  .active .two {
    animation: twinkle 2s ease-in-out infinite;
  }
  @keyframes twinkle {
    50% {
      opacity: 0.25;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .active .star {
      animation: none;
    }
  }
</style>
