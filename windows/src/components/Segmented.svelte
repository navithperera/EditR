<script lang="ts" generics="T extends string | number | boolean">
  // A segmented control: Windows 11's selector bar look in Native, the Mac's look in Folio and
  // Bloom. Arrow keys move between choices.
  let {
    options,
    value,
    onchange,
    label,
    disabled = false,
  }: {
    options: { value: T; label: string; title?: string }[];
    value: T;
    onchange: (value: T) => void;
    label: string;
    disabled?: boolean;
  } = $props();

  function key(event: KeyboardEvent) {
    const i = options.findIndex((o) => o.value === value);
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const next = options[(i + step + options.length) % options.length];
    onchange(next.value);
  }
</script>

<div class="segmented" role="radiogroup" aria-label={label} tabindex={disabled ? -1 : 0} onkeydown={key} aria-disabled={disabled}>
  {#each options as option (String(option.value))}
    <button
      type="button"
      role="radio"
      tabindex="-1"
      aria-checked={option.value === value}
      class:selected={option.value === value}
      title={option.title}
      {disabled}
      onclick={() => onchange(option.value)}>{option.label}</button
    >
  {/each}
</div>

<style>
  .segmented {
    display: inline-flex;
    padding: 2px;
    gap: 2px;
    border-radius: var(--r-control);
    background: var(--secondary-container);
    border: 1px solid var(--control-stroke);
  }
  .segmented[aria-disabled="true"] {
    opacity: 0.45;
  }
  button {
    flex: 1;
    min-height: 26px;
    padding: 0 12px;
    border: 1px solid transparent;
    border-radius: calc(var(--r-control) - 1px);
    background: transparent;
    font-size: 13px;
    white-space: nowrap;
    color: var(--text-2);
    transition:
      background var(--ease),
      color var(--ease);
  }
  button:not(.selected):not(:disabled):hover {
    color: var(--text);
  }
  .selected {
    background: var(--surface-solid);
    border-color: var(--control-stroke);
    color: var(--text);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.08);
  }
  :global([data-style="native"]) .selected {
    position: relative;
  }
  :global([data-style="native"]) .selected::after {
    content: "";
    position: absolute;
    left: 50%;
    bottom: 1px;
    width: 16px;
    height: 3px;
    margin-left: -8px;
    border-radius: 2px;
    background: var(--primary);
  }
  :global([data-style="folio"]) .segmented {
    background: var(--surface);
    border-color: var(--hairline);
  }
  :global([data-style="folio"]) .selected {
    background: var(--canvas);
    border-color: var(--hairline);
    box-shadow: none;
  }
  :global([data-style="bloom"]) .segmented {
    border-radius: 999px;
    border-color: transparent;
    padding: 3px;
  }
  :global([data-style="bloom"]) button {
    border-radius: 999px;
    min-height: 30px;
  }
  :global([data-style="bloom"]) .selected {
    background: var(--primary-container);
    color: var(--on-primary-container);
    border-color: transparent;
    box-shadow: none;
    font-weight: 600;
  }
  :global([data-style="retro"]) .selected {
    background: var(--primary-container);
    color: var(--on-primary-container);
    box-shadow: inset 0 0 0 1px var(--primary);
  }
</style>
