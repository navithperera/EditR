<script lang="ts">
  // One AI app: its status in words and an icon, Connect, Reconnect or Disconnect, and the
  // result, as the Mac's AIConnectionRow. The setup sheet also offers to send the app's
  // permission requests to EditR once it is connected.
  import { connections, statusOf, type ConnectApp } from "../../lib/connections.svelte";
  import type { IconName } from "../../lib/icons";
  import Activity from "../Activity.svelte";
  import Button from "../Button.svelte";
  import Icon from "../Icon.svelte";
  import Switch from "../Switch.svelte";

  let { app, offersHook = false }: { app: ConnectApp; offersHook?: boolean } = $props();
  const state = $derived(connections.state(app.key));
  const present = $derived(connections.found.includes(app.key));
  const working = $derived(connections.working.includes(app.key));
  const stale = $derived(connections.stale(app.key));
  const warn = $derived(stale || !!state?.error);
  const icon: IconName = $derived(warn ? "warning" : state?.current ? "approve" : present ? "info" : "dismissCircle");
  const note = $derived(connections.notes[app.key]);
</script>

<div class="row">
  <div class="line">
    <span class="text">
      <span class="name">{app.name}</span>
      <span class="t-caption status" class:warn><Icon name={icon} size={12} />{statusOf(state, present)}</span>
    </span>
    {#if working}
      <Activity />
    {:else if connections.connected(app.key)}
      <Button title="Remove EditR from {app.name}'s settings, leaving everything else as it was" onclick={() => void connections.disconnect(app)}>Disconnect</Button>
    {:else if present}
      <Button kind="primary" disabled={!!state?.error} title="Add EditR to {app.name}'s settings. A copy of the file as it was is kept beside it."
        onclick={() => void connections.connect(app)}>{stale ? "Reconnect" : "Connect"}</Button>
    {/if}
  </div>
  {#if note}<p class="t-caption selectable note" class:failed={note.failed}>{note.text}</p>{/if}
  {#if offersHook && app.hook && connections.connected(app.key)}
    <Switch title="Ask for permissions in EditR" detail="When {app.name} would ask you to approve a command or change, it asks in EditR instead."
      checked={connections.hooks[app.hook] ?? false} onchange={(on) => void connections.setHook(app, on)} />
  {/if}
</div>

<style>
  .row {
    display: grid;
    gap: 6px;
    padding: 8px 12px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  .name {
    font-weight: 500;
  }
  .status {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--text-2);
  }
  .status.warn {
    color: var(--caution);
  }
  .note {
    margin: 0;
    color: var(--text-2);
  }
  .note.failed {
    color: var(--danger);
  }
</style>
