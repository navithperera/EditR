<script lang="ts">
  // Settings › Usage, as the Mac's (0.6.8): each AI EditR runs, the plan it's on, and how much of
  // the plan's 5-hour and weekly limits is used, as the AI last reported it, in bars drawn in the
  // window's style. Codex and Antigravity are asked each time this page opens, which runs no
  // model; Claude Code reports whenever it answers in EditR, and Check Now asks on demand.
  import { invoke } from "@tauri-apps/api/core";
  import { message } from "../../lib/bridge";
  import { prefs } from "../../lib/prefs.svelte";
  import { percent, planChoices, planOf, planTitles, relative, resetsText, type UsageReading, type UsageWindow } from "../../lib/usage";
  import Activity from "../../components/Activity.svelte";
  import Button from "../../components/Button.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  let tools = $state<{ kind: string; name: string }[] | null>(null);
  let readings = $state<Record<string, UsageReading>>({});
  let checking = $state<string[]>([]);
  let issue = $state<Record<string, string>>({});

  async function refresh(kind: string) {
    checking = [...checking, kind];
    issue[kind] = "";
    try {
      readings = await invoke<Record<string, UsageReading>>("usage_refresh", { kind });
    } catch (error) {
      issue[kind] = message(error);
    } finally {
      checking = checking.filter((k) => k !== kind);
    }
  }
  $effect(() => {
    void invoke<{ tools: { kind: string; name: string }[]; readings: Record<string, UsageReading> }>("usage_view").then((view) => {
      tools = view.tools;
      readings = view.readings;
      // Codex and Antigravity are asked for free; Claude Code only when asked.
      for (const t of view.tools) if (t.kind !== "claude") void refresh(t.kind);
    });
  });
  function setPlan(kind: string, plan: string) {
    prefs.set("usagePlans", { ...prefs.values.usagePlans, [kind]: plan });
  }
</script>

{#snippet meter(title: string, w: UsageWindow)}
  <div class="meter">
    <div class="head">
      <span>{title}</span>
      <span class="figure" class:high={w.used >= 0.9}>{percent(w.used)}</span>
    </div>
    <div class="bar" role="meter" aria-label={title} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(w.used * 100)} style:--used={w.used}>
      <span class="fill"></span>
    </div>
    {#if resetsText(w)}<span class="t-caption secondary">{resetsText(w)}</span>{/if}
  </div>
{/snippet}

{#if tools === null}
  <Section><p class="row secondary pad"><Activity /> Looking for your AIs…</p></Section>
{:else if !tools.length}
  <Section><p class="secondary pad">No AI that EditR runs is on this PC yet. Install Claude Code, Codex or Antigravity, then come back.</p></Section>
{:else}
  {#each tools as tool (tool.kind)}
    {@const reading = readings[tool.kind]}
    {@const plan = planOf(prefs.values.usagePlans[tool.kind], reading)}
    {@const busy = checking.includes(tool.kind)}
    <Section header={tool.name}>
      <Labeled title="Plan" detail={reading?.plan && reading.plan === plan ? `As ${tool.name} reports it` : undefined}>
        <select class="field" aria-label="{tool.name} plan" value={plan} onchange={(e) => setPlan(tool.kind, e.currentTarget.value)}>
          {#each planChoices(tool.kind) as p (p)}<option value={p}>{planTitles[p]}</option>{/each}
        </select>
      </Labeled>
      {#if plan === "apiKey"}
        <p class="t-callout secondary pad">API keys are billed for what you use, with no 5-hour or weekly limits.</p>
      {:else if reading}
        {#if reading.fiveHour}{@render meter("5-hour limit", reading.fiveHour)}{/if}
        {#if reading.weekly}{@render meter("Weekly limit", reading.weekly)}{/if}
        {#each Object.entries(reading.others ?? {}).sort(([a], [b]) => a.localeCompare(b)) as [name, w] (name)}{@render meter(name, w)}{/each}
        {#if tool.kind === "gemini" && !reading.fiveHour}
          <p class="t-caption secondary pad">Antigravity counts a weekly limit only, shared by its models.</p>
        {/if}
        <p class="t-caption secondary pad">Last reported {relative(reading.seen)}.</p>
      {:else}
        <p class="t-callout secondary pad">
          {tool.kind === "claude"
            ? "Nothing reported yet. Claude Code reports its use the next time it answers in a chat, or check now."
            : `Nothing reported yet. Try Refresh, and make sure ${tool.name} is signed in.`}
        </p>
      {/if}
      {#if plan !== "apiKey"}
        <div class="row pad">
          {#if tool.kind === "claude"}
            <Button disabled={busy} title="Asks Claude Code's smallest model to say “ok”, which uses a sliver of your limit, to read the latest figures."
              onclick={() => void refresh(tool.kind)}>{busy ? "Checking…" : "Check Now"}</Button>
          {:else}
            <Button disabled={busy} title="Asks {tool.name} for its limits. This runs no model and uses none of your limit."
              onclick={() => void refresh(tool.kind)}>{busy ? "Refreshing…" : "Refresh"}</Button>
          {/if}
          {#if issue[tool.kind]}<span class="t-caption issue">{issue[tool.kind]}</span>{/if}
        </div>
      {/if}
    </Section>
  {/each}
{/if}
<p class="t-caption secondary">
  Plans with limits count your use over five hours and over a week, wherever you use them. Codex and Antigravity are asked each time this page opens, which uses
  none of your limit. Claude Code reports its use each time it answers in EditR. Nothing here is sent anywhere.
</p>

<style>
  .pad {
    margin: 0;
    padding: 8px 12px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .meter {
    display: grid;
    gap: 6px;
    padding: 8px 12px;
  }
  .head {
    display: flex;
    justify-content: space-between;
  }
  .figure {
    color: var(--text-2);
    font-variant-numeric: tabular-nums;
  }
  .figure.high,
  .issue {
    color: var(--caution);
  }
  .bar {
    height: 8px;
    border-radius: 999px;
    background: var(--secondary-container);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    width: calc(var(--used) * 100%);
    border-radius: inherit;
    background: var(--primary);
  }
  /* Folio rules a hairline with an ink line; Bloom a thick tonal track; Retro lights cells. */
  :global([data-style="folio"]) .bar {
    height: 3px;
    border-radius: 0;
    background: var(--hairline);
  }
  :global([data-style="bloom"]) .bar {
    height: 12px;
  }
  :global([data-style="retro"]) .bar {
    height: 12px;
    border-radius: 2px;
    background: var(--hairline);
  }
  :global([data-style="retro"]) .fill {
    border-radius: 0;
    background:
      repeating-linear-gradient(90deg, transparent 0 7px, var(--paper) 7px 9px),
      linear-gradient(90deg, #ffbe00, #ff9b00, #ff7900, #ff5229, #e93621, #c91825) 0 0 / calc(100% / max(var(--used), 0.01)) 100%;
  }
</style>
