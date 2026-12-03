<script lang="ts">
  // A memory's statements beside the atlas, including edits waiting for review: a port of
  // OutlinePreview in macos/EditR/Views/MemoryOutline.swift. Reloads whenever the vault syncs.
  import { brain } from "../../lib/brain.svelte";
  import { message } from "../../lib/bridge";
  import { readOutline, type OutlineData } from "../../lib/atlas/outline";
  import Icon from "../Icon.svelte";

  let { path, open }: { path: string; open: (heading: string | null) => void } = $props();
  let outline = $state<OutlineData | null>(null);
  let issue = $state("");

  $effect(() => {
    void brain.synced;
    const asked = path;
    let current = true;
    readOutline(asked).then(
      (value) => {
        if (!current) return;
        outline = value;
        issue = "";
      },
      (error) => current && (issue = message(error)),
    );
    return () => (current = false);
  });
  const groups = $derived(outline?.groups.filter((g) => g.statements.length) ?? []);
</script>

{#if outline}
  {#if !groups.length}
    <button type="button" class="link" onclick={() => open(null)}>Add the first statement…</button>
  {:else}
    <div class="preview scroll">
      {#each groups as group (group.heading)}
        <button type="button" class="link heading" onclick={() => open(group.heading)}>
          <Icon name="list" size={12} />{group.heading ?? "Overview"}
        </button>
        {#each group.statements as statement, i (i)}
          <span class="statement selectable">{statement.text}</span>
        {/each}
      {/each}
    </div>
  {/if}
{:else if issue}
  <span class="t-caption secondary">{issue}</span>
{/if}

<style>
  .preview {
    display: flex;
    flex-direction: column;
    gap: 7px;
    max-height: 105px;
  }
  .link {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0;
    border: none;
    background: none;
    color: var(--primary);
    font: inherit;
  }
  .link:hover {
    text-decoration: underline;
  }
  .heading {
    font-size: 12px;
    font-weight: 600;
  }
  .statement {
    font-size: 14px;
  }
</style>
