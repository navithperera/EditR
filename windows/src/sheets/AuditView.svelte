<script lang="ts">
  // Check Memories: problems EditR found, projects not updated lately, and fixes it can stage.
  import { brain } from "../lib/brain.svelte";
  import { findingLabel } from "../lib/format";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Icon from "../components/Icon.svelte";

  const close = () => (brain.sheet = null);
  function open(path: string) {
    brain.openNote(path);
    brain.sheet = null;
  }
</script>

<Dialog label="Memory check" onclose={close} width={560}>
  <div class="stack audit">
    <h2 class="t-title">Memory check</h2>
    {#if !brain.findings.length}<p>No problems found.</p>{/if}
    <div class="findings scroll">
      {#each brain.findings as finding, i (i)}
        <button type="button" class="finding" onclick={() => open(finding.path)}>
          <span class="chip t-caption">{findingLabel(finding.kind)}</span>
          <span class="stack tight">
            <span class="mono t-caption">{finding.path}{finding.line ? `:${finding.line}` : ""}</span>
            <span>{finding.message}</span>
          </span>
          {#if finding.fixable}<span class="spacer"></span><span title="Can be fixed automatically"><Icon name="wand" /></span>{/if}
        </button>
      {/each}
    </div>
    <h3 class="t-headline">Projects not updated in a month</h3>
    {#if !brain.stale.length}<p>Every active project was updated recently.</p>{/if}
    {#each brain.stale as note (note.path)}
      <div><Button kind="link" onclick={() => open(note.path)}>{note.title} · {note.updated}</Button></div>
    {/each}
    {#if brain.status}<p class="t-caption secondary selectable">{brain.status}</p>{/if}
  </div>
  {#snippet footer()}
    <Button icon="wand" disabled={!brain.findings.some((f) => f.fixable)} onclick={() => void brain.audit(true)}>Suggest Fixes</Button>
    <span class="spacer"></span>
    <Button kind="primary" onclick={close}>Done</Button>
  {/snippet}
</Dialog>

<style>
  .audit h2,
  .audit h3,
  .audit p {
    margin: 0;
  }
  .findings {
    max-height: 320px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .finding {
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 4px;
    border: none;
    background: none;
    border-radius: var(--r-control);
    text-align: left;
  }
  .finding:hover {
    background: var(--secondary-container);
  }
  .tight {
    gap: 0;
  }
</style>
