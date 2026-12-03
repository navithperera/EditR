<script lang="ts">
  // Home: your memories at a glance, and the door to every other screen. Each card opens its
  // screen; the sidebar and the title bar bring you back.
  import { openPath } from "@tauri-apps/plugin-opener";
  import { areaKind, areaNames, brain } from "../lib/brain.svelte";
  import type { IconName } from "../lib/icons";
  import type { Area } from "../lib/types";
  import Button from "../components/Button.svelte";
  import Icon from "../components/Icon.svelte";

  const later = "Comes with EditR's on-device AI in a later update of EditR for Windows.";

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
        <span>{n} memory {n === 1 ? "export is" : "exports are"} waiting to be organized</span>
        <span class="spacer"></span>
        <Button kind="primary" icon="sparkle" disabled title={later}>Organize Inbox</Button>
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
        <Button icon="wand" disabled title={later}>Reorganize with AI</Button>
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
