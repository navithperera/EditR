<script lang="ts">
  // The List view, new on Windows and taken from EditR for Android's AtlasList: chips for each
  // kind of memory, and under All the map's categories first, then every memory, newest first.
  import { brain } from "../../lib/brain.svelte";
  import { engine, message } from "../../lib/bridge";
  import { kindName, kinds } from "../../lib/atlas/geometry";
  import type { MapNode } from "../../lib/atlas/map";
  import { count, when } from "../../lib/format";
  import { kindColour } from "../../lib/theme";
  import Icon from "../Icon.svelte";

  let {
    selection,
    select,
    openSection,
  }: {
    selection: string | null;
    select: (path: string) => void;
    openSection: (path: string, heading: string | null) => void;
  } = $props();

  let kind = $state<string | null>(null);
  let nodes = $state<MapNode[]>([]);
  let expanded = $state<Record<string, boolean>>({});

  $effect(() => {
    void brain.notes;
    engine<MapNode[]>(["map", "read", ...brain.guardArgs]).then(
      (fresh) => (nodes = fresh),
      (error) => (brain.error = message(error)),
    );
  });

  const shown = $derived(
    brain.notes.filter((n) => kind === null || n.type === kind).sort((a, b) => (b.updated ?? "").localeCompare(a.updated ?? "")),
  );
  const noteTotal = (n: MapNode): number => n.notes.length + n.children.reduce((sum, c) => sum + noteTotal(c), 0);
  const statementTotal = (n: MapNode): number => n.statements.reduce((sum, g) => sum + g.count, 0) + n.children.reduce((sum, c) => sum + statementTotal(c), 0);
  function totals(n: MapNode) {
    const parts = [noteTotal(n) ? count(noteTotal(n), "note") : "", statementTotal(n) ? count(statementTotal(n), "statement") : ""].filter(Boolean);
    return parts.length ? parts.join(" · ") : "Empty";
  }
  const fileName = (path: string) => (path.split("/").pop() ?? path).replace(/\.md$/, "");
</script>

{#snippet branch(node: MapNode, depth: number)}
  {#each node.statements as g (g.path + g.section + (g.sub ?? ""))}
    <button type="button" class="line" style:padding-left="{16 + depth * 16}px" onclick={() => openSection(g.path, g.section || null)}>
      <span class="dot" style:background={kindColour(g.path.startsWith("profile") ? "profile" : "knowledge")}></span>
      <span class="stack tight grow">
        <span class="one-line">{g.sub || g.section || node.name}</span>
        <span class="t-caption secondary">{count(g.count, "statement")} in {fileName(g.path)}</span>
      </span>
      <Icon name="chevronDown" size={12} />
    </button>
  {/each}
  {#each node.notes as n (n.path)}
    <button type="button" class="line" class:selected={selection === n.path} style:padding-left="{16 + depth * 16}px" onclick={() => select(n.path)}>
      <span class="dot" style:background={kindColour(n.kind)}></span>
      <span class="one-line grow">{n.title}</span>
    </button>
  {/each}
  {#each node.children as child (child.name)}
    <div class="eyebrow sub" style:padding-left="{16 + depth * 16}px">{child.name}</div>
    {@render branch(child, depth + 1)}
  {/each}
{/snippet}

<div class="atlas-list">
  <div class="chips" role="tablist" aria-label="Kind of memory">
    {#each [null, ...kinds] as k (k ?? "all")}
      <button
        type="button"
        role="tab"
        class="chip filter"
        class:on={kind === k}
        aria-selected={kind === k}
        style:--tint={k ? kindColour(k) : "var(--primary)"}
        onclick={() => (kind = k)}>{k ? kindName(k) : "All"}</button
      >
    {/each}
  </div>

  <div class="pages scroll">
    {#if kind === null && nodes.length}
      <div class="eyebrow">Categories</div>
      {#each nodes as node (node.name)}
        <div class="card category">
          <button type="button" class="category-head" aria-expanded={!!expanded[node.name]} onclick={() => (expanded[node.name] = !expanded[node.name])}>
            <span class="stack tight grow">
              <span class="t-headline">{node.name}</span>
              <span class="t-caption secondary">{totals(node)}</span>
            </span>
            <span class="chevron" class:open={expanded[node.name]}><Icon name="chevronDown" size={16} /></span>
          </button>
          {#if expanded[node.name]}{@render branch(node, 0)}{/if}
        </div>
      {/each}
      <div class="eyebrow">All memories</div>
    {/if}
    {#if !shown.length}
      <div class="empty"><strong>No memories here yet</strong></div>
    {/if}
    {#each shown as n (n.path)}
      <button type="button" class="card memory" class:selected={selection === n.path} onclick={() => select(n.path)}>
        <span class="dot big" style:background={kindColour(n.type)}></span>
        <span class="stack tight grow">
          <span class="t-headline one-line">{n.title}</span>
          {#if n.summary}<span class="t-caption secondary clamp">{n.summary}</span>{/if}
        </span>
        {#if n.updated}<span class="t-caption secondary">{when(n.updated)}</span>{/if}
      </button>
    {/each}
  </div>
</div>

<style>
  .atlas-list {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 12px 16px 10px;
  }
  .filter {
    border: 1px solid var(--hairline);
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 13px;
    padding: 3px 12px;
  }
  .filter.on {
    border-color: var(--tint);
    background: color-mix(in srgb, var(--tint) 18%, transparent);
  }
  .pages {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 0 16px 16px;
  }
  .eyebrow {
    padding: 4px 4px 0;
  }
  .eyebrow.sub {
    padding-top: 12px;
    padding-bottom: 2px;
    border-top: 1px solid var(--hairline);
  }
  .card {
    flex: none;
  }
  .category {
    padding: 0;
    overflow: hidden;
  }
  .category-head,
  .line,
  .memory {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    border: none;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
  }
  .category-head {
    padding: 14px 16px;
  }
  .line {
    gap: 10px;
    padding-top: 10px;
    padding-bottom: 10px;
    padding-right: 16px;
    border-top: 1px solid var(--hairline);
  }
  .category-head:hover,
  .line:hover,
  .line.selected {
    background: var(--secondary-container);
  }
  .memory {
    background: var(--surface);
    border: 1px solid var(--hairline);
    padding: 12px 14px;
  }
  .memory:hover {
    border-color: color-mix(in srgb, var(--text) 25%, transparent);
  }
  .memory.selected {
    border-color: var(--primary);
    box-shadow: inset 0 0 0 1px var(--primary);
  }
  .chevron {
    display: inline-flex;
    color: var(--text-2);
    transition: transform var(--ease);
  }
  .chevron.open {
    transform: rotate(180deg);
  }
  .line :global(.icon:last-child) {
    transform: rotate(-90deg);
    color: var(--text-2);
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
  }
  .tight {
    gap: 1px;
    min-width: 0;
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
  .clamp {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .empty {
    height: auto;
    padding: 40px 0;
  }
</style>
