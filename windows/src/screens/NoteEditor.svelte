<script lang="ts">
  // One note, editable, as on the Mac: Edit, Split or Preview, saves shortly after you stop
  // typing, and the note's details beside it.
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { untrack } from "svelte";
  import { brain, NoteDocument } from "../lib/brain.svelte";
  import { engine, message } from "../lib/bridge";
  import { when } from "../lib/format";
  import { reorganizer } from "../lib/memoryAI.svelte";
  import { prefs } from "../lib/prefs.svelte";
  import type { NoteRow } from "../lib/types";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Icon from "../components/Icon.svelte";
  import MarkdownInput from "../components/MarkdownInput.svelte";
  import MarkdownPreview from "../components/MarkdownPreview.svelte";
  import Menu, { type MenuItem } from "../components/Menu.svelte";
  import Segmented from "../components/Segmented.svelte";
  import MetaForm from "./MetaForm.svelte";

  let { note }: { note: NoteRow } = $props();

  // An unsaved draft of this note, in this folder, is picked up again rather than lost.
  const doc = untrack(
    () =>
      [...brain.drafts].find((d) => d.path === note.path && d.scope.join() === brain.guardArgs.join()) ?? new NoteDocument(brain),
  );
  let mode = $state(prefs.values.editorMode);
  let expanded = $state(false);
  let confirmDelete = $state(false);
  let restoring = $state<string | null>(null);

  $effect(() => {
    void untrack(() => doc.load(note.path));
    return () => void doc.flush();
  });

  const chips = $derived([doc.meta.status, doc.meta.confidence, ...(doc.meta.tags ?? []), ...(doc.meta.sources ?? [])].filter(Boolean));
  const items: MenuItem[] = $derived([
    { label: "Rename…", icon: "rename", action: () => (brain.sheet = "rename") },
    { label: "Reorganize with AI…", icon: "wand", action: () => void reorganizer.open([note.path]) },
    { label: "Show File in File Explorer", icon: "folderOpen", action: () => reveal() },
    ...(doc.rejection ? [{ label: "Recover Unsaved Draft…", icon: "warning" as const, action: () => (brain.recovering = doc) }] : []),
    "separator",
    { label: "Move to Recycle Bin…", icon: "trash", danger: true, action: () => (confirmDelete = true) },
  ]);

  async function saveDetails(fields: Record<string, unknown>) {
    try {
      const before = doc.text;
      const result = await engine<{ raw: string }>(
        ["notes", "format", "--metadata-json", JSON.stringify(fields), "--content-stdin", ...doc.scope],
        before,
      );
      if (before !== doc.text) throw new Error("Note changed. Apply metadata again.");
      doc.edit(result.raw);
      await doc.save();
      await doc.load(note.path);
    } catch (error) {
      brain.error = message(error);
    }
  }

  async function restore(commit: string) {
    restoring = null;
    await brain.change(["timeline", "revert", "--commit", commit, "--path", note.path, "--base-sha256", await doc.base()], undefined, () =>
      void doc.load(note.path),
    );
  }

  async function remove() {
    confirmDelete = false;
    await brain.change(["notes", "delete", "--path", note.path, "--base-sha256", await doc.base()], undefined, () => {
      doc.discard();
      brain.selection = null;
    });
  }

  function reveal() {
    const root = brain.vault?.path;
    if (root) void revealItemInDir(`${root}\\${note.path.replaceAll("/", "\\")}`);
  }
</script>

{#snippet linksAndHistory()}
  <h2 class="t-headline">Linked from</h2>
  {#each doc.backlinks as link (link.path)}
    <button type="button" class="linkish" onclick={() => brain.openNote(link.path)}>{link.title}</button>
  {:else}
    <span class="t-caption secondary">No other note links here.</span>
  {/each}
  <h2 class="t-headline">Earlier versions</h2>
  {#each doc.history as revision (revision.commit)}
    <Menu
      label={revision.message}
      title={when(revision.timestamp)}
      items={[{ label: "Restore This Version", icon: "timeline", action: () => (restoring = revision.commit) }]}
    >
      {#snippet trigger()}
        <span class="version">
          <span>{revision.message}</span>
          <span class="t-caption2 secondary">{when(revision.timestamp)}</span>
        </span>
      {/snippet}
    </Menu>
  {:else}
    <span class="t-caption secondary">No earlier versions.</span>
  {/each}
{/snippet}

<div class="editor">
  <div class="main">
    <div class="row">
      <h1 class="t-title2 title" title={note.title}>{note.title}</h1>
      <span class="spacer"></span>
      <Menu {items} label="Note actions" title="Rename, reorganize or delete this note" align="right">
        {#snippet trigger()}<Icon name="more" />{/snippet}
      </Menu>
    </div>

    {#if !prefs.values.showInspector}
      <div class="details scroll">
        <button type="button" class="disclosure" aria-expanded={expanded} onclick={() => (expanded = !expanded)}>
          <span class="chevron" class:open={expanded}><Icon name="chevronDown" size={12} /></span>
          Details
        </button>
        {#if expanded}
          <span class="t-caption secondary selectable path">{note.path}</span>
          <div class="chips">
            {#each chips as chip, i (i)}<span class="chip">{chip}</span>{:else}<span class="t-caption secondary">No details yet.</span>{/each}
          </div>
          <div class="stack">{@render linksAndHistory()}</div>
        {/if}
      </div>
    {/if}

    <div class="row controls">
      <div class="modes">
        <Segmented
          label="View"
          value={mode}
          options={[
            { value: "Edit", label: "Edit" },
            { value: "Split", label: "Split" },
            { value: "Preview", label: "Preview" },
          ]}
          onchange={(value) => (mode = value)}
        />
      </div>
      <span class="spacer"></span>
      <Button disabled={!doc.dirty} title="Save now (Ctrl+S)" onclick={() => void doc.save()}>{doc.saving ? "Saving…" : "Save"}</Button>
    </div>
    {#if doc.rejection}
      <div><Button kind="primary" icon="warning" onclick={() => (brain.recovering = doc)}>Recover Unsaved Draft…</Button></div>
    {/if}

    <div class="panes" class:split={mode === "Split"}>
      {#if mode !== "Preview"}
        <MarkdownInput
          value={doc.text}
          oninput={(text) => doc.edit(text)}
          size={prefs.values.editorSize}
          monospaced={prefs.values.editorFont === "Monospaced"}
          disabled={!doc.loaded}
        />
      {/if}
      {#if mode !== "Edit"}
        <div class="preview-pane"><MarkdownPreview raw={doc.text} /></div>
      {/if}
    </div>
  </div>

  {#if prefs.values.showInspector}
    <aside class="inspector scroll" aria-label="Note details">
      <h2 class="t-headline">About this note</h2>
      <Button icon="folderOpen" onclick={reveal}>Show File in File Explorer</Button>
      <span class="t-caption secondary selectable path">{note.path}</span>
      {#key doc.loaded}
        <MetaForm initial={doc.meta} apply={saveDetails} />
      {/key}
      <hr />
      {@render linksAndHistory()}
    </aside>
  {/if}
</div>

{#if confirmDelete}
  <Dialog label="Move this note to the Recycle Bin" onclose={() => (confirmDelete = false)} width={420}>
    <h2 class="t-title3">Move this note to the Recycle Bin?</h2>
    <p>{note.path} moves to the Recycle Bin. You can also bring it back from the Timeline.</p>
    {#snippet footer()}
      <Button kind="primary" onclick={remove}>Move to Recycle Bin</Button>
      <Button onclick={() => (confirmDelete = false)}>Cancel</Button>
    {/snippet}
  </Dialog>
{/if}

{#if restoring}
  {@const commit = restoring}
  <Dialog label="Restore this version" onclose={() => (restoring = null)} width={420}>
    <h2 class="t-title3">Restore this version?</h2>
    <p>The note goes back to how it was then. The version you have now stays in its history.</p>
    {#snippet footer()}
      <Button kind="primary" onclick={() => restore(commit)}>Restore</Button>
      <Button onclick={() => (restoring = null)}>Cancel</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .editor {
    display: flex;
    height: 100%;
    min-height: 0;
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 16px;
  }
  .title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .details .path {
    display: block;
    margin: 4px 0 0 18px;
  }
  .details .stack {
    margin: 8px 0 0 18px;
  }
  .disclosure {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 0;
    border: none;
    background: none;
  }
  .chevron {
    display: inline-flex;
    transform: rotate(-90deg);
    transition: transform var(--ease);
  }
  .chevron.open {
    transform: none;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 6px 0 2px 18px;
  }
  .details {
    max-height: 40%;
    flex-shrink: 0;
  }
  .controls {
    flex-wrap: wrap;
  }
  .modes {
    max-width: 100%;
    width: 240px;
  }
  .panes {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1fr;
    gap: 8px;
  }
  .panes.split {
    grid-template-columns: 1fr 1fr;
  }
  .preview-pane {
    min-height: 0;
    border-radius: var(--r-card);
    border: 1px solid var(--hairline);
  }
  .inspector {
    flex: none;
    width: 280px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 12px;
    padding: 16px;
    border-left: 1px solid var(--hairline);
  }
  .inspector h2 {
    margin: 0;
  }
  .inspector hr {
    align-self: stretch;
  }
  .path {
    word-break: break-all;
  }
  .linkish {
    padding: 0;
    border: none;
    background: none;
    color: var(--primary);
    text-align: left;
  }
  .linkish:hover {
    text-decoration: underline;
  }
  .version {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    text-align: left;
  }
</style>
