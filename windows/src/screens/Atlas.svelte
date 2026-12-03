<script lang="ts">
  // The Memory Atlas: a port of MemoryAtlas in macos/EditR/Views/MemoryAtlas.swift. The header,
  // the view picker, the canvas (Orbit, Canopy, Clusters, Map, or Windows' List) with its legend
  // and zoom buttons, the hint, and the inspector for the selected memory.
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { brain } from "../lib/brain.svelte";
  import { count } from "../lib/format";
  import { arrange, kindName, kinds, layoutOf, layouts, type Layout } from "../lib/atlas/geometry";
  import { prefs } from "../lib/prefs.svelte";
  import { kindColour } from "../lib/theme";
  import type { NoteRow } from "../lib/types";
  import Button from "../components/Button.svelte";
  import Icon from "../components/Icon.svelte";
  import Menu, { type MenuItem } from "../components/Menu.svelte";
  import Segmented from "../components/Segmented.svelte";
  import AtlasList from "../components/atlas/AtlasList.svelte";
  import AtlasPlot from "../components/atlas/AtlasPlot.svelte";
  import MemoryMap from "../components/atlas/MemoryMap.svelte";
  import OutlinePreview from "../components/atlas/OutlinePreview.svelte";
  import AtlasEditor, { type AtlasAction } from "../sheets/AtlasEditor.svelte";
  import MemoryOutline from "../sheets/MemoryOutline.svelte";

  let zoom = $state(1);
  let camera = $state(0);
  let outline = $state<{ note: NoteRow; heading: string | null } | null>(null);
  let action = $state<AtlasAction | null>(null);
  let notice = $state("");
  let queued = $state(false);

  const layout = $derived(layoutOf(prefs.values.atlasLayout));
  const links = $derived(brain.atlasLinks);
  const graphNotes = $derived([...brain.notes].sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0)));
  const graph = $derived(arrange(graphNotes, links, layout === "Map" || layout === "List" ? "Orbit" : layout, brain.atlasSections));
  const current = $derived(brain.notes.find((n) => n.path === brain.selection) ?? null);
  const hint = $derived(layouts.find((l) => l.value === layout)?.hint ?? "");
  const present = $derived(kinds.filter((k) => brain.notes.some((n) => n.type === k)));
  const limits = $derived(layout === "Map" ? [0.4, 6] : [0.35, 12]);

  // A new view starts from its own starting camera.
  let shownLayout: Layout | null = null;
  $effect(() => {
    if (shownLayout !== null && shownLayout !== layout) {
      camera++;
      zoom = 1;
    }
    shownLayout = layout;
  });

  function setLayout(value: Layout) {
    prefs.set("atlasLayout", value);
  }
  function openSection(path: string, heading: string | null) {
    const n = brain.notes.find((x) => x.path === path);
    if (!n) return;
    brain.selection = path;
    outline = { note: n, heading };
  }
  const zoomOut = () => (zoom = Math.max(limits[0], zoom / 1.35));
  const zoomIn = () => (zoom = Math.min(limits[1], zoom * 1.35));
  function reset() {
    camera++;
    zoom = 1;
  }
  function saved(staged: boolean, path: string | null = null) {
    queued = staged;
    notice = staged ? "Change sent to the Review Queue." : "Saved to your vault.";
    if (!staged && path) brain.selection = path;
  }
  function reveal(path: string) {
    const root = brain.vault?.path;
    if (root) void revealItemInDir(`${root}\\${path.replaceAll("/", "\\")}`);
  }

  function shortcut(event: KeyboardEvent) {
    if (!event.ctrlKey || brain.sheet || brain.settingsOpen || outline || action || brain.error) return;
    if (event.altKey && event.key.toLowerCase() === "n") action = "Add Memory";
    else if (event.altKey || layout === "List") return;
    else if (event.key === "=" || event.key === "+") zoomIn();
    else if (event.key === "-") zoomOut();
    else if (event.key === "0") reset();
    else return;
    event.preventDefault();
  }

  const moreMenu: MenuItem[] = $derived([
    { label: "Edit Markdown…", icon: "edit", action: () => (action = "Edit Memory") },
    { label: "Add Branch…", icon: "branch", action: () => (action = "Add Branch") },
    { label: "Edit Connections…", icon: "link", action: () => (action = "Edit Connections") },
    { label: "Show in File Explorer", icon: "folderOpen", action: () => current && reveal(current.path) },
    "separator",
    { label: "Remove Memory…", icon: "trash", danger: true, action: () => (action = "Remove Memory") },
  ]);
  const outgoing = $derived(current ? links.filter((l) => l.length === 2 && l[0] === current.path).map((l) => l[1]) : []);
  const incoming = $derived(current ? links.filter((l) => l.length === 2 && l[1] === current.path).map((l) => l[0]) : []);
</script>

<svelte:window onkeydown={shortcut} />

{#snippet linkRow(title: string, icon: "linksTo" | "linkedFrom", paths: string[])}
  {#if paths.length}
    <div class="link-row">
      <span class="t-caption secondary link-title">{title}</span>
      <div class="chips scroll">
        {#each paths as path (path)}
          {@const n = brain.notes.find((x) => x.path === path)}
          <button type="button" class="link-chip" title={path} onclick={() => (brain.selection = path)}>
            <span class="tint"><Icon name={icon} size={12} /></span>
            <span class="dot small" style:background={kindColour(n?.type ?? "")}></span>
            <span class="one-line">{n?.title ?? path.split("/").pop()}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}
{/snippet}

<div class="atlas">
  <header class="head">
    <div class="stack tight">
      <h1 class="t-largeTitle">Memory Atlas</h1>
      <span class="t-subheadline secondary numbers">{count(brain.notes.length, "memory", "memories")} · {count(links.length, "link")}</span>
    </div>
    <Button kind="primary" icon="add" title="Add a memory to the atlas (Ctrl+Alt+N)" onclick={() => (action = "Add Memory")}>Add Memory</Button>
  </header>

  <div class="controls">
    {#if prefs.values.atlasShowsLayoutPicker}
      <div class="picker">
        <Segmented label="View" value={layout} options={layouts.map((l) => ({ value: l.value, label: l.label, title: l.hint }))} onchange={setLayout} />
      </div>
    {:else}
      <Button icon={layouts.find((l) => l.value === layout)?.icon as "globe"} title="Choose the atlas view in Settings › Atlas" onclick={() => brain.openSettings("atlas")}>{layout}</Button>
    {/if}
  </div>

  <div class="canvas" class:list={layout === "List"}>
    {#key camera}
      {#if layout === "List"}
        <AtlasList selection={brain.selection} select={(p) => (brain.selection = p)} {openSection} />
      {:else if layout === "Map"}
        <MemoryMap bind:zoom {openSection} report={(staged) => saved(staged)} />
      {:else}
        <AtlasPlot
          notes={graphNotes}
          {graph}
          folderGuides={prefs.values.atlasFolderGuides}
          selection={brain.selection}
          select={(p) => (brain.selection = p)}
          {openSection}
          bind:zoom
        />
      {/if}
    {/key}

    {#if !brain.notes.length}
      <div class="empty over">
        <Icon name="globe" size={40} />
        <strong>Your atlas is empty</strong>
        <span>Add a memory, or bring in what another AI knows about you with Share with Other AIs.</span>
        <Button kind="primary" icon="add" onclick={() => (action = "Add Memory")}>Add Memory</Button>
      </div>
    {:else if !links.length && layout !== "List" && layout !== "Map"}
      <div class="pill no-links t-callout secondary">Select a memory, then choose Connect to link it to another.</div>
    {/if}

    {#if layout !== "List"}
      <div class="pill legend t-caption">
        {#each present as kind (kind)}
          <span class="item"><span class="dot" style:background={kindColour(kind)}></span>{kindName(kind)}</span>
        {/each}
        {#if present.length}<span class="divider"></span>{/if}
        <span class="item"><span class="arrow">→</span>Link</span>
        {#if layout === "Canopy"}
          <span class="item"><span class="secondary">⋯</span>From vault</span>
        {:else if prefs.values.atlasFolderGuides && layout !== "Map"}
          <span class="item"><span class="secondary">⋯</span>Same folder</span>
        {/if}
      </div>
      <div class="pill zoom">
        <button type="button" title="Zoom out (Ctrl+−)" aria-label="Zoom out" onclick={zoomOut}><Icon name="zoomOut" size={16} /></button>
        <button type="button" title="Back to the starting view (Ctrl+0)" aria-label="Back to the starting view" onclick={reset}><Icon name="target" size={16} /></button>
        <button type="button" title="Zoom in (Ctrl+=)" aria-label="Zoom in" onclick={zoomIn}><Icon name="zoomIn" size={16} /></button>
      </div>
    {/if}
  </div>

  <span class="t-caption secondary hint">{hint}</span>

  {#if current}
    <section class="card inspector" aria-label="Selected memory">
      <div class="top">
        <span class="dot big" style:background={kindColour(current.type)}></span>
        <div class="stack tight grow">
          <span class="t-headline one-line">{current.title}</span>
          <button type="button" class="path t-caption" title="Show {current.path} in File Explorer" onclick={() => reveal(current.path)}>
            <Icon name="folderOpen" size={12} /><span class="one-line">{current.path}</span>
          </button>
        </div>
        <div class="actions">
          <Button icon="linkAdd" title="Add, redirect or remove a link from this memory" onclick={() => (action = "Edit Connections")}>Connect</Button>
          <Button icon="list" title="Read and edit the sections and statements inside this memory" onclick={() => openSection(current.path, null)}
            >Contents</Button
          >
          <Menu items={moreMenu} label="More" title="More actions" align="right" triggerClass="more-trigger">
            {#snippet trigger()}<span class="more"><Icon name="more" size={16} />More</span>{/snippet}
          </Menu>
        </div>
      </div>
      {#if !outgoing.length && !incoming.length}
        <span class="t-caption secondary">No links yet. Choose Connect to link this memory, or Add Branch to grow one from it.</span>
      {/if}
      {@render linkRow("Links to", "linksTo", outgoing)}
      {@render linkRow("Linked from", "linkedFrom", incoming)}
      {#key current.path}
        <OutlinePreview path={current.path} open={(heading) => openSection(current.path, heading)} />
      {/key}
    </section>
  {/if}

  {#if notice}
    <div class="notice t-caption">
      <span class:tint={!queued} class:secondary={queued}><Icon name={queued ? "inbox" : "check"} size={14} /></span>
      <span class="selectable">{notice}</span>
      {#if queued}<button type="button" class="linkish" onclick={() => brain.go("review")}>Open Review Queue</button>{/if}
      <span class="spacer"></span>
      <button type="button" class="close" title="Dismiss" aria-label="Dismiss" onclick={() => (notice = "")}><Icon name="dismiss" size={12} /></button>
    </div>
  {/if}
</div>

{#if outline}
  <MemoryOutline note={outline.note} initialSection={outline.heading} onclose={() => (outline = null)} />
{/if}
{#if action}
  <AtlasEditor operation={action} note={current} onclose={() => (action = null)} onsaved={(staged, path) => saved(staged, path)} />
{/if}

<style>
  .atlas {
    display: flex;
    flex-direction: column;
    gap: 14px;
    height: 100%;
    min-width: 360px;
    padding: 20px;
    overflow: hidden;
  }
  h1 {
    margin: 0;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .tight {
    gap: 2px;
    min-width: 0;
  }
  .numbers {
    font-variant-numeric: tabular-nums;
  }
  .controls {
    display: flex;
  }
  .picker {
    width: 100%;
    max-width: 420px;
  }
  .canvas {
    position: relative;
    flex: 1;
    min-height: 220px;
    border-radius: var(--r-card);
    border: 1px solid var(--hairline);
    background: var(--surface);
    overflow: hidden;
  }
  .canvas.list {
    background: transparent;
    border-color: transparent;
  }
  .over {
    position: absolute;
    inset: 0;
    height: auto;
  }
  .pill {
    position: absolute;
    display: flex;
    align-items: center;
    background: color-mix(in srgb, var(--surface-high) 82%, transparent);
    backdrop-filter: blur(16px);
    border: 1px solid var(--hairline);
    border-radius: 999px;
  }
  .no-links {
    top: 52px;
    left: 50%;
    transform: translateX(-50%);
    padding: 8px 14px;
    white-space: nowrap;
    pointer-events: none;
  }
  .legend {
    top: 12px;
    left: 12px;
    gap: 12px;
    padding: 7px 12px;
    max-width: calc(100% - 24px);
    overflow: hidden;
    white-space: nowrap;
  }
  .item {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .divider {
    width: 1px;
    height: 12px;
    background: var(--hairline);
  }
  .arrow {
    color: var(--primary);
    font-weight: 600;
  }
  .zoom {
    right: 12px;
    bottom: 12px;
    gap: 2px;
    padding: 5px;
  }
  .zoom button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 24px;
    border: none;
    border-radius: 999px;
    background: none;
    color: var(--text);
  }
  .zoom button:hover {
    background: var(--secondary-container);
  }
  .hint {
    margin-top: -6px;
    padding: 0 4px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .inspector {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
    flex: none;
    max-height: 45%;
    overflow: auto;
  }
  .top {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 999px;
  }
  .dot.big {
    width: 10px;
    height: 10px;
    margin-top: 6px;
  }
  .dot.small {
    width: 6px;
    height: 6px;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .one-line {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .path,
  .linkish {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    max-width: 100%;
    padding: 0;
    border: none;
    background: none;
    color: var(--primary);
    font: inherit;
    text-align: left;
  }
  .path:hover,
  .linkish:hover {
    text-decoration: underline;
  }
  .actions {
    display: flex;
    gap: 6px;
    flex: none;
  }
  .more {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .link-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .link-title {
    flex: none;
    width: 74px;
    font-weight: 600;
  }
  .chips {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .link-chip {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    max-width: 220px;
    padding: 2px 10px;
    border: 1px solid var(--control-stroke);
    border-radius: var(--r-control);
    background: var(--surface-high);
    color: inherit;
    font: inherit;
    font-size: 12px;
  }
  .link-chip:hover {
    background: var(--secondary-container);
  }
  .tint {
    color: var(--primary);
    display: inline-flex;
  }
  .notice {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 4px;
  }
  .notice .secondary {
    display: inline-flex;
  }
  .close {
    display: inline-flex;
    padding: 4px;
    border: none;
    border-radius: var(--r-control);
    background: none;
    color: var(--text-2);
  }
  .close:hover {
    background: var(--secondary-container);
  }
</style>
