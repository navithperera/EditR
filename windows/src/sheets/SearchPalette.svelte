<script lang="ts">
  // Search your memories, or run a command, as the Mac's palette (Ctrl+K).
  import { brain } from "../lib/brain.svelte";
  import { engine, message } from "../lib/bridge";
  import type { Hit } from "../lib/types";
  import Dialog from "../components/Dialog.svelte";
  import Icon from "../components/Icon.svelte";

  let query = $state("");
  let hits = $state<Hit[]>([]);
  let searched = $state("");

  const commands = ["New Note", "Switch Mode", "Paste Dump", "Switch Vault", "Open Settings"];
  const shown = $derived(commands.filter((c) => !query || c.toLowerCase().includes(query.toLowerCase())));

  // Search shortly after typing stops; an older search's answer never replaces a newer one.
  $effect(() => {
    const term = query;
    if (!term) {
      hits = [];
      searched = "";
      return;
    }
    let live = true;
    const timer = setTimeout(async () => {
      try {
        const result = await engine<Hit[]>(["search", "--query", term, "--limit", "12", ...brain.guardArgs]);
        if (live) ((hits = result), (searched = term));
      } catch (error) {
        if (live) brain.error = message(error);
      }
    }, 90);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  });

  const close = () => (brain.sheet = null);
  function run(command: string) {
    brain.sheet = null;
    queueMicrotask(() => {
      if (command === "New Note") brain.sheet = "newNote";
      else if (command === "Switch Mode") void brain.setting("write_mode", brain.mode === "direct" ? "approval" : "direct");
      else if (command === "Paste Dump") {
        brain.bridgeImport = true;
        brain.sheet = "bridge";
      } else if (command === "Switch Vault") void brain.choose("open");
      else brain.openSettings("general");
    });
  }
  function key(event: KeyboardEvent) {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const items = [...document.querySelectorAll<HTMLButtonElement>(".palette .result")];
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    const next = event.key === "ArrowDown" ? at + 1 : at - 1;
    if (next < 0) document.querySelector<HTMLInputElement>(".palette input")?.focus();
    else items[Math.min(next, items.length - 1)]?.focus();
  }
</script>

<Dialog label="Search" onclose={close} width={480}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="palette stack" onkeydown={key}>
    <div class="row bar">
      <Icon name="search" />
      <input
        class="query"
        placeholder="Search memories or commands"
        aria-label="Search memories or commands"
        bind:value={query}
        onkeydown={(e) => {
          if (e.key === "Enter" && hits[0] && searched === query) brain.openNote(hits[0].path);
        }}
      />
    </div>
    {#if hits.length && searched === query}
      <div class="results scroll">
        {#each hits as hit, i (i)}
          <button type="button" class="result" onclick={() => brain.openNote(hit.path)}>
            <span>{hit.heading ? `${hit.title} › ${hit.heading}` : hit.title}</span>
            <span class="t-caption secondary">{hit.snippet}</span>
          </button>
        {/each}
      </div>
    {/if}
    {#each shown as command (command)}
      <button type="button" class="result command" onclick={() => run(command)}>{command}</button>
    {/each}
  </div>
</Dialog>

<style>
  .palette {
    gap: 4px;
    margin: -8px;
  }
  .bar {
    padding: 6px 10px;
    margin-bottom: 4px;
    border-radius: var(--r-field);
    background: var(--surface-high);
    border: 1px solid var(--control-stroke);
  }
  .query {
    flex: 1;
    border: none;
    background: none;
    outline: none;
    font-size: 15px;
  }
  .results {
    max-height: 320px;
  }
  .result {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    width: 100%;
    padding: 6px 8px;
    border: none;
    background: none;
    border-radius: var(--r-control);
    text-align: left;
  }
  .result:hover,
  .result:focus-visible {
    background: var(--secondary-container);
    outline: none;
  }
  .command {
    color: var(--primary);
  }
</style>
