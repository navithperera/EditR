<script lang="ts">
  // A draft EditR couldn't save, usually because the file changed underneath it: keep editing,
  // copy it, merge it with the file as it is now, or discard it. As the Mac's Recover dialog.
  import { brain, type NoteDocument } from "../lib/brain.svelte";
  import { engine, message } from "../lib/bridge";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";

  let { doc }: { doc: NoteDocument } = $props();

  let disk = $state<string | null | undefined>(undefined);
  let merged = $state("");

  const close = () => (brain.recovering = null);
  async function snapshot() {
    return (await engine<{ raw: string | null }>(["note", "snapshot", "--path", doc.path, ...doc.scope])).raw;
  }
  async function startMerge() {
    try {
      disk = await snapshot();
      merged = doc.text;
    } catch (error) {
      brain.error = message(error);
    }
  }
  async function saveMerge() {
    doc.rebase(disk ?? null, merged);
    close();
    await doc.save();
    if (!doc.dirty) await doc.load(doc.path);
  }
  async function discard() {
    try {
      const raw = await snapshot();
      doc.rebase(raw, raw ?? "");
    } catch {
      /* keep what was last saved */
    }
    doc.discard();
    close();
    await doc.load(doc.path);
  }
</script>

{#if disk === undefined}
  <Dialog label="Unsaved draft" onclose={close} width={480}>
    <h2 class="t-title3">Unsaved draft for {doc.path}</h2>
    <p class="selectable">{doc.rejection}</p>
    {#snippet footer()}
      <Button kind="primary" onclick={close}>Keep Editing</Button>
      <Button
        onclick={async () => {
          await brain.copy(doc.text);
          close();
        }}>Copy Draft</Button
      >
      <Button onclick={startMerge}>Reload and Merge…</Button>
      <Button onclick={discard}>Discard Draft</Button>
    {/snippet}
  </Dialog>
{:else}
  <Dialog label="Merge changes" onclose={close} width={560} persistent>
    <h2 class="t-title3">Merge changes to {doc.path}</h2>
    <p>The current file is above. Edit the draft below, then save the merged text.</p>
    <pre class="pane mono scroll selectable">{disk ?? "(File deleted)"}</pre>
    <textarea class="field mono pane" aria-label="Your draft" bind:value={merged}></textarea>
    {#snippet footer()}
      <Button kind="primary" onclick={saveMerge}>Save Merge</Button>
      <Button onclick={close}>Cancel</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  h2 {
    margin: 0 0 8px;
    word-break: break-all;
  }
  .pane {
    height: 140px;
    width: 100%;
    margin: 8px 0 0;
    padding: 8px;
    font-size: 12px;
    white-space: pre-wrap;
    border: 1px solid var(--hairline);
    border-radius: var(--r-field);
    background: var(--paper);
  }
</style>
