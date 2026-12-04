<script lang="ts">
  // A finished dream, as the Mac's DreamReviewSheet: what it would change, chosen change by
  // change, before anything is saved. A backup reverts an applied dream for 7 days.
  import { dreamer } from "../lib/memoryAI.svelte";
  import { dreamStats } from "../lib/reorganize";
  import type { IconName } from "../lib/icons";
  import ChangeRow from "../components/ai/ChangeRow.svelte";
  import DreamMoon from "../components/ai/DreamMoon.svelte";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Icon from "../components/Icon.svelte";

  const view = $derived(dreamer.view);
  const dream = $derived(view?.dream ?? null);
  let chosen = $state(new Set<string>(dreamer.view?.dream?.plan.changes.map((c) => c.path) ?? []));
  let done = $state<string | null>(null);
  let applying = $state(false);

  const close = () => (dreamer.reviewing = false);
  const stats = $derived(dream ? dreamStats(dream.plan) : null);
  const tiles = $derived<[number, string, IconName][]>(
    stats
      ? [
          [stats.changed, "rewritten", "pen"],
          [stats.added, "new", "addCircle"],
          [stats.deleted, "merged away", "merge"],
          [stats.mapped, "moved on the map", "map"],
        ]
      : [],
  );
  const created = $derived(
    dream ? new Date(dream.created).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }) : "",
  );

  function toggle(path: string, on: boolean) {
    const next = new Set(chosen);
    if (on) next.add(path);
    else next.delete(path);
    chosen = next;
  }
  async function apply() {
    applying = true;
    done = await dreamer.apply([...chosen]);
    applying = false;
  }
</script>

<Dialog label="Review Dream" onclose={close} width={760}>
  <div class="sheet">
    <header class="row top">
      <DreamMoon size={40} />
      <div class="stack tight">
        <h2 class="t-title2">Review Dream</h2>
        {#if dream}<span class="t-callout secondary">{dream.ai} · {created} · {dream.notes} memories read</span>{/if}
      </div>
    </header>
    <hr />
    {#if done}
      <div class="centre">
        <span class="ok"><Icon name="doneFill" size={44} /></span>
        <p class="selectable">{done}</p>
      </div>
    {:else if dream}
      <div class="body scroll stack">
        {#if dream.plan.summary}
          <p class="card accented row summary selectable"><Icon name="moon" />{dream.plan.summary}</p>
        {/if}
        <div class="tiles">
          {#each tiles as [n, label, icon] (label)}
            <div class="card tile">
              <span class="accent"><Icon name={icon} /></span>
              <strong class="t-title2">{n}</strong>
              <span class="t-caption secondary">{label}</span>
            </div>
          {/each}
        </div>
        {#if dream.privateSkipped > 0}
          <p class="t-caption secondary row">
            <Icon name="lock" size={14} />{dream.privateSkipped} private {dream.privateSkipped === 1 ? "note was" : "notes were"} left out and stay as they
            are.
          </p>
        {/if}
        {#if dream.failed.length}
          <p class="t-caption caution row">
            <Icon name="warning" size={14} />Part of the vault wasn't finished (starting at {dream.failed.join(", ")}). Those notes are unchanged.
          </p>
        {/if}
        <div class="row">
          <h3 class="t-headline">Changes</h3>
          <span class="spacer"></span>
          <Button
            kind="link"
            onclick={() => (chosen = chosen.size === dream.plan.changes.length ? new Set() : new Set(dream.plan.changes.map((c) => c.path)))}
            >{chosen.size === dream.plan.changes.length ? "Choose None" : "Choose All"}</Button
          >
        </div>
        {#each dream.plan.changes as change (change.path)}
          <div class="change">
            <input
              type="checkbox"
              aria-label="Apply the change to {change.path}"
              checked={chosen.has(change.path)}
              onchange={(e) => toggle(change.path, e.currentTarget.checked)}
            />
            <ChangeRow {change} />
          </div>
        {/each}
      </div>
    {:else}
      <div class="centre secondary">
        <Icon name="moon" size={40} />
        <strong>No dream to review</strong>
        <span>Start one in Settings › DreamR.</span>
      </div>
    {/if}
    {#if view?.issue}
      <p class="issue caution row t-callout selectable"><Icon name="warning" size={16} />{view.issue}</p>
    {/if}
  </div>
  {#snippet footer()}
    {#if !done && dream}
      <Button
        title="Throw this dream away. Your memories stay as they are."
        onclick={() => {
          void dreamer.discard();
          close();
        }}>Discard Dream</Button
      >
      <span class="spacer"></span>
      <Button title="Keep this dream to review another time" onclick={close}>Later</Button>
      <Button
        kind="primary"
        icon="check"
        disabled={!chosen.size || applying}
        title="Save the chosen changes. A backup lets you revert this dream for 7 days in Settings › DreamR."
        onclick={() => void apply()}>Apply {chosen.size} {chosen.size === 1 ? "Change" : "Changes"}</Button
      >
    {:else}
      <span class="spacer"></span>
      <Button kind="primary" onclick={close}>Done</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .sheet {
    display: flex;
    flex-direction: column;
    height: 540px;
    margin: -24px;
  }
  .top {
    gap: 12px;
    padding: 20px 20px 12px;
  }
  h2,
  h3,
  p {
    margin: 0;
  }
  hr {
    margin: 0;
  }
  .tight {
    gap: 2px;
  }
  .body {
    flex: 1;
    padding: 20px;
    gap: 14px;
  }
  .summary {
    align-items: flex-start;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px;
  }
  .accent {
    color: var(--primary);
    display: inline-flex;
  }
  .change {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .change input {
    margin-top: 5px;
  }
  .centre {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    text-align: center;
  }
  .centre p {
    max-width: 480px;
  }
  .ok {
    color: var(--positive);
    display: inline-flex;
  }
  .caution {
    color: var(--caution);
  }
  .issue {
    padding: 0 20px 10px;
  }
</style>
