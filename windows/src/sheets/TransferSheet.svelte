<script lang="ts">
  // Add or Replace, always as: read the other computer's notes into memory, show the preview,
  // then apply only what the owner confirms. Replacing also asks for the other computer's name,
  // typed. A port of TransferSheet in macos/EditR/Views/OtherMac.swift.
  import { brain } from "../lib/brain.svelte";
  import { companion, engine, message, type LinkedComputer } from "../lib/bridge";
  import { count } from "../lib/format";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Icon from "../components/Icon.svelte";

  let { link, replace, level, onclose }: { link: LinkedComputer; replace: boolean; level: string; onclose: () => void } = $props();

  interface Preview {
    new_notes?: string[];
    merged?: { path: string; statements: number }[];
    statements?: number;
    removed?: string[];
    changed?: number;
    fingerprint?: string;
  }
  let notes = $state<{ path: string; raw: string }[]>([]);
  let preview = $state<Preview | null>(null);
  let problem = $state("");
  let review = $state(true);
  let typed = $state("");
  let understood = $state(false);
  let result = $state<string | null>(null);
  let backup = $state<string | null>(null);
  let working = $state(false);

  const blocked = $derived(replace && level !== "private");
  const payload = $derived(JSON.stringify({ source: link.name, notes }));
  const changed = $derived(preview?.changed ?? 0);
  const ready = $derived(
    !working && changed > 0 && (replace ? typed === link.name && understood : review || understood),
  );

  $effect(() => {
    if (!blocked) void load();
  });
  $effect(() => {
    void review;
    understood = false;
  });

  async function load() {
    try {
      notes = await companion.linkNotes(link.id, null);
      preview = await engine<Preview>(["transfer", replace ? "preview-replace" : "preview-import", "--content-stdin", ...brain.guardArgs], payload);
    } catch (error) {
      problem = message(error);
    }
  }

  async function apply() {
    if (!preview?.fingerprint || !ready) return;
    working = true;
    problem = "";
    try {
      const args = ["transfer", replace ? "replace" : "import", "--confirm", preview.fingerprint, "--content-stdin"];
      if (!replace && review) args.push("--review", "true");
      const r = await engine<{ backup?: { id?: string } | null; proposals?: number }>([...args, ...brain.guardArgs], payload);
      backup = r.backup?.id ?? null;
      result = replace
        ? `This PC now has ${link.name}'s memories. The old ones are backed up for 30 days.`
        : review
          ? `${count(r.proposals ?? 0, "change")} wait in the Review Queue.`
          : "Added. Undo works for 7 days.";
      await brain.refresh();
    } catch (error) {
      problem = message(error);
    } finally {
      working = false;
    }
  }

  async function undo() {
    if (!backup) return;
    working = true;
    try {
      await engine(["reorganize", "revert", "--id", backup, ...brain.guardArgs]);
      result = "Undone: this PC's memories are as they were.";
      backup = null;
      await brain.refresh();
    } catch (error) {
      problem = message(error);
    } finally {
      working = false;
    }
  }
</script>

<Dialog label={replace ? "Replace This PC's Memories" : `Add Memories from ${link.name}`} width={540} persistent={working} {onclose}>
  <div class="stack sheet">
    <h2 class="t-title2">{replace ? "Replace This PC's Memories" : `Add Memories from ${link.name}`}</h2>
    {#if result}
      <p class="row good"><Icon name="approve" size={16} />{result}</p>
    {:else if blocked}
      <p class="row">
        <Icon name="lock" size={16} />{link.name} doesn't share its private memories with this PC, so replacing would lose them. On {link.name}, open Settings
        › Devices and set this PC to Everything, including private. Then try again.
      </p>
    {:else if preview}
      {@const added = preview.new_notes?.length ?? 0}
      {@const removed = preview.removed?.length ?? 0}
      <div class="stack summary">
        {#if changed === 0}
          <p class="row"><Icon name="approve" size={16} />{replace ? "This PC's memories already match." : "This PC already has all of these memories."}</p>
        {:else if replace}
          <p class="row"><Icon name="download" size={16} />{count(notes.length, "memory", "memories")} come from {link.name}</p>
          <p class="row"><Icon name="edit" size={16} />{changed - removed - added} here change, {added} are new</p>
          <p class="row" class:danger={removed > 0} class:secondary={removed === 0}>
            <Icon name="trash" size={16} />{count(removed, "memory", "memories")} only on this PC {removed === 1 ? "is" : "are"} removed
          </p>
        {:else}
          <p class="row"><Icon name="add" size={16} />{count(added, "new memory", "new memories")}</p>
          <p class="row">
            <Icon name="list" size={16} />{count(preview.statements ?? 0, "statement")} added to {count(preview.merged?.length ?? 0, "memory", "memories")} you have
          </p>
          <p class="t-caption secondary">Nothing here is removed or rewritten: only what this PC lacks is added, with its sources.</p>
        {/if}
      </div>
      {#if replace}
        <label class="t-callout" for="typed">To make sure this is what you want, type “{link.name}”:</label>
        <input id="typed" class="field" placeholder={link.name} bind:value={typed} />
        <label class="check">
          <input type="checkbox" bind:checked={understood} />
          I understand every memory on this PC will be replaced. A backup is kept for 30 days, and Undo puts everything back.
        </label>
      {:else}
        <div class="stack choices" role="radiogroup" aria-label="Apply">
          <label class="check"><input type="radio" name="apply" value={true} bind:group={review} />Send to the Review Queue (nothing changes until I approve)</label>
          <label class="check"><input type="radio" name="apply" value={false} bind:group={review} />Add now (Undo for 7 days)</label>
        </div>
        {#if !review}
          <label class="check"><input type="checkbox" bind:checked={understood} />I've checked what will be added, and want it on this PC now</label>
        {/if}
      {/if}
    {:else if !problem}
      <p class="secondary">Reading {link.name}'s memories…</p>
    {/if}
    {#if problem}
      <p class="row warn selectable"><Icon name="warning" size={16} />{problem}</p>
    {/if}
  </div>

  {#snippet footer()}
    {#if result}
      {#if backup}<Button icon="reload" disabled={working} onclick={undo}>Undo</Button>{/if}
      <Button kind="primary" onclick={onclose}>Done</Button>
    {:else if blocked}
      <Button kind="primary" onclick={onclose}>OK</Button>
    {:else}
      <Button disabled={working} onclick={onclose}>{preview ? "Cancel" : "Close"}</Button>
      {#if preview}
        <span class:destructive={replace}>
          <Button kind="primary" disabled={!ready} onclick={apply}>{replace ? "Replace Memories" : review ? "Send for Review" : "Add Memories"}</Button>
        </span>
      {/if}
    {/if}
  {/snippet}
</Dialog>

<style>
  .sheet {
    gap: 12px;
  }
  h2,
  p {
    margin: 0;
  }
  .row {
    gap: 8px;
    align-items: flex-start;
  }
  .summary {
    gap: 6px;
  }
  .choices {
    gap: 6px;
  }
  .check {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .good {
    color: #2ea043;
  }
  .danger {
    color: var(--danger);
  }
  .warn {
    color: var(--caution);
  }
  .destructive :global(.button.primary) {
    background: var(--danger);
    border-color: var(--danger);
  }
</style>
