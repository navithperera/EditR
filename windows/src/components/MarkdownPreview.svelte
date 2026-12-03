<script lang="ts">
  // The note read as text, as on the Mac: headings in bold, inline Markdown, and [[wikilinks]]
  // that open the note they name.
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { brain } from "../lib/brain.svelte";
  import { bodyLines, inline } from "../lib/format";

  let { raw }: { raw: string } = $props();
  const lines = $derived(
    bodyLines(raw).map((line) => {
      const title = line.startsWith("#");
      return { title, spans: inline(title ? line.replace(/^#+/, "").trim() : line) };
    }),
  );

  function follow(target: string) {
    const note = brain.notes.find(
      (n) => n.path === target || n.path === `${target}.md` || n.title === target || n.path.split("/").pop() === `${target}.md`,
    );
    if (note) brain.openNote(note.path);
  }
  function external(href: string) {
    if (/^https?:\/\//i.test(href) || /^mailto:/i.test(href)) void openUrl(href);
  }
</script>

<div class="preview scroll selectable">
  {#each lines as line, i (i)}
    <p class:t-headline={line.title}>
      {#each line.spans as span, j (j)}
        {#if span.kind === "strong"}<strong>{span.text}</strong>
        {:else if span.kind === "em"}<em>{span.text}</em>
        {:else if span.kind === "code"}<code class="mono">{span.text}</code>
        {:else if span.kind === "wikilink"}<button type="button" class="link" onclick={() => follow(span.target)}>{span.text}</button>
        {:else if span.kind === "link"}<button type="button" class="link" title={span.href} onclick={() => external(span.href)}>{span.text}</button>
        {:else}{span.text}{/if}
      {/each}
    </p>
  {/each}
</div>

<style>
  .preview {
    height: 100%;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  p {
    margin: 0;
    min-height: 1em;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  code {
    font-size: 0.92em;
    padding: 0 3px;
    border-radius: 3px;
    background: var(--secondary-container);
  }
  .link {
    padding: 0;
    border: none;
    background: none;
    font: inherit;
    color: var(--primary);
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
