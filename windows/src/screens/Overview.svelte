<script lang="ts">
  // Home: your memories at a glance, and the door to every other screen. Each card opens its
  // screen; the sidebar and the title bar bring you back.
  import { openPath } from "@tauri-apps/plugin-opener";
  import { areaKind, areaNames, brain } from "../lib/brain.svelte";
  import type { IconName } from "../lib/icons";
  import type { Area } from "../lib/types";
  import Button from "../components/Button.svelte";
  import Icon from "../components/Icon.svelte";
  import DreamMoon from "../components/ai/DreamMoon.svelte";
  import { count } from "../lib/format";
  import { local } from "../lib/local.svelte";
  import { dreamer, reorganizer } from "../lib/memoryAI.svelte";

  $effect(() => void local.start());

  const stats = $derived<{ value: number; label: string; icon: IconName; area: Area | null }[]>([
    { value: brain.proposals.length, label: "Review Queue", icon: "review", area: "review" },
    { value: brain.conflicts.length, label: "Conflicts", icon: "conflicts", area: "conflicts" },
    ...(["profile", "projects", "knowledge", "journal"] as const).map((area) => ({
      value: brain.notes.filter((n) => n.type === areaKind(area)).length,
      label: areaNames[area],
      icon: area as IconName,
      area: area as Area,
    })),
    { value: brain.revisions.length, label: "Timeline", icon: "timeline", area: "timeline" },
    { value: brain.notes.length, label: "All memories", icon: "brain", area: "atlas" },
    ...(brain.dumps.length ? [{ value: brain.dumps.length, label: "Exports in the Inbox", icon: "inbox" as IconName, area: null }] : []),
  ]);

  function open(area: Area | null) {
    if (!area) return;
    brain.selection = null;
    brain.go(area);
  }
</script>

<div class="overview scroll">
  <div class="content">
    <header class="stack">
      <h1 class="t-largeTitle">{brain.vault?.name ?? "Home"}</h1>
      {#if brain.vault}
        {@const path = brain.vault.path}
        <button type="button" class="path t-callout" title="Open your memory folder in File Explorer" onclick={() => void openPath(path)}>
          <Icon name="folderOpen" size={14} />
          <span>{path}</span>
        </button>
      {/if}
    </header>

    <div class="stats">
      {#each stats as stat (stat.label)}
        <button type="button" class="card stat" disabled={!stat.area} onclick={() => open(stat.area)}>
          <span class="accent"><Icon name={stat.icon} size={20} /></span>
          <span class="t-largeTitle value">{stat.value}</span>
          <span class="t-callout secondary">{stat.label}</span>
        </button>
      {/each}
    </div>

    {#if brain.dumps.length}
      {@const n = brain.dumps.length}
      <div class="card accented row inbox">
        <Icon name="inbox" />
        <span class="stack tight">
          <span>{n} memory {n === 1 ? "export is" : "exports are"} waiting to be organized</span>
          {#if local.progress}<span class="t-caption secondary">{local.progress}</span>{/if}
        </span>
        <span class="spacer"></span>
        {#if local.busy}
          <Button onclick={() => void local.cancel()}>Stop</Button>
        {:else if local.importsReady}
          <Button
            kind="primary"
            icon="sparkle"
            title={local.importsConnected ? `${local.importer} files them into your notes. The memories are sent to it.` : `${local.name} files them into your notes on this PC.`}
            onclick={() => void local.organizeInbox()}
            >Organize Inbox</Button
          >
        {:else}
          <Button kind="primary" icon="download" onclick={() => local.openSettings()}>Get {local.name}…</Button>
        {/if}
      </div>
    {/if}

    {#if dreamer.view?.dream}
      {@const dream = dreamer.view.dream}
      <div class="card accented row dream">
        <DreamMoon size={30} />
        <span class="stack tight">
          <strong class="t-headline">A dream is ready to review</strong>
          <span class="t-callout">{dream.ai} suggests {count(dream.plan.changes.length, "change")}. Nothing changes until you apply them.</span>
        </span>
        <span class="spacer"></span>
        <Button kind="primary" onclick={() => (dreamer.reviewing = true)}>Review…</Button>
      </div>
    {:else if dreamer.running}
      <div class="card row dream">
        <DreamMoon active size={30} />
        <span class="t-callout">DreamR is reorganizing your memories…</span>
        <span class="spacer"></span>
        <span class="spinner" aria-label="Dreaming" role="status"></span>
      </div>
    {/if}

    <section class="stack">
      <h2 class="t-headline">Do more</h2>
      <div class="more">
        <Button icon="globe" onclick={() => brain.go("atlas")}>Explore Memory Atlas</Button>
        <Button
          icon="download"
          onclick={() => {
            brain.bridgeImport = true;
            brain.sheet = "bridge";
          }}>Add Memories from an AI</Button
        >
        <Button icon="copy" onclick={() => void brain.copyBrief()}>Copy AI Briefing</Button>
        <Button icon="compose" onclick={() => (brain.sheet = "newNote")}>New Note</Button>
        <Button icon="chat" onclick={() => brain.go("chat")}>Start a Chat</Button>
        <Button icon="checklist" onclick={() => void brain.audit()}>Check Memories</Button>
        <Button icon="wand" onclick={() => void reorganizer.open([])}>Reorganize with AI</Button>
        <Button
          icon="sparkle"
          title="File loose facts under categories and re-file anything filed under a date. You review every change."
          onclick={() => void brain.tidyUp()}>Tidy Up Notes</Button
        >
      </div>
    </section>

    {#if brain.status}
      <p class="row t-callout secondary selectable status"><Icon name="info" size={14} />{brain.status}</p>
    {/if}
  </div>
</div>

<style>
  .overview {
    height: 100%;
  }
  .content {
    display: flex;
    flex-direction: column;
    gap: 22px;
    max-width: 900px;
    padding: 28px;
  }
  header {
    gap: 4px;
  }
  .path {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    align-self: flex-start;
    padding: 0;
    border: none;
    background: none;
    color: var(--primary);
    text-align: left;
    word-break: break-all;
  }
  .path:hover span {
    text-decoration: underline;
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 12px;
  }
  .stat {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 16px;
    text-align: left;
    color: var(--text);
    transition: background var(--ease), transform var(--ease);
  }
  .stat:not(:disabled):hover {
    background: var(--surface-high);
  }
  :global([data-style="native"]) .stat:not(:disabled):hover {
    background: color-mix(in srgb, var(--surface-solid) 80%, var(--text) 3%);
  }
  .stat:not(:disabled):active {
    transform: scale(0.98);
  }
  .accent {
    color: var(--primary);
    display: inline-flex;
  }
  .value {
    font-variant-numeric: tabular-nums;
  }
  .inbox {
    gap: 12px;
    padding: 14px;
  }
  .dream {
    gap: 12px;
    padding: 14px;
  }
  .tight {
    gap: 2px;
  }
  .spinner {
    width: 16px;
    height: 16px;
    border-radius: 999px;
    border: 2px solid var(--secondary-container);
    border-top-color: var(--primary);
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .more {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 10px;
  }
  .more :global(.button) {
    justify-content: flex-start;
  }
  .status {
    margin: 0;
  }
</style>
