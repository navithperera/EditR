<script lang="ts">
  // Settings › Check Up: every check in one list, each with what to do, and Copy Diagnostics.
  import { onMount } from "svelte";
  import { brain } from "../../lib/brain.svelte";
  import { message } from "../../lib/bridge";
  import { worst, type Check } from "../../lib/checkUp";
  import { checkUp } from "../../lib/checkUp.svelte";
  import type { IconName } from "../../lib/icons";
  import { studio } from "../../lib/studio.svelte";
  import Activity from "../../components/Activity.svelte";
  import Button from "../../components/Button.svelte";
  import Icon from "../../components/Icon.svelte";
  import Section from "./Section.svelte";

  const looks: Record<Check["status"], { icon: IconName; label: string }> = {
    ok: { icon: "approve", label: "Fine" },
    warn: { icon: "warning", label: "Needs a look" },
    fail: { icon: "dismissCircle", label: "Needs fixing" },
  };
  const summary = $derived(
    !checkUp.rows.length
      ? "Checking"
      : { ok: "Everything looks right", warn: "Something needs a look", fail: "Something needs fixing" }[worst(checkUp.rows)],
  );
  let copied = $state(false);
  let issue = $state("");

  onMount(() => void checkUp.run());

  async function startServer() {
    await studio.change("start", "");
    issue = studio.issue;
    await checkUp.run();
  }
  async function copy() {
    try {
      await checkUp.copy();
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch (error) {
      issue = message(error);
    }
  }
</script>

<Section
  footer="Check Up looks at the memory folder, its index and history, free space, EditR's helper for AI apps, the AI apps on this PC and LM Studio. It never shows what your memories say."
>
  {#snippet heading()}
    <h2 class="t-headline" role="status">{summary}</h2>
    {#if checkUp.running}<Activity />{/if}
  {/snippet}
  {#each checkUp.rows as row (row.id)}
    <div class="check">
      <span class="mark {row.status}" role="img" aria-label={looks[row.status].label}><Icon name={looks[row.status].icon} /></span>
      <span class="text">
        <strong>{row.title}</strong>
        <span class="t-caption secondary selectable">{row.detail}</span>
      </span>
      {#if row.fix === "startLMStudio"}
        <Button disabled={!!studio.busy || checkUp.running} onclick={() => void startServer()}>{studio.busy === "start" ? "Starting…" : "Start Server"}</Button>
      {:else if row.fix === "connectedAIs"}
        <Button title="Open Settings › Connected AIs" onclick={() => brain.openSettings("ais")}>Open</Button>
      {/if}
    </div>
  {:else}
    <span class="secondary">Checking…</span>
  {/each}
  {#if issue}<p class="t-caption" role="alert">{issue}</p>{/if}
</Section>

<Section>
  <div class="check">
    <Button icon="reload" disabled={checkUp.running} onclick={() => void checkUp.run()}>Check Again</Button>
    <span class="text"></span>
    <Button
      icon={copied ? "check" : "copy"}
      disabled={!checkUp.rows.length}
      title="Copy EditR's version and each check's result, to paste into a bug report. Your memory folder's location and your memories are left out."
      onclick={() => void copy()}>{copied ? "Copied" : "Copy Diagnostics"}</Button
    >
  </div>
</Section>

<style>
  h2,
  p {
    margin: 0;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
    overflow-wrap: anywhere;
  }
  strong {
    font-weight: 500;
  }
  .mark {
    flex: none;
    display: flex;
  }
  .ok {
    color: var(--positive);
  }
  .warn {
    color: var(--caution);
  }
  .fail {
    color: var(--danger);
  }
</style>
