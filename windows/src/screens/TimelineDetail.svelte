<script lang="ts">
  // One change in the history: what it changed, and restoring every note, or one, to that point.
  import { untrack } from "svelte";
  import { brain } from "../lib/brain.svelte";
  import { engine, message } from "../lib/bridge";
  import { when } from "../lib/format";
  import type { Revision } from "../lib/types";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";

  let { revision }: { revision: Revision } = $props();

  type RestorePlan = { trash: string[]; expected_state: string };
  let patch = $state("");
  let path = $state("");
  let plan = $state<RestorePlan | null>(null);
  let restoreArgs: string[] = [];

  $effect(() => {
    const commit = untrack(() => revision.commit);
    engine<{ diff: string }>(["timeline", "show", "--commit", commit, ...brain.guardArgs])
      .then((value) => (patch = value.diff))
      .catch((error) => (brain.error = message(error)));
  });

  async function preview() {
    const target = path.trim();
    const args = ["--commit", revision.commit, ...(target ? ["--path", target] : [])];
    const scope = brain.guardArgs;
    try {
      const result = await engine<RestorePlan>(["timeline", "preview", ...args, ...scope]);
      if (target !== path.trim() || scope.join() !== brain.guardArgs.join()) return;
      restoreArgs = args;
      plan = result;
    } catch (error) {
      brain.error = message(error);
    }
  }

  function restore() {
    const expected = plan?.expected_state;
    plan = null;
    if (expected) void brain.change(["timeline", "revert", ...restoreArgs, "--expected-state", expected]);
  }
</script>

<div class="detail">
  <h1 class="t-title2 selectable">{revision.message}</h1>
  <span class="secondary">{when(revision.timestamp)}</span>
  <pre class="patch scroll selectable mono">{patch}</pre>
  <label class="stack">
    <span class="t-caption secondary">Only this note (optional)</span>
    <input class="field" placeholder="projects/garden-planner.md" bind:value={path} />
  </label>
  <div>
    <Button onclick={preview}>{path.trim() ? "Restore This Note…" : "Restore Every Note to This Point…"}</Button>
  </div>
</div>

{#if plan}
  <Dialog label="Restore the selected version" onclose={() => (plan = null)} width={460}>
    <h2 class="t-title3">Restore the selected version?</h2>
    {#if plan.trash.length}
      <p>These notes will be removed, and stay in the history:</p>
      <ul class="mono t-caption">
        {#each plan.trash as item (item)}<li>{item}</li>{/each}
      </ul>
    {:else}
      <p>No notes will be removed.</p>
    {/if}
    {#snippet footer()}
      <Button kind="primary" icon="timeline" onclick={restore}>Restore</Button>
      <Button onclick={() => (plan = null)}>Cancel</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .detail {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    padding: 16px;
  }
  .patch {
    flex: 1;
    margin: 0;
    padding: 8px;
    font-size: 12px;
    border: 1px solid var(--hairline);
    border-radius: var(--r-card);
    background: var(--paper);
  }
  label {
    gap: 2px;
  }
</style>
