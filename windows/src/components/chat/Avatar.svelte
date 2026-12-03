<script lang="ts">
  // A playful picture for each chat participant, drawn in code as on the Mac: a pixel critter
  // for Claude, a knot for ChatGPT, a prompt for Codex, a sparkle for Gemini, an arch for
  // Antigravity, a chip for models on this PC, and the first letter for anyone else.
  import { colourOf, lookOf } from "../../lib/chat";
  import Icon from "../Icon.svelte";

  let { name, onDevice = false, size = 26 }: { name: string; onDevice?: boolean; size?: number } = $props();

  const look = $derived(lookOf(name, onDevice));
  const critter = ["..########..", "..##o##o##..", "############", "..########..", "..########..", "..#.#..#.#..", "..#.#..#.#.."];
  const pixels = critter.flatMap((row, y) => [...row].map((p, x) => ({ x, y, p })).filter((c) => c.p !== "."));
  const background = $derived(
    {
      owner: "var(--primary)",
      claude: "#f5eee0",
      chatgpt: "#141414",
      codex: "#333d85",
      gemini: "#ffffff",
      antigravity: "#ffffff",
      local: "#5856d6",
      other: colourOf(name),
    }[look],
  );
</script>

<span class="avatar" style:width="{size}px" style:height="{size}px" style:background role="img" aria-label="{name} avatar">
  {#if look === "claude"}
    <svg viewBox="-1.5 -3.5 15 15" width={size * 0.84} height={size * 0.84} aria-hidden="true">
      {#each pixels as c (c.x + "," + c.y)}
        <rect x={c.x} y={c.y} width="1.03" height="1.03" fill={c.p === "o" ? "#1f1f1f" : "#d9785a"} />
      {/each}
    </svg>
  {:else if look === "chatgpt"}
    <svg viewBox="-12 -12 24 24" width={size * 0.6} height={size * 0.6} aria-hidden="true">
      {#each [0, 60, 120, 180, 240, 300] as turn (turn)}
        <rect x="-2.8" y="-10" width="5.6" height="10.2" rx="2.8" fill="none" stroke="#fff" stroke-width="1.3" transform="rotate({turn})" />
      {/each}
    </svg>
  {:else if look === "codex"}
    <span class="prompt" style:font-size="{size * 0.42}px">&gt;_</span>
  {:else if look === "gemini"}
    <svg viewBox="0 0 10 10" width={size * 0.66} height={size * 0.66} aria-hidden="true">
      <path d="M5 0 Q5 5 10 5 Q5 5 5 10 Q5 5 0 5 Q5 5 5 0Z" fill="#4585f2" />
    </svg>
  {:else if look === "antigravity"}
    <svg viewBox="0 0 10 10" width={size * 0.52} height={size * 0.52} aria-hidden="true">
      <path d="M0.8 9.2 C2.4 -1.6 7.6 -1.6 9.2 9.2" fill="none" stroke="#4285f5" stroke-width="1.6" stroke-linecap="round" />
    </svg>
  {:else if look === "local"}
    <span class="glyph"><Icon name="cpu" size={size * 0.52} /></span>
  {:else if look === "owner"}
    <span class="glyph owner"><Icon name="person" size={size * 0.52} /></span>
  {:else}
    <span class="initial" style:font-size="{size * 0.46}px">{name.slice(0, 1).toUpperCase()}</span>
  {/if}
</span>

<style>
  .avatar {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 999px;
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.08);
    overflow: hidden;
  }
  .prompt {
    color: #fff;
    font-family: var(--font-mono, "Cascadia Mono", Consolas, monospace);
    font-weight: 800;
    line-height: 1;
  }
  .glyph {
    display: inline-flex;
    color: #fff;
  }
  .owner {
    color: var(--on-primary);
  }
  .initial {
    color: #fff;
    font-weight: 700;
    line-height: 1;
  }
</style>
