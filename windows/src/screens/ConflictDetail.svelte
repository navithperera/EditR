<script lang="ts">
  // A contradiction EditR couldn't settle: keep what you have, take the new claim, or merge.
  import { brain } from "../lib/brain.svelte";
  import type { Conflict } from "../lib/types";
  import Button from "../components/Button.svelte";

  let { conflict }: { conflict: Conflict } = $props();
  let merge = $state(false);
  let text = $state("");

  function resolve(value: "keep_existing" | "use_incoming" | "custom") {
    void brain.change(
      ["conflicts", "resolve", "--id", conflict.id, "--resolution", value, ...(value === "custom" ? ["--content-stdin"] : [])],
      value === "custom" ? text : undefined,
    );
  }
</script>

<div class="detail">
  <h1 class="t-title2 selectable">{conflict.target_path}</h1>
  <span class="secondary">{conflict.source_ai}</span>
  <div class="columns">
    <section class="card scroll selectable">
      <h2 class="t-headline">Existing note</h2>
      <p>{conflict.existing}</p>
    </section>
    <section class="card scroll selectable">
      <h2 class="t-headline">Incoming claim</h2>
      <p>{conflict.incoming}</p>
    </section>
  </div>
  {#if merge}
    <textarea class="field mono merge" aria-label="Merged note" bind:value={text}></textarea>
  {/if}
  <div class="row">
    <Button icon="shield" onclick={() => resolve("keep_existing")}>Keep What I Have</Button>
    <Button icon="arrowDownCircle" onclick={() => resolve("use_incoming")}>Use the New Version</Button>
    <Button
      onclick={() => {
        if (merge) resolve("custom");
        else {
          text = `${conflict.existing}\n\n${conflict.incoming}`;
          merge = true;
        }
      }}>{merge ? "Save Merge" : "Edit & Merge"}</Button
    >
  </div>
</div>

<style>
  .detail {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    padding: 16px;
  }
  h1 {
    word-break: break-all;
  }
  .columns {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  h2 {
    margin: 0 0 6px;
  }
  p {
    margin: 0;
    white-space: pre-wrap;
  }
  .merge {
    flex: 1;
    min-height: 120px;
  }
</style>
