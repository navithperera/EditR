<script lang="ts">
  // A modal dialog over the window, Windows 11's ContentDialog in Native and a raised sheet in
  // Folio and Bloom. Escape and a click outside close it unless `persistent` is set.
  import type { Snippet } from "svelte";

  let {
    onclose,
    width = 520,
    label,
    persistent = false,
    children,
    footer,
  }: {
    onclose: () => void;
    width?: number;
    label: string;
    persistent?: boolean;
    children: Snippet;
    footer?: Snippet;
  } = $props();

  let box: HTMLDivElement | undefined = $state();
  $effect(() => {
    const previous = document.activeElement as HTMLElement | null;
    const first = box?.querySelector<HTMLElement>("[autofocus], input, textarea, button");
    first?.focus();
    return () => previous?.focus?.();
  });
  function key(event: KeyboardEvent) {
    if (event.key === "Escape" && !persistent) {
      event.stopPropagation();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={key} />

<div class="scrim" role="presentation" onmousedown={(e) => e.target === e.currentTarget && !persistent && onclose()}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={label} style:width="{width}px" bind:this={box}>
    <div class="content scroll">{@render children()}</div>
    {#if footer}<div class="footer">{@render footer()}</div>{/if}
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, #000 30%, transparent);
    animation: fade var(--ease);
  }
  .dialog {
    max-width: calc(100vw - 48px);
    max-height: calc(100vh - 80px);
    display: flex;
    flex-direction: column;
    background: var(--surface-solid);
    border: 1px solid var(--hairline);
    border-radius: var(--r-container);
    box-shadow:
      0 32px 64px rgba(0, 0, 0, 0.19),
      0 2px 21px rgba(0, 0, 0, 0.15);
    overflow: hidden;
    animation: rise var(--ease);
  }
  :global([data-style="native"]) .dialog {
    background: var(--paper);
  }
  :global([data-style="retro"]) .dialog,
  :global([data-style="folio"]) .dialog,
  :global([data-style="bloom"]) .dialog {
    background: var(--canvas);
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.18);
  }
  .content {
    padding: 24px;
  }
  .footer {
    flex-wrap: wrap;
    display: flex;
    gap: 8px;
    justify-content: flex-end;
    padding: 20px 24px;
    border-top: 1px solid var(--hairline);
    background: var(--surface);
  }
  :global([data-style="bloom"]) .footer,
  :global([data-style="retro"]) .footer,
  :global([data-style="folio"]) .footer {
    background: transparent;
    padding-top: 0;
    border-top: none;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: scale(1.04);
    }
  }
</style>
