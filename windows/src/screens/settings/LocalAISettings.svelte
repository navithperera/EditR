<script lang="ts">
  import Progress from "../../components/Progress.svelte";
  // Settings › On-Device AI: the models EditR runs on this PC, where the Mac uses Apple
  // Intelligence. Each is downloaded only when the owner presses Download, checked against a
  // pinned fingerprint, and can be removed again. Memories sent to them never leave the PC.
  import { size } from "../../lib/format";
  import { adapterOptions, local, type AssetKey } from "../../lib/local.svelte";
  import AIChoiceRows from "../../components/ai/AIChoiceRows.svelte";
  import Button from "../../components/Button.svelte";
  import Icon from "../../components/Icon.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  const rows: { key: AssetKey; title: string; detail: string }[] = [
    {
      key: "phi",
      title: "Phi-4-mini",
      detail:
        "EditR's own AI. Files memories brought in from other AIs and the Inbox, organizes branches in the Memory Atlas, suggests sections, gives changes readable titles and can explain permission requests. Runs on your graphics card.",
    },
    {
      key: "embedder",
      title: "Search by meaning",
      detail: "A small language model (multilingual-e5-small) that lets search find memories that use other words.",
    },
    {
      key: "speech",
      title: "Dictation",
      detail: "Parakeet by NVIDIA, for speaking in English instead of typing in chats, Live and Reorganize with AI. Runs on the processor.",
    },
  ];

  $effect(() => void local.start());

  const cards = $derived(adapterOptions(local.status?.adapters ?? []));
  const runningOn = $derived.by(() => {
    const on = local.status?.runningOn;
    if (!on) return "";
    if (on === "cpu") return "Running on the processor now.";
    const card = local.status?.adapters.find((a) => a.luid === on);
    return card ? `Running on ${card.name} now.` : "";
  });

  const status = $derived(local.status);
  const importOptions = $derived(status?.importOptions ?? null);
  const filer = $derived(status?.importAI ? "connected" : "phi");
  function chooseFiler(value: string) {
    if (value === "phi") void local.setImportAI(null);
    else if (importOptions?.recommended) void local.setImportAI(importOptions.recommended);
  }
  const downloading = $derived(status?.downloading ?? null);

  function shareOf(key: AssetKey) {
    // A download for one model may be fetching the runtime it needs first.
    const d = downloading;
    if (!d) return null;
    const asset = status?.assets.find((a) => a.key === key);
    if (d.key === key || asset?.needs === d.key) return d;
    return null;
  }
</script>

<Section footer="Models are kept in {status?.folder ?? 'EditR\\Models in your local app data'}, outside your memory folder. Nothing you send them leaves this PC.">
  <div class="row intro">
    <Icon name="cpu" size={28} />
    <span class="t-callout secondary">
      EditR's AI features run on this PC, so what they read stays here. Download only what you want; the first one also brings the
      ONNX Runtime they share (about {size(status?.assets.find((a) => a.key === "runtime")?.size ?? 220_000_000)}).
    </span>
  </div>
</Section>

{#if cards.length}
  <Section footer="A separate graphics card runs Phi-4-mini fastest. The graphics built into the processor share the PC's memory and may not manage longer work.">
    <Labeled title="Run Phi-4-mini on" detail={runningOn || undefined}>
      <select
        class="field"
        aria-label="Run Phi-4-mini on"
        value={local.status?.adapter ?? "auto"}
        onchange={(e) => void local.chooseAdapter(e.currentTarget.value)}
      >
        {#each cards as card (card.value)}
          <option value={card.value}>{card.label}</option>
        {/each}
      </select>
    </Labeled>
  </Section>
{/if}

<Section
  header="Memory imports"
  footer={filer === "connected"
    ? "Add to My Memories and Organize Inbox send each import, and the notes it's compared with, to this AI. It's often faster and better at spotting what changed, and uses that AI's quota."
    : "Add to My Memories and Organize Inbox file imports with Phi-4-mini, on this PC. Nothing leaves it."}
>
  <Labeled title="File imports with">
    <select class="field" aria-label="File imports with" value={filer} onchange={(e) => chooseFiler(e.currentTarget.value)}>
      <option value="phi">{local.name} on this PC{local.ready ? "" : " (not downloaded)"}</option>
      <option value="connected" disabled={!importOptions?.recommended}>A connected AI{importOptions?.recommended ? "" : " (none found)"}</option>
    </select>
  </Labeled>
  {#if status?.importAI && importOptions}
    <AIChoiceRows
      ai={importOptions}
      choice={status.importAI}
      job="it sees the memories you import and the notes they're compared with"
      onchange={(choice) => void local.setImportAI(choice)}
    />
  {/if}
</Section>

<Section>
  {#each rows as row (row.key)}
    {@const mine = shareOf(row.key)}
    <div class="model">
      <span class="text">
        <span class="row tight">
          {row.title}
          {#if status && local.remaining(row.key) === 0}
            <span class="badge t-caption"><Icon name="check" size={12} />Downloaded</span>
          {/if}
        </span>
        <span class="t-caption secondary">{row.detail}</span>
        {#if mine}
          <span class="row tight">
            <Progress width={160} done={mine.done} total={mine.total} label="Download progress" />
            <span class="t-caption secondary mono">
              {mine.key === row.key ? "" : "Runtime: "}{size(mine.done)} of {size(mine.total)}
            </span>
          </span>
        {:else if status?.error && !downloading && local.tried === row.key}
          <span class="t-caption error selectable">{status.error}</span>
        {/if}
      </span>
      <span class="control">
        {#if mine}
          <Button onclick={() => void local.stopDownload()}>Stop</Button>
        {:else if local.remaining(row.key) > 0}
          <Button icon="download" disabled={!!downloading} onclick={() => void local.download(row.key)}>
            Download ({size(local.remaining(row.key))})
          </Button>
        {:else}
          <Button icon="trash" disabled={local.busy} onclick={() => void local.remove(row.key)}>Remove</Button>
        {/if}
      </span>
    </div>
  {/each}
</Section>

<style>
  select {
    width: 260px;
  }
  .intro {
    align-items: flex-start;
    gap: 12px;
  }
  .model {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .control {
    flex: none;
  }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    color: var(--success, var(--primary));
  }
  .error {
    color: var(--danger);
  }
</style>
