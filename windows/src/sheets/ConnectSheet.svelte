<script lang="ts">
  // Choose a computer nearby (or type its address), enter its code, and compare the number: a
  // port of ConnectMacSheet in macos/EditR/Views/OtherMac.swift.
  import { companion, message } from "../lib/bridge";
  import { devices, spaced } from "../lib/devices.svelte";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Icon from "../components/Icon.svelte";

  let { onclose }: { onclose: () => void } = $props();
  let chosen = $state("");
  let address = $state("");
  let code = $state("");
  let working = $state(false);
  let problem = $state("");

  $effect(() => {
    void companion.linkBrowse(true);
    // Windows reports what it finds through callbacks; look again every few seconds.
    const timer = setInterval(() => void devices.load(), 3000);
    return () => {
      clearInterval(timer);
      void companion.linkBrowse(false);
    };
  });

  const nearby = $derived(devices.status?.links.nearby ?? []);
  const number = $derived(working ? (devices.status?.links.number ?? null) : null);
  const digits = $derived(code.replace(/\D/g, ""));
  const valid = $derived(!working && digits.length === 8 && (chosen !== "" || address.trim() !== ""));

  async function connect() {
    if (!valid) return;
    working = true;
    problem = "";
    try {
      const found = nearby.find((n) => n.name === chosen);
      const host = address.trim() || (found ? `${found.host}:${found.port}` : "");
      await companion.linkPair(host, address.trim() ? null : chosen, digits);
      await devices.load();
      onclose();
    } catch (error) {
      problem = message(error);
    } finally {
      working = false;
    }
  }
</script>

<Dialog label="Connect to Another Computer" width={460} persistent={working} {onclose}>
  <form id="connect" class="stack sheet" onsubmit={(e) => (e.preventDefault(), void connect())}>
    <h2 class="t-title2">Connect to Another Computer</h2>
    {#if number}
      <p class="secondary">Check that the other computer shows this number, then choose Pair there.</p>
      <p class="number mono">{spaced(number)}</p>
      <p class="secondary center">Waiting for the other computer…</p>
    {:else}
      <p class="secondary">
        On the other computer, open EditR › Settings › Devices and choose Pair a Phone or Mac (Pair a Phone or Computer on a PC). Then choose it here
        and type its eight-digit code.
      </p>
      {#if !nearby.length}
        <p class="row secondary"><Icon name="wifi" size={16} />Looking for computers with EditR on this network…</p>
      {:else}
        <select class="field" aria-label="Computer" bind:value={chosen}>
          <option value="">Choose a computer</option>
          {#each nearby as n (n.name)}<option value={n.name}>{n.name}</option>{/each}
        </select>
      {/if}
      <input class="field" placeholder="Or its address, such as 192.168.1.20 or a Tailscale name" aria-label="Address" bind:value={address} />
      <input class="field mono" placeholder="Eight-digit code" aria-label="Eight-digit code" inputmode="numeric" bind:value={code} />
    {/if}
    {#if problem}
      <p class="row warn selectable"><Icon name="warning" size={16} />{problem}</p>
    {/if}
  </form>

  {#snippet footer()}
    <Button disabled={working} onclick={onclose}>Cancel</Button>
    <Button kind="primary" type="submit" form="connect" disabled={!valid}>Connect</Button>
  {/snippet}
</Dialog>

<style>
  .sheet {
    gap: 14px;
  }
  h2,
  p {
    margin: 0;
  }
  .number {
    font-size: 36px;
    font-weight: 600;
    text-align: center;
  }
  .center {
    justify-content: center;
    text-align: center;
  }
  .row {
    gap: 8px;
    align-items: flex-start;
  }
  .warn {
    color: var(--caution);
  }
</style>
