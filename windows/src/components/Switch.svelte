<script lang="ts">
  // A toggle with a title and a one-line explanation, like the Mac's titled toggles. Native draws
  // Windows 11's toggle switch.
  let {
    checked,
    onchange,
    title,
    detail,
    disabled = false,
  }: {
    checked: boolean;
    onchange: (value: boolean) => void;
    title: string;
    detail?: string;
    disabled?: boolean;
  } = $props();
</script>

<label class="switch" class:disabled>
  <span class="text">
    <span>{title}</span>
    {#if detail}<span class="t-caption secondary">{detail}</span>{/if}
  </span>
  <input type="checkbox" role="switch" {checked} {disabled} onchange={(e) => onchange(e.currentTarget.checked)} />
  <span class="track" aria-hidden="true"><span class="thumb"></span></span>
</label>

<style>
  .switch {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 4px 0;
  }
  .disabled {
    opacity: 0.5;
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .track {
    position: relative;
    flex: none;
    width: 40px;
    height: 20px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--text) 60%, transparent);
    transition:
      background var(--ease),
      border-color var(--ease);
  }
  .thumb {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 12px;
    height: 12px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--text) 75%, transparent);
    transition:
      transform var(--ease),
      background var(--ease),
      width var(--ease);
  }
  input:checked + .track {
    background: var(--primary);
    border-color: var(--primary);
  }
  input:checked + .track .thumb {
    transform: translateX(20px);
    background: var(--on-primary);
  }
  input:focus-visible + .track {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
  .switch:not(.disabled):hover .thumb {
    width: 14px;
  }
  :global([data-style="bloom"]) .track {
    width: 52px;
    height: 32px;
    border-width: 2px;
  }
  :global([data-style="bloom"]) .thumb {
    top: 6px;
    left: 6px;
    width: 16px;
    height: 16px;
  }
  :global([data-style="bloom"]) input:checked + .track .thumb {
    transform: translateX(18px) scale(1.5);
  }
</style>
