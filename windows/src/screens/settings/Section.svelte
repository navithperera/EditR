<script lang="ts">
  // A group of settings with an optional heading and footnote, like a grouped Form section on
  // the Mac and a settings card group in Windows 11.
  import type { Snippet } from "svelte";

  let {
    header,
    heading,
    footer,
    children,
  }: { header?: string; heading?: Snippet; footer?: string; children: Snippet } = $props();
</script>

<section>
  {#if header}<h2 class="t-headline">{header}</h2>{/if}
  {#if heading}<div class="heading">{@render heading()}</div>{/if}
  <div class="card group">{@render children()}</div>
  {#if footer}<p class="t-caption secondary">{footer}</p>{/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  h2,
  p {
    margin: 0;
  }
  p {
    padding: 0 4px;
    white-space: pre-line;
  }
  .heading {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 4px;
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
</style>
