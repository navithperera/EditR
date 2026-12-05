<script lang="ts">
  // A memory's contents: its sections and the statements in each, to read, add, edit, move and
  // remove. A port of MemoryOutline in macos/EditR/Views/MemoryOutline.swift. Changes go through
  // `outline edit`, so in approval mode they wait in the Review Queue.
  import { brain } from "../lib/brain.svelte";
  import { message } from "../lib/bridge";
  import { local } from "../lib/local.svelte";
  import { editOutline, readOutline, type OutlineChange, type OutlineData } from "../lib/atlas/outline";
  import type { NoteRow } from "../lib/types";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Icon from "../components/Icon.svelte";
  import Menu, { type MenuItem } from "../components/Menu.svelte";
  import ProvenanceLine from "../components/atlas/ProvenanceLine.svelte";

  let { note, initialSection, onclose }: { note: NoteRow; initialSection: string | null; onclose: () => void } = $props();

  let data = $state<OutlineData | null>(null);
  // svelte-ignore state_referenced_locally
  let chosen = $state(initialSection ?? "");
  let edit = $state<OutlineChange | null>(null);
  let draft = $state("");
  let issue = $state("");
  let busy = $state(false);
  /** Sections Phi-4-mini suggests for statements in Overview, by position, until applied. */
  let suggested = $state<Record<string, string>>({});
  const suggestions = $derived(
    Object.keys(suggested)
      .map(Number)
      .sort((a, b) => a - b),
  );
  const opening = $derived(data?.groups.find((g) => g.heading === null));
  const direct = $derived(brain.mode === "direct");
  const group = $derived(data?.groups.find((g) => (g.heading ?? "") === chosen));

  function begin(change: OutlineChange, text = "") {
    edit = change;
    draft = text;
    issue = "";
  }

  async function load() {
    try {
      const value = await readOutline(note.path);
      data = value;
      const wanted = chosen.trim().toLowerCase();
      chosen = value.groups.map((g) => g.heading).find((h): h is string => !!h && h.toLowerCase() === wanted) ?? "";
      issue = "";
    } catch (error) {
      issue = message(error);
    }
  }
  $effect(() => void load());

  async function save(ops: OutlineChange[]) {
    if (busy || !data) return;
    busy = true;
    try {
      await editOutline(note.path, ops, data.version);
      edit = null;
      issue = "";
      const first = ops[0];
      if (first && (first.op === "add_section" || first.op === "rename_section")) chosen = first.heading ?? "";
      await load();
      await brain.refresh();
    } catch (error) {
      issue = message(error);
    } finally {
      busy = false;
    }
  }

  async function suggest(statements: string[]) {
    if (busy) return;
    if (!local.ready) return local.openSettings();
    busy = true;
    try {
      suggested = await local.suggestSections(statements, note.path === "profile/preferences.md");
      issue = Object.keys(suggested).length ? "" : "No clear section matches. You can move a statement using its menu.";
    } catch (error) {
      issue = message(error);
    } finally {
      busy = false;
    }
  }
  async function moveSuggested() {
    // Each move takes a statement out of Overview, so later positions shift down by one.
    const moves: OutlineChange[] = suggestions.map((index, moved) => ({ op: "move", section: null, index: index - moved, to_section: suggested[index] }));
    await save(moves);
    if (!issue) suggested = {};
  }

  function apply() {
    if (!edit) return;
    const next = { ...edit };
    if (next.op === "add_section" || next.op === "rename_section") next.heading = draft.trim();
    if (next.op === "add" || next.op === "edit") next.text = draft.trim();
    void save([next]);
  }

  const sectionMenu: MenuItem[] = $derived([
    { label: "Rename…", icon: "rename", action: () => begin({ op: "rename_section", section: chosen }, chosen) },
    { label: "Move Up", icon: "arrowUp", action: () => void save([{ op: "move_section", section: chosen, offset: -1 }]) },
    { label: "Move Down", icon: "arrowDown", action: () => void save([{ op: "move_section", section: chosen, offset: 1 }]) },
    "separator",
    { label: "Remove Heading…", icon: "trash", action: () => begin({ op: "remove_section", section: chosen }) },
  ]);

  function statementMenu(heading: string | null, index: number, text: string): MenuItem[] {
    const others = (data?.groups ?? []).filter((g) => g.heading !== heading);
    return [
      { label: "Edit Statement…", icon: "edit", action: () => begin({ op: "edit", section: heading, index }, text) },
      ...(others.length ? (["separator"] as MenuItem[]) : []),
      ...others.map(
        (dest): MenuItem => ({
          label: `Move to ${dest.heading ?? "Overview"}`,
          icon: "branch",
          action: () => void save([{ op: "move", section: heading, index, to_section: dest.heading }]),
        }),
      ),
      "separator",
      { label: "Remove Statement…", icon: "trash", danger: true, action: () => begin({ op: "remove", section: heading, index }, text) },
    ];
  }

  /** The change field takes the keyboard as it appears. */
  const focus = (node: HTMLInputElement) => node.focus();

  function pick(heading: string) {
    chosen = heading;
    edit = null;
  }
</script>

<Dialog label="Contents of {note.title}" width={720} persistent={busy} {onclose}>
  <div class="head">
    <div class="stack tight">
      <h2 class="t-title2">{note.title}</h2>
      <span class="t-caption secondary">{data?.pending ? "Working copy · pending review" : note.path}</span>
    </div>
    {#if busy}<span class="spinner" role="status" aria-label="Saving"></span>{/if}
  </div>

  <div class="split" class:locked={busy || edit !== null}>
    <div class="sections">
      <span class="t-headline">Sections</span>
      <div class="list scroll" role="listbox" aria-label="Sections">
        {#each data?.groups ?? [] as g (g.heading)}
          {@const key = g.heading ?? ""}
          <button type="button" class="row-item" class:selected={key === chosen} role="option" aria-selected={key === chosen} onclick={() => pick(key)}>
            <span class="title">{g.heading ?? "Overview"}</span>
            <span class="secondary">{g.statements.length}</span>
          </button>
        {/each}
      </div>
      <Button icon="add" onclick={() => begin({ op: "add_section" })}>Add Section…</Button>
    </div>

    <div class="statements">
      <div class="row">
        <span class="t-headline grow">{chosen || "Overview"}</span>
        {#if chosen}
          <Menu items={sectionMenu} label="Section" align="right">
            {#snippet trigger()}<span class="menu-label">Section <Icon name="chevronDown" size={12} /></span>{/snippet}
          </Menu>
        {/if}
      </div>
      {#if group}
        <div class="cards scroll">
          {#each group.statements as statement, i (i)}
            <div class="card statement">
              <div class="stack tight grow">
                <span class="selectable">{statement.text}</span>
                {#if statement.tag}
                  <ProvenanceLine tag={statement.tag} evidence={statement.evidence ?? []} />
                {:else if statement.source}
                  <span class="t-caption secondary">{statement.source}</span>
                {/if}
              </div>
              <Menu items={statementMenu(group.heading, i, statement.text)} label="Statement" title="Edit, move or remove this statement" align="right">
                {#snippet trigger()}<Icon name="more" />{/snippet}
              </Menu>
            </div>
          {/each}
        </div>
        <div class="row">
          <Button icon="add" onclick={() => begin({ op: "add", section: group.heading })}>Add Statement…</Button>
          {#if group.heading === null && group.statements.length && ["profile/core.md", "profile/preferences.md"].includes(note.path)}
            <Button
              icon="sparkle"
              disabled={busy || edit !== null || suggestions.length > 0}
              title={local.ready ? `${local.name} suggests a section for each statement, on this PC.` : `Suggest Sections uses ${local.name}, EditR's AI on this PC.`}
              onclick={() => void suggest(group.statements.map((s) => s.text))}>Suggest Sections…</Button
            >
          {/if}
        </div>
      {/if}
    </div>
  </div>

  {#if suggestions.length && opening}
    <div class="change">
      <strong>Suggested sections</strong>
      <div class="suggested scroll">
        {#each suggestions as index (index)}
          {#if opening.statements[index]}
            <span class="selectable">{suggested[index][0].toUpperCase() + suggested[index].slice(1)} · {opening.statements[index].text}</span>
          {/if}
        {/each}
      </div>
      <div class="row end">
        <Button disabled={busy} onclick={() => (suggested = {})}>Cancel</Button>
        <Button kind="primary" disabled={busy} onclick={() => void moveSuggested()}>{direct ? "Apply Moves" : "Stage Moves"}</Button>
      </div>
    </div>
  {/if}

  {#if edit}
    {@const op = edit.op}
    <div class="change">
      {#if op === "remove_section"}
        <p>Remove this heading and keep its statements in Overview?</p>
      {:else if op === "remove"}
        <strong>Remove this statement?</strong>
        <p class="clamp">{draft}</p>
      {:else}
        <form id="outline-change" onsubmit={(e) => (e.preventDefault(), apply())}>
          <input class="field" use:focus aria-label={op.includes("section") ? "Section name" : "Statement"} placeholder={op.includes("section") ? "Section name" : "Statement"} bind:value={draft} />
        </form>
      {/if}
      <div class="row end">
        <Button onclick={() => (edit = null)}>Cancel Change</Button>
        <Button kind="primary" disabled={busy || (!op.startsWith("remove") && !draft.trim())} onclick={apply}>{direct ? "Apply Change" : "Stage Change"}</Button>
      </div>
    </div>
  {/if}

  {#if data && (data.related.length || data.history.length)}
    <details>
      <summary>Related links and history</summary>
      <div class="meta scroll selectable">{[...data.related, ...data.history].join("\n")}</div>
    </details>
  {/if}

  {#if issue}
    <div class="row">
      <span class="error selectable grow">{issue}</span>
      <Button icon="reload" onclick={() => ((edit = null), void load())}>Reload</Button>
    </div>
  {/if}

  {#snippet footer()}
    <Button kind="primary" disabled={busy} onclick={onclose}>Done</Button>
  {/snippet}
</Dialog>

<style>
  .suggested {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 110px;
  }
  h2 {
    margin: 0;
  }
  .head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 12px;
  }
  .tight {
    gap: 2px;
    min-width: 0;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .split {
    display: grid;
    grid-template-columns: 180px 1fr;
    gap: 16px;
    height: 330px;
  }
  .locked {
    opacity: 0.6;
    pointer-events: none;
  }
  .sections,
  .statements {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
  }
  .sections {
    padding-right: 12px;
    border-right: 1px solid var(--hairline);
  }
  .list {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .row-item {
    position: relative;
    display: flex;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    padding: 6px 10px;
    text-align: left;
    border: none;
    border-radius: var(--r-control);
    background: none;
    font: inherit;
    color: inherit;
  }
  .row-item:hover,
  .row-item.selected {
    background: var(--secondary-container);
  }
  :global([data-style="native"]) .row-item.selected::before {
    content: "";
    position: absolute;
    left: 0;
    top: 50%;
    width: 3px;
    height: 16px;
    margin-top: -8px;
    border-radius: 2px;
    background: var(--primary);
  }
  :global([data-style="bloom"]) .row-item.selected {
    background: var(--primary-container);
    color: var(--on-primary-container);
  }
  .row-item .title {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .cards {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .statement {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 9px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .end {
    justify-content: flex-end;
  }
  .menu-label {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .change {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--hairline);
  }
  .change p {
    margin: 0;
  }
  .clamp {
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  details {
    margin-top: 12px;
  }
  summary {
    cursor: default;
  }
  .meta {
    max-height: 80px;
    margin-top: 6px;
    white-space: pre-wrap;
  }
  .error {
    color: var(--danger);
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
</style>
