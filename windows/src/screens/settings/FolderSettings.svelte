<script lang="ts">
  // Settings › Memory Folder: where memories are saved, switching or moving them, and the
  // private list.
  import { openPath } from "@tauri-apps/plugin-opener";
  import { brain } from "../../lib/brain.svelte";
  import { engine, message } from "../../lib/bridge";
  import Button from "../../components/Button.svelte";
  import Icon from "../../components/Icon.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";
  import SnapshotSettings from "./SnapshotSettings.svelte";

  let { notice = $bindable() }: { notice: string } = $props();
  let ignore = $state("");

  $effect(() => {
    if (!brain.vault?.id) return;
    engine<{ content: string }>(["ignore", "get", ...brain.guardArgs])
      .then((result) => (ignore = result.content))
      .catch((error) => (notice = message(error)));
  });
</script>

<Section
  header="Where your memories are saved"
  footer="Each memory is a Markdown file in this folder. EditR's search index and history are kept separately, in EditR's own data folder."
>
  <Labeled title="Location">
    <span class="selectable path">{brain.vault?.path ?? "No folder chosen"}</span>
  </Labeled>
  {#if brain.vault?.is_cloud_synced}
    <span class="row t-caption secondary"
      ><Icon name="cloud" size={14} />This folder syncs with a cloud service, so it is backed up and available on your other devices.</span
    >
  {/if}
  <div>
    <Button icon="folderOpen" disabled={!brain.vault} onclick={() => brain.vault && void openPath(brain.vault.path)}>Show in File Explorer</Button>
  </div>
</Section>

<Section>
  <Labeled title="Use a different folder" detail="Switch to another folder of memories, such as an Obsidian vault. This folder stays as it is.">
    <Button onclick={() => void brain.choose("open")}>Open Another Folder…</Button>
  </Labeled>
  <Labeled
    title="Move your memories"
    detail="Copy them to an empty folder you choose, such as one in OneDrive. EditR checks the copy, then uses it. The original stays as a backup."
  >
    <Button disabled={!brain.vault} onclick={() => void brain.choose("move")}>Move…</Button>
  </Labeled>
</Section>

<SnapshotSettings />

<Section
  header="Private files and folders"
  footer="EditR, its search and connected AIs skip anything listed here. Write one folder or file per line, such as health/ or journal/2025-*.md. Lines that start with # are notes to yourself."
>
  <textarea class="field mono" aria-label="Private files and folders" rows="5" bind:value={ignore}></textarea>
  <div class="row">
    <span class="spacer"></span>
    <Button
      disabled={!brain.vault}
      onclick={() => void brain.change(["ignore", "set", "--content-stdin"], ignore, () => (notice = "Private list saved."))}>Save Private List</Button
    >
  </div>
</Section>

<style>
  .path {
    max-width: 380px;
    text-align: right;
    word-break: break-all;
  }
</style>
