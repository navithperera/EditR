<script lang="ts">
  // Share Memories with Other AIs: copy a briefing for any AI, or bring in what another AI knows.
  import { brain } from "../lib/brain.svelte";
  import { engine, message } from "../lib/bridge";
  import { detectSource, sources } from "../lib/format";
  import { local } from "../lib/local.svelte";
  import type { Brief } from "../lib/types";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Segmented from "../components/Segmented.svelte";
  import AskConnected from "./AskConnected.svelte";

  const exportPrompt =
    'Prepare a Markdown memory export for my EditR vault. Begin with one line naming yourself, for example "Memory export from ChatGPT". Then use the saved memories and conversation context you can access. Group it under Profile, Preferences & standing instructions, Projects, People, Knowledge, and Dated journal. Use one self-contained fact or instruction per bullet. Preserve my own wording for instructions and preferences. Name the person each fact concerns, especially when I work on someone else\'s behalf. Include the source and known date where available. Label inferences and uncertainties, keep dated changes in sequence, and flag conflicting versions. Omit guesses, passwords, tokens and duplicate entries. Briefly state which context you could access.';

  let tab = $state<"export" | "import" | "ask">(brain.bridgeImport ? "import" : "export");
  brain.bridgeImport = false;
  let source = $state("auto");
  let raw = $state("");
  let conversation = $state("");
  let tokens = $state(1600);
  const all = ["profile", "projects", "knowledge", "journal"];
  let folders = $state<string[]>([...all]);
  let brief = $state<Brief | null>(null);

  const detected = $derived(detectSource(raw));
  const detectedName = $derived(sources.find((s) => s.id === detected)?.name);

  $effect(() => {
    const args = ["briefing", "export", "--folders", [...folders].sort().join(","), "--max-tokens", String(tokens), ...brain.guardArgs];
    let live = true;
    const timer = setTimeout(() => {
      engine<Brief>(args)
        .then((result) => live && (brief = result))
        .catch((error) => live && (brain.error = message(error)));
    }, 120);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  });

  function toggle(folder: string, on: boolean) {
    folders = on ? [...folders, folder] : folders.filter((f) => f !== folder);
  }
  async function copy(text: string, status: string) {
    await brain.copy(text);
    brain.status = status;
  }
  $effect(() => void local.start());

  async function addToMemories() {
    const text = raw;
    await local.organize(text, source === "auto" ? detected : source, conversation);
    if (!brain.error) {
      raw = "";
      conversation = "";
    }
  }
  function saveForLater() {
    void brain.change(["dump", "--content-stdin"], raw, () => {
      brain.status = "Saved in Inbox.";
      raw = "";
    });
  }
</script>

<Dialog label="Share Memories with Other AIs" onclose={() => (brain.sheet = null)} width={620}>
  <div class="bridge">
    <h2 class="t-title2">Share Memories with Other AIs</h2>
    <Segmented
      label="Direction"
      value={tab}
      options={[
        { value: "export", label: "Give an AI your memories" },
        { value: "import", label: "Bring in memories from an AI" },
        { value: "ask", label: "Ask connected AIs" },
      ]}
      onchange={(value) => (tab = value)}
    />
    {#if tab === "ask"}
      <AskConnected />
    {:else if tab === "export"}
      <p class="t-callout">Copy a summary of your memories and paste it into a chat with any AI, such as ChatGPT on the web.</p>
      <div class="row wrap">
        <span class="secondary">Include</span>
        {#each all as folder (folder)}
          <label class="check">
            <input type="checkbox" checked={folders.includes(folder)} onchange={(e) => toggle(folder, e.currentTarget.checked)} />
            {folder[0].toUpperCase() + folder.slice(1)}
          </label>
        {/each}
      </div>
      <div class="row">
        <span class="t-caption secondary">Shorter</span>
        <input class="slider" type="range" min="200" max="6000" step="100" aria-label="Length" bind:value={tokens} />
        <span class="t-caption secondary">Longer</span>
        <span class="words">about {Math.floor((tokens * 3) / 4)} words</span>
      </div>
      <pre class="brief scroll selectable mono">{brief?.markdown ?? ""}</pre>
      <div class="row">
        <Button icon="copy" disabled={!brief} onclick={() => brief && copy(brief.markdown, "Copied. Paste it at the start of a chat.")}>Copy Summary</Button>
        <Button
          icon="paste"
          onclick={() =>
            copy(brain.prompt, "Copied. Paste it into an AI app connected to EditR to have it compare and update your memories.")}
          >Copy Prompt for Connected AIs</Button
        >
      </div>
    {:else}
      <div class="row">
        <span class="t-callout">1. Copy the prompt and send it to the other AI. 2. Paste its whole reply below.</span>
        <span class="spacer"></span>
        <Button icon="share" onclick={() => copy(exportPrompt, "Memory export prompt copied.")}>Copy Prompt</Button>
      </div>
      <textarea class="field mono export" aria-label="The other AI's reply" bind:value={raw}></textarea>
      <input class="field" placeholder="Conversation title or ID (optional)" aria-label="Conversation title or ID" bind:value={conversation} />
      <div class="row">
        <label class="row">
          <span class="secondary">From</span>
          <select class="field select" bind:value={source}>
            <option value="auto">Detect automatically{detectedName ? ` (${detectedName})` : ""}</option>
            {#each sources as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
            <option value="other-ai">Another AI</option>
          </select>
        </label>
        <span class="spacer"></span>
        {#if local.busy}
          <Button onclick={() => void local.cancel()}>Stop</Button>
        {:else}
          <Button
            kind="primary"
            icon="sparkle"
            disabled={!raw.trim()}
            title={local.ready ? `${local.name} files it into your notes on this PC.` : `Without ${local.name} downloaded, the export waits in your Inbox.`}
            onclick={addToMemories}>Add to My Memories</Button
          >
        {/if}
        <Button icon="inbox" disabled={!raw.trim() || local.busy} onclick={saveForLater}>Save for Later</Button>
      </div>
    {/if}
    {#if local.progress}
      <p class="t-caption secondary status">{local.progress}</p>
    {:else if brain.status}<p class="t-caption secondary selectable status">{brain.status}</p>{/if}
  </div>
  {#snippet footer()}
    <Button kind="primary" onclick={() => (brain.sheet = null)}>Done</Button>
  {/snippet}
</Dialog>

<style>
  .bridge {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 420px;
  }
  h2,
  p {
    margin: 0;
  }
  .wrap {
    flex-wrap: wrap;
  }
  .check {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .check input {
    accent-color: var(--primary);
  }
  .slider {
    flex: 1;
    accent-color: var(--primary);
  }
  .words {
    width: 120px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .brief {
    flex: 1;
    margin: 0;
    padding: 8px;
    font-size: 12px;
    white-space: pre-wrap;
    border: 1px solid var(--hairline);
    border-radius: var(--r-card);
    background: var(--paper);
  }
  .export {
    flex: 1;
  }
  .select {
    width: auto;
  }
  .status {
    margin: 0;
  }
</style>
