<script lang="ts">
  // More budget and leadership choices for the council, as the Mac's MixRMore popover.
  import { chats } from "../../lib/chats.svelte";
  import type { Budget } from "../../lib/chat";
  import Button from "../Button.svelte";
  import Dialog from "../Dialog.svelte";
  import Icon from "../Icon.svelte";
  import Segmented from "../Segmented.svelte";

  let { onclose }: { onclose: () => void } = $props();
  const setup = $derived(chats.setup);

  function budget(change: Partial<Budget>) {
    if (setup) void chats.changeSetup("budget", { budget: { ...setup.budget, ...change } });
  }
  function leadership(change: Partial<{ cooldown: number; inertia: number }>) {
    if (setup) void chats.changeSetup("leadership", { leadership: { ...setup.leadership, ...change } });
  }
  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
</script>

{#snippet stepper(value: number, min: number, max: number, set: (n: number) => void, label: string)}
  <span class="stepper" role="group" aria-label={label}>
    <button type="button" class="step" aria-label="Fewer" disabled={value <= min} onclick={() => set(value - 1)}><Icon name="subtractCircle" /></button>
    <span class="value">{value}</span>
    <button type="button" class="step" aria-label="More" disabled={value >= max} onclick={() => set(value + 1)}><Icon name="addCircle" /></button>
  </span>
{/snippet}

<Dialog label="Council effort and leadership" {onclose} width={420}>
  {#if setup}
    {@const b = setup.budget}
    {@const l = setup.leadership}
    <section>
      <h2 class="eyebrow">Effort budget</h2>
      <Segmented
        label="Budget by"
        value={b.mode}
        onchange={(mode) => budget({ mode })}
        options={[
          { value: "simple", label: "Effort" },
          { value: "rounds", label: "Rounds" },
          { value: "time", label: "Time" },
          { value: "usage", label: "Usage" },
        ]}
      />
      {#if b.mode === "simple"}
        <p class="t-caption secondary">The slider sets rounds, time and usage together.</p>
      {:else if b.mode === "rounds"}
        <div class="line">
          <span>{plural(b.rounds, "round", "rounds")} of discussion</span>
          {@render stepper(b.rounds, 1, 12, (rounds) => budget({ rounds }), "Rounds")}
        </div>
        <p class="t-caption secondary">Each round: the lead drafts, then every member checks it.</p>
      {:else if b.mode === "time"}
        <label class="line">
          <span>Time limit</span>
          <input type="range" min="1" max="30" step="1" value={b.minutes} onchange={(e) => budget({ minutes: Number(e.currentTarget.value) })} />
        </label>
        <p class="t-caption secondary">Up to {Math.floor(b.minutes)} minutes, then the lead wraps up.</p>
      {:else}
        <label class="line">
          <span>Usage</span>
          <input
            type="range"
            min="4"
            max="6.3"
            step="0.01"
            value={Math.log10(b.tokens)}
            onchange={(e) => budget({ tokens: Math.floor(10 ** Number(e.currentTarget.value) / 1000) * 1000 })}
          />
        </label>
        <p class="t-caption secondary">
          About {Math.floor(b.tokens / 1000)}k tokens across all members, estimated from the text sent and received. AI apps don't report
          exact usage.
        </p>
      {/if}
    </section>
    <section>
      <h2 class="eyebrow">Leadership</h2>
      <div class="line">
        <span>Cooldown: {plural(l.cooldown, "round", "rounds")}</span>
        {@render stepper(l.cooldown, 0, 6, (cooldown) => leadership({ cooldown }), "Cooldown")}
      </div>
      <p class="t-caption secondary">
        Rounds that must pass after a change of lead before the next. Lower settles faster and costs less, but a weak lead may linger or a
        good one may be swapped too soon.
      </p>
      <div class="line">
        <span>Inertia: {plural(l.inertia, "review", "reviews")} in a row</span>
        {@render stepper(l.inertia, 1, 4, (inertia) => leadership({ inertia }), "Inertia")}
      </div>
      <p class="t-caption secondary">How many reviews in a row most members must call for a new lead before it changes.</p>
    </section>
  {/if}
  {#snippet footer()}
    <Button kind="primary" onclick={onclose}>Done</Button>
  {/snippet}
</Dialog>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-bottom: 16px;
  }
  h2 {
    margin: 0;
  }
  p {
    margin: 0;
  }
  .line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .line input {
    flex: 1;
    max-width: 220px;
    accent-color: var(--primary);
  }
  .stepper {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .value {
    min-width: 16px;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .step {
    display: inline-flex;
    padding: 2px;
    border: none;
    background: none;
    color: var(--primary);
    border-radius: 999px;
  }
  .step:disabled {
    color: var(--text-2);
    opacity: 0.5;
  }
  .step:not(:disabled):hover {
    background: var(--secondary-container);
  }
</style>
