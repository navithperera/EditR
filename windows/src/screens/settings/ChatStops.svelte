<script lang="ts">
  // Settings › Connected AIs › Chats: the mode new chats start in, and Solo's effort slider, as
  // the Mac's Settings › Chats. Each stop is a model with its own effort, lowest first, at most
  // five; until the owner changes them, they follow the AIs on this PC.
  import { chats, modelLabel, modelMenu, type ModelChoice, type RosterRow } from "../../lib/chats.svelte";
  import { prefs } from "../../lib/prefs.svelte";
  import { MAX_STOPS, moveStop, removeStop, stopsFor, stopWord, type Stop } from "../../lib/soloStops";
  import Button from "../../components/Button.svelte";
  import Segmented from "../../components/Segmented.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  type MenuEntry = { m?: ModelChoice; label?: string };
  $effect(() => {
    if (!chats.setup) void chats.loadSetup(false);
  });
  /** One row for each AI EditR runs, with its models and efforts. */
  const rows = $derived.by(() => {
    const by = new Map<string, RosterRow>();
    for (const row of chats.setup?.roster ?? []) {
      const kind = row.member.engine;
      if (kind !== "lmStudio" && !by.has(kind)) by.set(kind, row);
    }
    return by;
  });
  const kinds = $derived([...rows.keys()]);
  const codexModel = $derived(rows.get("codex")?.member.model ?? "");
  const stops = $derived(stopsFor(prefs.values.chatLevels, kinds, codexModel));
  const start = $derived(Math.min(prefs.values.chatLevelStart, Math.max(stops.length - 1, 0)));
  const custom = $derived(prefs.values.chatLevels.length > 0);
  const names: Record<string, string> = { claude: "Claude Code", codex: "Codex", gemini: "Gemini" };
  const modes = [
    { value: "solo" as const, label: "Solo", title: "One AI answers as your assistant, and the effort slider picks its model." },
    { value: "group" as const, label: "Group", title: "Each AI answers in turn." },
    { value: "council" as const, label: "Council", title: "The AIs work it out together and answer as one." },
  ];

  function save(next: Stop[], at = start) {
    prefs.set("chatLevels", next);
    prefs.set("chatLevelStart", Math.max(0, Math.min(at, next.length - 1)));
  }
  function change(index: number, part: Partial<Stop>) {
    const next = stops.map((s, i) => (i === index ? { ...s, ...part } : s));
    if (part.kind) {
      const row = rows.get(part.kind);
      next[index] = { kind: part.kind, model: row?.member.model ?? "", effort: row?.member.effort ?? "" };
    }
    save(next);
  }
  function move(from: number, to: number) {
    const moved = moveStop(stops, start, from, to);
    save(moved.stops, moved.start);
  }
  function remove(index: number) {
    const left = removeStop(stops, start, index);
    save(left.stops, left.start);
  }
  function add() {
    const last = stops.at(-1) ?? { kind: kinds[0] ?? "claude", model: "", effort: "" };
    save([...stops, { ...last }]);
  }
  function reset() {
    prefs.set("chatLevels", []);
    prefs.set("chatLevelStart", 1);
  }
  /** The model choices, with the stop's own model kept when it isn't in the list. */
  function models(stop: Stop): ModelChoice[] {
    const list = rows.get(stop.kind)?.models ?? [];
    return !stop.model || list.some((m) => m.slug === stop.model) ? list : [{ slug: stop.model, name: stop.model }, ...list];
  }
</script>

<Section header="Mode" footer="Switch any chat between Solo, Group and Council at the top of the chat. Its messages stay.">
  <Labeled title="New chats start in" detail={modes.find((m) => m.value === prefs.values.chatDefaultMode)?.title}>
    <Segmented label="New chats start in" value={prefs.values.chatDefaultMode} options={modes} onchange={(mode) => prefs.set("chatDefaultMode", mode)} />
  </Labeled>
</Section>

<Section
  header="Solo effort slider"
  footer="In Solo, the slider under the message box moves between these stops, lowest first. Each is a model with its own effort, and the next message goes to the stop you pick, which picks up the conversation so far."
>
  {#if !stops.length}
    <p class="t-callout secondary empty">Install Claude Code, Codex or Gemini to set Solo's stops.</p>
  {/if}
  {#each stops as stop, i (i)}
    {@const row = rows.get(stop.kind)}
    <div class="stop">
      <span class="word t-caption secondary">{stopWord(i, stops.length)}</span>
      <select class="field" aria-label="AI for stop {i + 1}" value={stop.kind} onchange={(e) => change(i, { kind: e.currentTarget.value })}>
        {#each kinds as kind (kind)}<option value={kind}>{names[kind] ?? kind}</option>{/each}
      </select>
      <select class="field" aria-label="Model for stop {i + 1}" value={stop.model} onchange={(e) => change(i, { model: e.currentTarget.value })}>
        <option value="">Its usual model</option>
        {#each modelMenu<ModelChoice, MenuEntry>(models(stop), (m) => ({ m }), (label) => ({ label }), {}) as item, n (n)}
          {#if item.m}<option value={item.m.slug}>{modelLabel(item.m)}</option>
          {:else if item.label}<option disabled>{item.label}</option>{/if}
        {/each}
      </select>
      {#if row?.efforts.length}
        <select class="field" aria-label="Effort for stop {i + 1}" value={stop.effort} onchange={(e) => change(i, { effort: e.currentTarget.value })}>
          <option value="">Usual effort</option>
          {#each row.efforts as effort (effort)}<option value={effort}>{effort}</option>{/each}
        </select>
      {/if}
      <label class="start t-caption" title="New Solo chats start on this stop">
        <input type="radio" name="solo-start" checked={i === start} onchange={() => save(stops, i)} />Start
      </label>
      <Button kind="subtle" icon="arrowUp" label="Move stop {i + 1} up" title="Move Up" disabled={i === 0} onclick={() => move(i, i - 1)} />
      <Button kind="subtle" icon="arrowDown" label="Move stop {i + 1} down" title="Move Down" disabled={i === stops.length - 1} onclick={() => move(i, i + 1)} />
      <Button kind="subtle" icon="trash" label="Remove stop {i + 1}" title="Remove" disabled={stops.length <= 1} onclick={() => remove(i)} />
    </div>
  {/each}
  <div class="actions">
    <Button icon="add" disabled={!kinds.length || stops.length >= MAX_STOPS} title={stops.length >= MAX_STOPS ? "Solo has at most five stops" : "Add a stop above the last"} onclick={add}>Add Stop</Button>
    {#if custom}<Button kind="subtle" onclick={reset}>Use the Usual Stops</Button>{/if}
  </div>
</Section>

<style>
  .stop {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
  }
  .stop select {
    min-width: 0;
    flex: 1;
  }
  .word {
    width: 34px;
    flex: none;
  }
  .start {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
  }
  .actions {
    display: flex;
    gap: 8px;
    padding: 8px 12px;
  }
  .empty {
    margin: 0;
    padding: 10px 12px;
  }
</style>
