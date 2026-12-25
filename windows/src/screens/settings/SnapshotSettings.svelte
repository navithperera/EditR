<script lang="ts">
  // Snapshots of the memories and their history in a folder on another disk.
  import { onMount } from "svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { brain } from "../../lib/brain.svelte";
  import { snapshotDate } from "../../lib/checkUp";
  import { size } from "../../lib/format";
  import { prefs } from "../../lib/prefs.svelte";
  import { keep, snapshots } from "../../lib/snapshots.svelte";
  import Button from "../../components/Button.svelte";
  import Icon from "../../components/Icon.svelte";
  import Switch from "../../components/Switch.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  onMount(() => void snapshots.load());

  function daily(on: boolean) {
    prefs.set("snapshotDaily", on);
    if (on && brain.vault) void snapshots.runIfDue();
  }
</script>

<Section
  header="Snapshots"
  footer="A snapshot holds your memory folder and its whole history in one file. History is otherwise kept only on this PC's disk. Restoring unpacks one into a new folder; nothing you have now is changed."
>
  <Labeled title="Keep snapshots in" detail={snapshots.folder || "No folder chosen. Choose one on another disk, such as an external drive."}>
    <Button onclick={() => void snapshots.choose()}>{snapshots.folder ? "Change…" : "Choose…"}</Button>
  </Labeled>
  <Switch
    title="Make a snapshot each day"
    detail="While EditR is open and the folder's drive is connected. The newest {keep} are kept."
    checked={prefs.values.snapshotDaily}
    disabled={!snapshots.folder}
    onchange={daily}
  />
  <div class="row">
    <Button icon="drive" disabled={!snapshots.folder || snapshots.working || !brain.vault} onclick={() => void snapshots.make()}
      >{snapshots.working ? "Working…" : "Make Snapshot Now"}</Button
    >
    <span class="spacer"></span>
    <Button disabled={snapshots.working} onclick={() => void snapshots.restore()}>Restore from Snapshot…</Button>
  </div>
  {#if snapshots.issue}<p class="row issue" role="alert"><Icon name="warning" size={14} />{snapshots.issue}</p>{/if}
  {#each snapshots.entries.slice(0, 5) as entry (entry.file)}
    <Labeled title={snapshotDate(entry.when)} detail={size(entry.bytes)}>
      <Button title="Show in File Explorer" onclick={() => void revealItemInDir(entry.file)}>Show</Button>
    </Labeled>
  {/each}
</Section>

<style>
  .issue {
    margin: 0;
    color: var(--caution);
  }
</style>
