<script lang="ts">
  // The QR code and code a phone or computer uses to pair, then the number check: a port of
  // PairingSheet in macos/EditR/Views/Phones.swift.
  import { companion } from "../lib/bridge";
  import { devices, spaced } from "../lib/devices.svelte";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Icon from "../components/Icon.svelte";

  let { onclose }: { onclose: () => void } = $props();
  let confirming = $state(false);
  let now = $state(Date.now());

  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });

  const pairing = $derived(devices.status?.pairing ?? null);
  const waiting = $derived(pairing?.waiting ?? null);
  const left = $derived(pairing ? Math.max(0, Math.floor((pairing.expiresAt - now) / 1000)) : 0);

  async function confirm() {
    confirming = true;
    await devices.run(() => companion.pairConfirm());
    onclose();
  }
</script>

<Dialog label="Pair a Phone or Computer" width={400} persistent={confirming} {onclose}>
  <div class="sheet">
    {#if waiting}
      <span class="symbol"><Icon name={waiting.computer ? "laptop" : "phone"} size={40} /></span>
      <h2 class="t-title2">Pair “{waiting.name}”?</h2>
      <p class="secondary">Check that your {waiting.computer ? "other computer" : "phone"} shows this number:</p>
      <p class="number mono">{spaced(waiting.number)}</p>
      <p class="t-caption secondary">
        If the numbers are different, choose Don't Pair: something else may be pretending to be your PC or {waiting.computer ? "computer" : "phone"}.
      </p>
      <div class="buttons">
        <Button disabled={confirming} onclick={onclose}>Don't Pair</Button>
        <Button kind="primary" disabled={confirming} onclick={confirm}>Pair</Button>
      </div>
    {:else if pairing}
      <h2 class="t-title2">Pair a Phone or Computer</h2>
      <p class="secondary">
        In EditR on your phone, scan this code. On another computer, choose Connect to Another Mac (Connect to Another Computer on a PC) in
        Settings › Devices and enter the code below.
      </p>
      <!-- The QR code is SVG made on the Rust side from the pairing link alone. -->
      <div class="qr" role="img" aria-label="Pairing QR code">{@html pairing.qr}</div>
      <div class="stack code">
        <span class="t-caption secondary">Or enter this code</span>
        <span class="digits mono selectable">{spaced(pairing.code)}</span>
      </div>
      <p class="t-caption secondary tabular">
        {left > 0 ? `The code works for ${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}` : "The code expired. Close and try again."}
      </p>
      <div class="buttons">
        <Button onclick={onclose}>Cancel</Button>
      </div>
    {:else if devices.status && !confirming}
      <span class="secondary"><Icon name="pairingClosed" size={36} /></span>
      <h2 class="t-title2">Pairing closed</h2>
      <p class="secondary">The code expired, or too many wrong codes were tried. Choose Pair a Phone or Computer again for a new code.</p>
      <div class="buttons">
        <Button kind="primary" onclick={onclose}>Close</Button>
      </div>
    {:else}
      <p class="secondary">Preparing…</p>
    {/if}
  </div>
</Dialog>

<style>
  .sheet {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    text-align: center;
    padding: 8px 4px;
  }
  h2,
  p {
    margin: 0;
  }
  .symbol {
    display: inline-flex;
    color: var(--primary);
  }
  .secondary {
    display: inline-flex;
  }
  .number {
    font-size: 40px;
    font-weight: 600;
  }
  .qr {
    width: 240px;
    height: 240px;
    padding: 10px;
    border-radius: 12px;
    background: #fff;
    box-sizing: border-box;
  }
  .qr :global(svg) {
    width: 100%;
    height: 100%;
    shape-rendering: crispEdges;
  }
  .code {
    align-items: center;
    gap: 4px;
  }
  .digits {
    font-size: 28px;
    font-weight: 600;
  }
  .tabular {
    font-variant-numeric: tabular-nums;
  }
  .buttons {
    display: flex;
    gap: 8px;
    justify-content: center;
  }
</style>
