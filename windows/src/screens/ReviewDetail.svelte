<script lang="ts">
  // One proposed change: what an AI wants to change, before you approve it.
  import { untrack } from "svelte";
  import { brain } from "../lib/brain.svelte";
  import { engine, message } from "../lib/bridge";
  import type { Difference, Proposal } from "../lib/types";
  import Activity from "../components/Activity.svelte";
  import Button from "../components/Button.svelte";
  import DiffLines from "../components/DiffLines.svelte";
  import Icon from "../components/Icon.svelte";
  import Segmented from "../components/Segmented.svelte";

  let { proposal }: { proposal: Proposal } = $props();

  let diff = $state<Difference | null>(null);
  let retry = $state(0);
  let diffError = $state("");
  let mode = $state<"Side by Side" | "Unified">("Side by Side");
  let editing = $state(false);
  let edited = $state("");

  $effect(() => {
    void retry;
    diff = null;
    diffError = "";
    const id = untrack(() => proposal.proposal_id);
    engine<Difference>(["proposals", "diff", "--id", id, ...brain.guardArgs])
      .then((value) => (diff = value))
      .catch((error) => (diffError = message(error)));
  });

  const others = $derived(proposal.same_target ?? []);
  const warning = $derived.by(() => {
    if (!others.length) return "";
    if (others.length === 1) {
      const source = brain.proposals.find((p) => p.proposal_id === others[0])?.source_ai;
      return `Another pending proposal${source ? ` from ${source}` : ""} also changes this note. Approving one makes the other out of date.`;
    }
    return `${others.length} other pending proposals also change this note. Approving one makes the others out of date.`;
  });

  function approve() {
    void brain.change(["proposals", "approve", "--id", proposal.proposal_id, ...(editing ? ["--override-content-stdin"] : [])], editing ? edited : undefined);
  }
</script>

<div class="detail">
  <h1 class="t-title2 selectable">{proposal.target_path}</h1>
  <div class="row">
    <span class="chip">{proposal.source_ai}</span>
    <span class="selectable">{proposal.reason}</span>
  </div>
  {#if warning}
    <div class="row caution"><Icon name="warning" />{warning}</div>
  {/if}
  <Segmented
    label="Show changes"
    value={mode}
    options={[
      { value: "Side by Side", label: "Before and after" },
      { value: "Unified", label: "In one column" },
    ]}
    onchange={(value) => (mode = value)}
  />
  <div class="body">
    {#if diff}
      {#if editing}
        <textarea class="field mono" aria-label="Edited change" bind:value={edited}></textarea>
      {:else if mode === "Unified"}
        <DiffLines lines={diff.hunks} />
      {:else}
        <div class="columns">
          <DiffLines lines={diff.hunks.filter((l) => l.kind !== "insert")} />
          <DiffLines lines={diff.hunks.filter((l) => l.kind !== "delete")} />
        </div>
      {/if}
    {:else if diffError}
      <p role="alert" class="secondary selectable">{diffError}</p>
      <Button onclick={() => retry++}>Try Again</Button>
    {:else}
      <div class="empty" role="status" aria-label="Loading the change"><Activity />Loading…</div>
    {/if}
  </div>
  <div class="actions row">
    <Button kind="primary" disabled={!diff} onclick={approve}>{editing ? "Save & Approve" : "Approve"}</Button>
    {#if proposal.action !== "delete"}
      <Button
        disabled={!diff}
        onclick={() => {
          edited = diff?.new ?? "";
          editing = !editing;
        }}>{editing ? "Cancel Edit" : "Edit & Approve"}</Button
      >
    {/if}
    <Button icon="dismissCircle" onclick={() => void brain.change(["proposals", "reject", "--id", proposal.proposal_id])}>Reject</Button>
  </div>
</div>

<style>
  .detail {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    padding: 16px;
  }
  h1 {
    word-break: break-all;
  }
  .caution {
    color: var(--caution);
  }
  .body {
    flex: 1;
    min-height: 0;
  }
  .columns {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    height: 100%;
  }
  textarea {
    height: 100%;
  }
  .actions {
    align-self: flex-start;
    padding: 8px;
    border-radius: var(--r-card);
    background: var(--surface-solid);
    border: 1px solid var(--hairline);
  }
</style>
