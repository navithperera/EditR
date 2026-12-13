<script lang="ts">
  // A button in the current style: Fluent's standard and accent buttons in Native, flat blocks
  // with hairlines in Folio, and pills with tonal fills and state layers in Bloom.
  import type { Snippet } from "svelte";
  import type { IconName } from "../lib/icons";
  import Icon from "./Icon.svelte";

  let {
    kind = "secondary",
    icon,
    title,
    disabled = false,
    type = "button",
    onclick,
    children,
    label,
    form,
  }: {
    kind?: "primary" | "secondary" | "plain" | "link" | "subtle";
    icon?: IconName;
    title?: string;
    disabled?: boolean;
    type?: "button" | "submit";
    onclick?: (event: MouseEvent) => void;
    children?: Snippet;
    /** For icon-only buttons: what a screen reader says. */
    label?: string;
    /** The form a submit button outside it submits. */
    form?: string;
  } = $props();
</script>

<button class="button {kind}" class:only-icon={!children} {type} {form} {title} {disabled} aria-label={label} {onclick}>
  {#if icon}<Icon name={icon} size={16} />{/if}
  {#if children}<span>{@render children()}</span>{/if}
</button>

<style>
  .button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: var(--button-height);
    padding: 0 var(--button-pad);
    border-radius: var(--button-radius);
    border: 1px solid transparent;
    font-size: 14px;
    font-weight: var(--button-weight);
    white-space: nowrap;
    cursor: default;
    position: relative;
    transition:
      background var(--ease),
      border-color var(--ease),
      transform var(--ease),
      opacity var(--ease);
  }
  .button:disabled {
    opacity: 0.45;
  }
  .only-icon {
    padding: 0;
    width: var(--button-height);
  }

  /* Native: Windows 11 standard and accent buttons. */
  :global([data-style="native"]) .secondary {
    background: var(--secondary-container);
    border-color: var(--control-stroke);
    border-bottom-color: color-mix(in srgb, var(--text) 16%, transparent);
  }
  :global([data-style="native"]) .secondary:not(:disabled):hover {
    background: color-mix(in srgb, var(--text) 7%, var(--surface-solid));
  }
  :global([data-style="native"]) .secondary:not(:disabled):active {
    background: color-mix(in srgb, var(--text) 3%, var(--surface-solid));
    color: var(--text-2);
  }
  :global([data-style="native"]) .primary {
    background: var(--primary);
    color: var(--on-primary);
    border-color: color-mix(in srgb, var(--on-primary) 8%, transparent);
    border-bottom-color: color-mix(in srgb, #000 25%, transparent);
  }
  :global([data-style="native"]) .primary:not(:disabled):hover {
    background: color-mix(in srgb, var(--primary) 90%, var(--canvas));
  }
  :global([data-style="native"]) .primary:not(:disabled):active {
    background: color-mix(in srgb, var(--primary) 80%, var(--canvas));
  }

  /* Folio: flat blocks with hairlines; Bloom: tonal pills. Both darken a little on hover. */
  :global([data-style="retro"]) .secondary,
  :global([data-style="folio"]) .secondary {
    background: var(--surface);
    border-color: var(--hairline);
    font-size: 13px;
  }
  :global([data-style="bloom"]) .secondary {
    background: var(--secondary-container);
    color: var(--on-primary-container);
    font-size: 13px;
  }
  :global([data-style="retro"]) .primary,
  :global([data-style="folio"]) .primary,
  :global([data-style="bloom"]) .primary {
    background: var(--primary);
    color: var(--on-primary);
    font-size: 13px;
  }
  :global([data-style="retro"]) .button:not(.plain):not(.link):not(.subtle):not(:disabled):hover,
  :global([data-style="folio"]) .button:not(.plain):not(.link):not(.subtle):not(:disabled):hover,
  :global([data-style="bloom"]) .button:not(.plain):not(.link):not(.subtle):not(:disabled):hover {
    box-shadow: inset 0 0 0 999px color-mix(in srgb, currentColor 8%, transparent);
  }
  :global([data-style="retro"]) .button:not(.plain):not(.link):not(.subtle):not(:disabled):active,
  :global([data-style="folio"]) .button:not(.plain):not(.link):not(.subtle):not(:disabled):active,
  :global([data-style="bloom"]) .button:not(.plain):not(.link):not(.subtle):not(:disabled):active {
    box-shadow: inset 0 0 0 999px color-mix(in srgb, currentColor 12%, transparent);
  }
  :global([data-style="bloom"]) .button:not(:disabled):active {
    transform: scale(0.97);
  }

  /* Plain: no frame. Subtle: Fluent's subtle button, a fill only on hover. Link: hyperlink. */
  .plain {
    background: none;
    border: none;
    padding: 0;
    min-height: 0;
  }
  .plain.only-icon {
    width: auto;
  }
  .subtle {
    background: transparent;
  }
  .subtle:not(:disabled):hover {
    background: var(--secondary-container);
  }
  .subtle:not(:disabled):active {
    background: color-mix(in srgb, var(--text) 4%, transparent);
  }
  .link {
    background: none;
    border: none;
    color: var(--primary);
    padding: 0;
    min-height: 0;
    font-weight: inherit;
  }
  .link:not(:disabled):hover span {
    text-decoration: underline;
  }
</style>
