<script lang="ts">
  // Settings › Search. Search by meaning uses a small language model on this PC, downloaded once
  // when the owner asks; until it is here, the switch stays off with a Download button beside it.
  import { brain } from "../../lib/brain.svelte";
  import { size } from "../../lib/format";
  import { local } from "../../lib/local.svelte";
  import Button from "../../components/Button.svelte";
  import Switch from "../../components/Switch.svelte";
  import Section from "./Section.svelte";

  $effect(() => void local.start());

  const ready = $derived(local.installed("embedder") && local.installed("runtime"));
  const fetching = $derived(local.status?.downloading != null && local.tried === "embedder");
</script>

<Section footer="Without it, search matches the words you type. Both kinds of search are used by connected AIs too.">
  <Switch
    title="Search by meaning"
    detail="Also finds memories that use other words: searching “laptop” finds “Uses a Surface Laptop”. Uses a small language model on this PC, so nothing you search leaves it."
    disabled={!ready}
    checked={ready && (brain.config?.semantic_search ?? false)}
    onchange={(value) => void brain.setting("semantic_search", String(value))}
  />
  {#if !ready}
    <div class="row">
      <span class="t-caption secondary grow">
        {#if fetching && local.status?.downloading}
          Downloading: {size(local.status.downloading.done)} of {size(local.status.downloading.total)}
        {:else if local.status?.error && local.tried === "embedder"}
          {local.status.error}
        {:else}
          Download the model once to turn this on.
        {/if}
      </span>
      {#if fetching}
        <Button onclick={() => void local.stopDownload()}>Stop</Button>
      {:else}
        <Button icon="download" disabled={!!local.status?.downloading} onclick={() => void local.download("embedder")}>
          Download ({size(local.remaining("embedder"))})
        </Button>
      {/if}
    </div>
  {/if}
</Section>
