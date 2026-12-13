<script lang="ts">
  // The note's text, editable, with headings, [[wikilinks]] and front-matter keys coloured as on
  // the Mac. A plain textarea sits over a highlighted copy of the same text, so typing, undo,
  // spelling and IME input all stay the browser's own.
  let {
    value,
    oninput,
    size,
    monospaced,
    disabled = false,
  }: { value: string; oninput: (text: string) => void; size: number; monospaced: boolean; disabled?: boolean } = $props();

  let back: HTMLPreElement | undefined = $state();

  type Piece = { text: string; kind: "" | "heading" | "link" | "key" };
  const pattern = /(^#{1,6} .+$)|(\[\[[^\]]+\]\])|(^[a-z_]+:(?= ))/gm;
  const pieces = $derived.by(() => {
    const out: Piece[] = [];
    let last = 0;
    for (const m of value.matchAll(pattern)) {
      const at = m.index ?? 0;
      if (at > last) out.push({ text: value.slice(last, at), kind: "" });
      out.push({ text: m[0], kind: m[1] ? "heading" : m[2] ? "link" : "key" });
      last = at + m[0].length;
    }
    out.push({ text: value.slice(last) + "\n", kind: "" });
    return out;
  });

  function scroll(event: Event) {
    const area = event.currentTarget as HTMLTextAreaElement;
    if (back) {
      back.scrollTop = area.scrollTop;
      back.scrollLeft = area.scrollLeft;
    }
  }
</script>

<div class="input" class:mono={monospaced} style:--size="{size}px">
  <pre class="back" aria-hidden="true" bind:this={back}>{#each pieces as piece, i (i)}<span class={piece.kind}>{piece.text}</span>{/each}</pre>
  <textarea
    aria-label="Note text"
    spellcheck="true"
    {value}
    {disabled}
    oninput={(e) => oninput(e.currentTarget.value)}
    onscroll={scroll}
  ></textarea>
</div>

<style>
  .input {
    position: relative;
    height: 100%;
    min-height: 0;
    border-radius: var(--r-card);
    background: var(--paper);
    border: 1px solid var(--hairline);
    overflow: hidden;
  }
  :global([data-style="native"]) .input {
    background: var(--paper);
  }
  .back,
  textarea {
    position: absolute;
    inset: 0;
    margin: 0;
    padding: 12px 14px;
    font-family: "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif;
    font-weight: 400;
    font-size: var(--size);
    line-height: 1.55;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    tab-size: 4;
    overflow: auto;
    border: none;
  }
  .mono .back,
  .mono textarea {
    font-family: "Cascadia Mono", "Cascadia Code", Consolas, monospace;
  }
  .back {
    color: var(--text);
    pointer-events: none;
    scrollbar-width: none;
  }
  .back::-webkit-scrollbar {
    width: 10px;
    background: transparent;
  }
  .back::-webkit-scrollbar-thumb {
    background: transparent;
  }
  textarea {
    width: 100%;
    height: 100%;
    resize: none;
    background: transparent;
    color: transparent;
    caret-color: var(--primary);
    outline: none;
  }
  :global([data-style="native"]) textarea {
    caret-color: var(--text);
  }
  textarea::selection {
    background: color-mix(in srgb, var(--primary) 30%, transparent);
    color: transparent;
  }
  .heading {
    color: var(--primary);
  }
  .link {
    color: var(--tertiary);
  }
  .key {
    color: var(--text-2);
  }
</style>
