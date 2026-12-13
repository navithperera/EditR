<script lang="ts">
  import Progress from "../../components/Progress.svelte";
  // Settings › DreamR, as the Mac's DreamSettings: how often to dream, with which AI, and the
  // dreams so far, which can be reverted for 7 days.
  import { brain } from "../../lib/brain.svelte";
  import { ago, count } from "../../lib/format";
  import { dreamer, reorganizer } from "../../lib/memoryAI.svelte";
  import { frequencies, type Frequency } from "../../lib/reorganize";
  import AIChoiceRows from "../../components/ai/AIChoiceRows.svelte";
  import DreamMoon from "../../components/ai/DreamMoon.svelte";
  import Button from "../../components/Button.svelte";
  import Icon from "../../components/Icon.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  const view = $derived(dreamer.view);
  const dreams = $derived((reorganizer.view?.backups ?? []).filter((b) => b.kind === "dream"));
  let now = $state(Date.now());

  $effect(() => {
    void dreamer.refresh();
    void reorganizer.loadBackups();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  function elapsed(since: number) {
    const s = Math.max(0, Math.floor((now - since) / 1000));
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }
  function expiry(iso: string) {
    const date = new Date(iso);
    return Number.isNaN(date.getTime()) ? "a week from then" : date.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
  }
</script>

{#if view}
  <Section
    footer={view.frequency === "onDemand"
      ? "Use Dream Now below whenever you like."
      : `Dreams start once your PC has been idle for ${view.idleMinutes} minutes, while EditR is open or in the tray. You get a notification when one is ready.`}
  >
    <div class="row intro">
      <DreamMoon active={view.phase === "dreaming"} size={44} />
      <span class="t-callout secondary">
        While you're away, an AI audits all of your memories and reorganizes them so AIs read them quickly and accurately: one fact per line
        under clear headings, duplicates merged, and nothing lost. It also tidies how memories are grouped and connected in the Memory Atlas.
        Nothing changes until you review the dream and apply it.
      </span>
    </div>
    <Labeled title="Dream">
      <select class="field" aria-label="How often to dream" value={view.frequency} onchange={(e) => void dreamer.set({ frequency: e.currentTarget.value as Frequency })}>
        {#each frequencies as [value, title] (value)}
          <option {value}>{title}</option>
        {/each}
      </select>
    </Labeled>
  </Section>

  <Section header="Who dreams">
    <AIChoiceRows
      ai={view.ai}
      choice={view.choice}
      job="it sees your memories except private ones, which dreams leave untouched"
      onchange={(choice) => void dreamer.set({ choice })}
    />
  </Section>

  <Section header="Dreams">
    {#if view.phase === "dreaming"}
      <div class="row">
        <Progress width={120} done={view.done} total={view.total} label="Dream progress" />
        <span class="stack tight grow">
          <span class="ellipsis">{view.step}</span>
          <span class="t-caption secondary mono">{view.done} of {Math.max(view.total, 1)} · {elapsed(view.since)}</span>
        </span>
        <Button onclick={() => void dreamer.stop()}>Stop</Button>
      </div>
    {:else if view.dream}
      <div class="row">
        <Icon name="moonFill" />
        <span class="grow">A dream is ready: {count(view.dream.plan.changes.length, "change")} from {view.dream.ai}</span>
        <Button
          kind="primary"
          onclick={() => {
            brain.settingsOpen = false;
            dreamer.reviewing = true;
          }}>Review…</Button
        >
      </div>
    {:else}
      <div class="row">
        <span class="stack tight grow">
          <span>{view.last ? `Last dream ${ago(new Date(view.last).toISOString(), new Date(now))}` : "No dreams yet"}</span>
          {#if view.nextDue !== null}
            <span class="t-caption secondary">
              {view.nextDue <= now
                ? "Next dream: the next time your PC is idle"
                : `Next dream ${ago(new Date(view.nextDue).toISOString(), new Date(now))}`}
            </span>
          {/if}
        </span>
        <Button
          kind="primary"
          icon="moon"
          disabled={!brain.vault}
          title="Audit and reorganize all of your memories now. You review the result before anything changes."
          onclick={() => dreamer.start()}>Dream Now</Button
        >
      </div>
    {/if}
    {#if view.issue}
      <p class="caution row t-caption selectable"><Icon name="warning" size={14} />{view.issue}</p>
    {/if}
  </Section>

  {#if dreams.length}
    <Section header="Recent dreams">
      {#each dreams as backup (backup.id)}
        <div class="row">
          <span class="stack tight grow">
            <span>{count(backup.paths.length, "note")} · {backup.ai}</span>
            <span class="t-caption secondary">Undo until {expiry(backup.expires)}</span>
          </span>
          <Button icon="undo" title="Put every note this dream changed back as it was" onclick={() => void reorganizer.revert(backup.id, true)}
            >Revert</Button
          >
        </div>
      {/each}
    </Section>
  {/if}
{/if}

<style>
  .intro {
    align-items: flex-start;
    gap: 12px;
  }
  .tight {
    gap: 2px;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .ellipsis {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  select {
    width: auto;
  }
  p {
    margin: 0;
  }
  .caution {
    color: var(--caution);
  }
</style>
