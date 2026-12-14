<script lang="ts">
  import { chats } from "../lib/chats.svelte";
  import { openPath } from "@tauri-apps/plugin-opener";
  import { areaKind, areaNames, brain } from "../lib/brain.svelte";
  import type { IconName } from "../lib/icons";
  import type { Area } from "../lib/types";
  import { prefs } from "../lib/prefs.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { goLiveRequest } from "../lib/computer";
  import { message } from "../lib/bridge";

  // Go Live, hands-free: Computer Use with Live voice, as on the Mac. EditR steps aside.
  async function goLive() {
    brain.status = "";
    try {
      await invoke("golive_start", { start: goLiveRequest(prefs.values) });
      await chats.refresh();
    } catch (error) {
      brain.status = message(error);
    }
  }
  import Activity from "../components/Activity.svelte";
  import Menu, { type MenuItem } from "../components/Menu.svelte";
  import PixelReader from "../components/PixelReader.svelte";
  import { spectrum } from "../lib/retro";
  import Button from "../components/Button.svelte";
  import Icon from "../components/Icon.svelte";
  import DreamMoon from "../components/ai/DreamMoon.svelte";
  import { count } from "../lib/format";
  import { local } from "../lib/local.svelte";
  import { dreamer, reorganizer } from "../lib/memoryAI.svelte";

  $effect(() => void local.start());

  const retro = $derived(prefs.values.style === "retro");
  const tiles = $derived(prefs.values.homeTiles);
  type Destination = { value: number; label: string; icon: IconName; area: Area };
  const activity = $derived<Destination[]>([
    { value: brain.proposals.length, label: "Review Queue", icon: "review", area: "review" },
    { value: brain.conflicts.length, label: "Conflicts", icon: "conflicts", area: "conflicts" },
    { value: brain.revisions.length, label: "Timeline", icon: "timeline", area: "timeline" },
  ]);
  const collections = $derived<Destination[]>(
    (["profile", "projects", "knowledge", "journal"] as const).map((area) => ({
      value: brain.notes.filter((n) => n.type === areaKind(area)).length,
      label: areaNames[area],
      icon: area,
      area,
    })),
  );
  const organize: MenuItem[] = [
    { label: "Check Memories", icon: "checklist", action: () => void brain.audit() },
    { label: "Reorganize with AI…", icon: "wand", action: () => void reorganizer.open([]) },
    { label: "Tidy Up Notes", icon: "sparkle", action: () => void brain.tidyUp() },
    "separator",
    {
      label: "Add Memories from an AI…",
      icon: "download",
      action: () => {
        brain.bridgeImport = true;
        brain.sheet = "bridge";
      },
    },
    { label: "Copy AI Briefing", icon: "copy", action: () => void brain.copyBrief() },
  ];

  function open(area: Area) {
    brain.selection = null;
    brain.go(area);
  }
</script>

{#snippet destinations(items: Destination[])}
  <div class="stats" class:tiles>
    {#each items as stat (stat.area)}
      {@const pending = (stat.area === "review" || stat.area === "conflicts") && stat.value > 0}
      <button
        type="button"
        class="stat"
        class:card={tiles}
        class:pending
        aria-label="{stat.label}, {stat.value}"
        onclick={() => open(stat.area)}
      >
        <span class="accent"><Icon name={stat.icon} size={tiles ? 20 : 18} /></span>
        {#if tiles}<span class="t-title value">{stat.value}</span>{/if}
        <span class="label">{stat.label}</span>
        {#if !tiles}
          <span class="value" class:mono={retro}>{retro ? "[" + stat.value + "]" : stat.value}</span>
          <span class="arrow"><Icon name="back" size={13} /></span>
        {/if}
      </button>
    {/each}
  </div>
{/snippet}

<div class="overview scroll">
  <div class="content">
    <header class="row">
      <div class="stack spacer">
        <h1 class="t-title">{brain.vault?.name ?? "Home"}</h1>
        <div class="row links">
          <Button kind="link" onclick={() => open("atlas")}>{count(brain.notes.length, "memory", "memories")}</Button>
          {#if brain.vault}
            {@const path = brain.vault.path}
            <Button kind="plain" icon="folderOpen" label="Open memory folder" title={path} onclick={() => void openPath(path)} />
          {/if}
        </div>
      </div>
      {#if retro}<PixelReader />{/if}
      <Menu items={organize} label="Organize" align="right">
        {#snippet trigger()}Organize <Icon name="chevronDown" size={14} />{/snippet}
      </Menu>
    </header>
    {#if !brain.notes.length}
      <div><Button kind="primary" icon="compose" onclick={() => (brain.sheet = "newNote")}>Create your first note</Button></div>
    {/if}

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
        <span aria-label="Dreaming" role="status"><Activity /></span>
      </div>
    {/if}

    {@render destinations(activity)}
    <section>
      <h2 class="row t-title3">
        {#if retro}
          <span class="spectrum" aria-hidden="true">
            {#each spectrum as color}<span style:background={color}></span>{/each}
          </span>
        {/if}
        Collections
      </h2>
      {@render destinations(collections)}
    </section>
    <div class="row actions">
      <Button icon="compose" onclick={() => (brain.sheet = "newNote")}>New Note</Button>
      <Button icon="chat" onclick={() => brain.go("chat")}>Start a Chat</Button>
      <Button icon="mic" onclick={goLive} title="Talk to an AI that uses your PC. EditR steps aside; say “end live” to come back.">Go Live</Button>
    </div>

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
    gap: 20px;
    max-width: 720px;
    margin: 0 auto;
    padding: 28px;
  }
  header,
  .actions {
    flex-wrap: wrap;
    gap: 12px;
  }
  header .stack {
    gap: 4px;
    overflow-wrap: anywhere;
  }
  .links {
    color: var(--primary);
  }
  :global([data-style="retro"]) .links {
    color: var(--tertiary);
  }
  .links :global(.link) {
    color: inherit;
  }
  h2 {
    margin: 0 0 6px;
  }
  .spectrum {
    display: flex;
  }
  .spectrum span {
    width: 4px;
    height: 10px;
  }
  .stats {
    display: grid;
  }
  .stats:not(.tiles) {
    border-top: 1px solid var(--hairline);
  }
  .tiles {
    grid-template-columns: repeat(auto-fit, minmax(min(140px, 100%), 1fr));
    gap: 10px;
  }
  .stat {
    display: flex;
    text-align: left;
    gap: 12px;
    align-items: center;
    transition: background var(--ease);
  }
  .stats:not(.tiles) .stat {
    background: transparent;
    border: none;
    border-bottom: 1px solid var(--hairline);
    padding: 6px 10px;
    min-height: 41px;
    font-weight: 500;
  }
  .tiles .stat {
    flex-direction: column;
    align-items: flex-start;
    padding: 14px;
    gap: 6px;
    font-size: 13px;
  }
  .stats:not(.tiles) .stat.pending,
  .tiles .stat.pending {
    background: var(--primary-container);
    color: var(--on-primary-container);
    font-weight: 600;
  }
  .stat:hover {
    box-shadow: inset 0 0 0 999px color-mix(in srgb, currentColor 6%, transparent);
  }
  .stat:active {
    box-shadow: inset 0 0 0 999px color-mix(in srgb, currentColor 11%, transparent);
  }
  .accent,
  .arrow {
    display: inline-flex;
    justify-content: center;
  }
  .stat:not(.pending) .accent {
    color: var(--primary);
  }
  .arrow {
    transform: rotate(180deg);
  }
  .label {
    flex: 1;
  }
  .value {
    font-variant-numeric: tabular-nums;
  }
  .stats:not(.tiles) .stat:not(.pending) .value,
  .arrow {
    color: var(--text-2);
  }
  .actions {
    border-top: 1px solid var(--hairline);
    padding-top: 16px;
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
  .status {
    margin: 0;
  }
</style>
