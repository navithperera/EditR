<script lang="ts">
  // The AI pointer: an arrow and the AI's name, in its colour, on a see-through window that
  // Rust moves to where the AI is about to click. It has nothing to press.
  const query = new URLSearchParams(location.search);
  const name = (query.get("name") ?? "AI").slice(0, 40);
  const color = /^#[0-9a-f]{6}$/i.test(query.get("color") ?? "") ? query.get("color")! : "#ffac55";
</script>

<div class="pointer" aria-hidden="true">
  <svg width="16" height="20" viewBox="0 0 16 20"><path d="M1 1 L1 16 L5 12 L8 19 L11 18 L8 11 L14 11 Z" fill={color} stroke="#1b1b1f" stroke-width="1.5" stroke-linejoin="round" /></svg>
  <span style:background={color}>{name}</span>
</div>

<style>
  :global(html), :global(body) { background: transparent !important; margin: 0; overflow: hidden; }
  .pointer { display: flex; align-items: flex-start; gap: 2px; font: 600 12px "Segoe UI", sans-serif; pointer-events: none; }
  span { margin-top: 12px; padding: 1px 7px; border-radius: 9px; color: #1b1b1f; white-space: nowrap; box-shadow: 0 1px 3px rgb(0 0 0 / 35%); }
</style>
