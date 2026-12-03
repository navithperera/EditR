<script lang="ts">
  // Which AI recorded a statement and when, with the evidence behind it on request: a port of
  // ProvenanceLine in macos/EditR/Views/MemoryOutline.swift.
  import { evidenceLine, type Evidence, type Tag } from "../../lib/atlas/outline";
  import Icon from "../Icon.svelte";

  let { tag, evidence }: { tag: Tag; evidence: Evidence[] } = $props();
  let showing = $state(false);
  let root: HTMLSpanElement | undefined = $state();

  function outside(event: MouseEvent) {
    if (showing && root && !root.contains(event.target as Node)) showing = false;
  }
</script>

<svelte:window onmousedown={outside} onkeydown={(e) => e.key === "Escape" && showing && (e.stopPropagation(), (showing = false))} />

<span class="line t-caption secondary" bind:this={root}>
  {#if tag.source}
    <span class="label"><Icon name={tag.source === "user" ? "profile" : "sparkle"} size={12} />{tag.source === "user" ? "You" : tag.source}</span>
  {/if}
  {#if tag.learned}<span class="label"><Icon name="calendar" size={12} />learned {tag.learned}</span>{/if}
  {#if tag.effective}<span class="label"><Icon name="clock" size={12} />happened {tag.effective}</span>{/if}
  {#if tag.verified}<span class="label"><Icon name="verified" size={12} />verified</span>{/if}
  {#if tag.sensitivity}<span class="label"><Icon name="lock" size={12} />{tag.sensitivity}</span>{/if}
  {#if evidence.length}
    <button type="button" class="label link" aria-expanded={showing} onclick={() => (showing = !showing)}>
      <Icon name="quote" size={12} />{evidence.length}
      {evidence.length === 1 ? "source" : "sources"}
    </button>
    {#if showing}
      <div class="popover card scroll" role="dialog" aria-label="Sources">
        {#each evidence as record, i (i)}
          <div class="record">
            <strong class="t-caption">{evidenceLine(record)}</strong>
            {#if record.conversation}<span class="label t-caption"><Icon name="chat" size={12} />{record.conversation}</span>{/if}
            {#if record.excerpt}<span class="excerpt secondary selectable">“{record.excerpt}”</span>{/if}
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</span>

<style>
  .line {
    position: relative;
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 10px;
  }
  .label {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }
  .link {
    padding: 0;
    border: none;
    background: none;
    color: var(--primary);
    font: inherit;
  }
  .link:hover {
    text-decoration: underline;
  }
  .popover {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 20;
    width: 360px;
    max-height: 320px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px;
    color: var(--text);
    box-shadow: var(--shadow-flyout, 0 8px 16px rgba(0, 0, 0, 0.14));
  }
  .record {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .excerpt {
    font-size: 14px;
  }
</style>
