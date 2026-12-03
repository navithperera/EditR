<script lang="ts">
  // MixR's mark: three overlapping circles, one per voice, that drift together while the council
  // works. Still when motion is reduced.
  let { active = false, size = 56 }: { active?: boolean; size?: number } = $props();
</script>

<span class="mark" class:active style:width="{size}px" style:height="{size}px" aria-hidden="true">
  <svg viewBox="0 0 100 100" width={size} height={size}>
    <g class="voices">
      {#each ["var(--primary)", "var(--tertiary)", "var(--positive)"] as colour, i (i)}
        <circle cx={50 + Math.cos((i * 2 * Math.PI) / 3) * 14} cy={50 + Math.sin((i * 2 * Math.PI) / 3) * 14} r="27" fill={colour} opacity="0.75" />
      {/each}
    </g>
  </svg>
</span>

<style>
  .mark {
    display: inline-flex;
    flex: none;
  }
  circle {
    mix-blend-mode: plus-lighter;
  }
  .voices {
    transform-origin: 50px 50px;
  }
  .active .voices {
    animation: turn 7s linear infinite, breathe 3.1s ease-in-out infinite;
  }
  @keyframes turn {
    to {
      rotate: 360deg;
    }
  }
  @keyframes breathe {
    50% {
      scale: 0.86;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .active .voices {
      animation: none;
    }
  }
</style>
