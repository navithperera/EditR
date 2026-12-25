<script lang="ts">
  import { onMount } from "svelte";
  import { size } from "../../lib/format";
  import { prefs } from "../../lib/prefs.svelte";
  import { studio } from "../../lib/studio.svelte";
  import { studioExplanation, executor, holo, pickModel, reasoningLevels, slots, type Slot } from "../../lib/models";
  import Button from "../../components/Button.svelte";
  import Dialog from "../../components/Dialog.svelte";
  import Progress from "../../components/Progress.svelte";
  import Section from "./Section.svelte";
  import ModelEffort from "./ModelEffort.svelte";

  const data = $derived(studio.data);
  const installed = $derived(data?.models.filter((m) => m.type === "llm") ?? []);
  const vision = $derived(installed.filter((m) => m.capabilities?.vision));
  const busy = $derived(!!studio.busy);
  const startup = $derived(prefs.values.studioStartup);
  let removal = $state<{ key: string; path: string }>();
  let download = $state<Slot>();
  let checking = $state(false);
  async function refresh() {
    checking = true;
    studio.issue = "";
    await studio.refresh();
    checking = false;
  }
  onMount(() => { void studio.refresh(); });

  function choose(slot: Slot, key: string) {
    prefs.set(slot === "fast" ? "usrModel.holo" : "usrModel.medium", key);
    if (slot === "medium") prefs.set("usrReasons.medium", false);
    prefs.set("studioSetup", true);
  }
  async function check(key: string) {
    const path = await studio.change("check", key);
    if (path) removal = { key, path };
  }
  async function remove() {
    if (!removal) return;
    const { key, path } = removal;
    removal = undefined;
    if ((await studio.change("recycle", key, path)) !== undefined && startup === key) prefs.set("studioStartup", "");
  }
  async function getModel() {
    if (!download) return;
    const slot = download;
    download = undefined;
    if ((await studio.change("download", slot)) !== undefined) choose(slot, "");
  }
</script>

{#if !prefs.values.studioSetup}
  <Section header="Set up local models">
    <p>Open LM Studio and start its local server. Choose an installed vision model below or download Holo. Direct works without either.</p>
    <div class="line">
      <Button onclick={() => prefs.set("studioSetup", true)}>Skip for Now</Button>
      <Button kind="primary" disabled={!vision.length} onclick={() => prefs.set("studioSetup", true)}>Use Current Choices</Button>
    </div>
  </Section>
{/if}

<Section header="LM Studio" footer="EditR loads a model when it joins a chat. Unload it before switching models. Requests run one at a time.">
  <div class="line">
    <span class="grow secondary">{data ? (data.available / 2 ** 30).toFixed(1) + " GiB available" : "Checking local server…"}</span>
    <Button disabled={busy || checking} onclick={refresh}>{checking ? "Checking…" : "Refresh"}</Button>
  </div>
  {#if studio.issue}<p role="alert">{studio.issue}</p>{/if}
  {#if data?.error}
    <div class="line">
      <p class="grow" role="status">{studioExplanation(data.status) || data.error}</p>
      {#if data.status === "closed" || data.status === "serverOff"}
        <Button disabled={busy} onclick={() => void studio.change("start", "")}>{studio.busy === "start" ? "Starting…" : "Start Server"}</Button>
      {/if}
    </div>
  {:else if data && !installed.length}<p>No language models installed.</p>{/if}
  {#each installed as model (model.key)}
    {@const loaded = model.loaded_instances.length > 0}
    <div class="line item">
      <div class="grow">
        <strong>{model.key}</strong>
        <p class="secondary t-caption">{studio.status(model.key)}{model.size_bytes ? " · " + size(model.size_bytes) : ""}{model.capabilities?.vision ? " · Vision" : ""}</p>
      </div>
      <Button disabled={busy} onclick={() => studio.change(loaded ? "unload" : "load", model.key)}>{loaded ? "Unload" : "Load"}</Button>
      <Button disabled={busy || loaded} onclick={() => check(model.key)}>Remove…</Button>
    </div>
  {/each}
  <label class="line">Load at startup
    <select class="field grow" value={startup} onchange={(e) => prefs.set("studioStartup", e.currentTarget.value)}>
      <option value="">None</option>
      {#if startup && !installed.some((m) => m.key === startup)}<option value={startup} disabled>{startup} · Unavailable</option>{/if}
      {#each installed as model}<option value={model.key}>{model.key}</option>{/each}
    </select>
  </label>
  {#if busy}
    <div role="status" class="line">
      {#if studio.busy === "download"}
        Downloading… {Math.floor(studio.percent)}%
        <Progress label="Model download" done={studio.percent} total={100} width={140} />
      {:else}Updating models…{/if}
    </div>
  {/if}
</Section>

<Section header="Computer Use" footer="These choices prepare local execution. Direct still uses the driver selected in Computer Use. EditR won’t switch to Medium automatically.">
  {#each slots as slot}
    {@const choice = slot.id === "fast" ? prefs.values["usrModel.holo"] : prefs.values["usrModel.medium"]}
    {@const model = pickModel(vision, slot.id, choice)}
    <div class="slot">
      <label class="line">
        <strong>{slot.title}</strong>
        <select class="field grow" value={choice} disabled={busy} onchange={(e) => choose(slot.id, e.currentTarget.value)}>
          <option value="">{slot.name} · Recommended</option>
          {#if choice && !model}<option disabled value={choice}>{choice} · Unavailable</option>{/if}
          {#each vision as item}<option value={item.key}>{item.key}</option>{/each}
        </select>
      </label>
      {#if model}
        <div class="line">
          <span class="grow secondary">{studio.status(model.key)}</span>
          <ModelEffort engine="lmstudio" model={model.key} levels={reasoningLevels} />
        </div>
        {#if slot.id === "medium" && !holo(model.key)}
          <label><input type="checkbox" checked={prefs.values["usrReasons.medium"]} onchange={(e) => prefs.set("usrReasons.medium", e.currentTarget.checked)} /> This model reasons</label>
          <p class="secondary t-caption">{executor(slot.id, model.key, prefs.values["usrReasons.medium"]) === "computer_use" ? "Uses computer_use actions on a 1920 × 1080 canvas." : "Finds locations in the original window proportions."}</p>
        {/if}
      {:else}
        <p class="secondary">{choice ? "Selected model unavailable" : "No matching vision model found"}</p>
      {/if}
      {#if !pickModel(vision, slot.id, "")}
        <div><Button disabled={busy} onclick={() => (download = slot.id)}>Download {slot.name}…</Button></div>
      {/if}
    </div>
  {/each}
</Section>

<Section header="Other local models">
  <div class="line">
    <span class="grow">Phi-4-mini · {data?.phi ? "Installed" : "On-Device AI"}</span>
    <Button onclick={() => prefs.set("settingsPane", "local")}>On-Device AI</Button>
  </div>
  <p>Ollama · {data?.ollama.join(", ") || "No models available"}</p>
</Section>

{#if removal}
  <Dialog label="Remove model" onclose={() => (removal = undefined)}>
    <h2 class="t-title2">Move {removal.key} to the Recycle Bin?</h2>
    <p>{removal.path}</p>
    {#snippet footer()}
      <Button onclick={() => (removal = undefined)}>Cancel</Button>
      <Button onclick={remove}>Move to Recycle Bin</Button>
    {/snippet}
  </Dialog>
{/if}
{#if download}
  <Dialog label="Download model" onclose={() => (download = undefined)}>
    <h2 class="t-title2">Download Holo 3.1 {download === "fast" ? "0.8B" : "4B"}?</h2>
    <p>LM Studio will download the Q4_K_M GGUF from mradermacher on Hugging Face. Allow about {download === "fast" ? "1.2" : "4.2"} GB for the model and vision files.</p>
    {#snippet footer()}
      <Button onclick={() => (download = undefined)}>Cancel</Button>
      <Button kind="primary" onclick={getModel}>Download</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .line { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .grow { flex: 1 1 140px; min-width: 0; }
  .item, .slot + .slot { border-top: 1px solid var(--separator); padding-top: 12px; }
  .slot { display: grid; gap: 10px; }
  p, strong { margin: 0; overflow-wrap: anywhere; }
  select { max-width: 100%; }
</style>
