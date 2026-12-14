<script lang="ts">
  // Settings › History, as the Mac's: saved chats and Go Live sessions, each in its own list.
  // Open one to carry on, delete one, or clear everything from the past hour, day, week or
  // month, or all time. Deleted chats go to the Recycle Bin.
  import { brain } from "../../lib/brain.svelte";
  import { chats, type SavedChat } from "../../lib/chats.svelte";
  import { clears, history, spans, toClear, type Clear, type Span } from "../../lib/chatList";
  import { savedWhen } from "../chat/SavedChatView.svelte";
  import Button from "../../components/Button.svelte";
  import Dialog from "../../components/Dialog.svelte";
  import Segmented from "../../components/Segmented.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  let kind = $state<"chats" | "goLive">("chats");
  let search = $state("");
  let span = $state<Span>("day");
  let clear = $state<Clear>("both");
  let deleting = $state<SavedChat | null>(null);
  let clearing = $state(false);
  $effect(() => void chats.reloadSaved());

  const shown = $derived(history(chats.saved, kind, search));
  const doomed = $derived(toClear(chats.saved, span, clear));

  async function open(chat: SavedChat) {
    brain.area = "chat";
    brain.settingsOpen = false;
    await chats.openSaved(chat.id);
  }
  function detail(chat: SavedChat) {
    return [savedWhen(chat.updated), chat.posts ? `${chat.posts} messages` : "", kind === "chats" ? chat.project : ""].filter(Boolean).join(" · ");
  }
</script>

<Section
  header={kind === "chats" ? "Chat history" : "Go Live history"}
  footer={kind === "chats" ? "Every saved chat, newest first. The chat list in Chat shows the same chats." : "Go Live sessions are saved here instead of in your chat list."}
>
  <div class="bar">
    <Segmented label="Show" value={kind} onchange={(k) => (kind = k)} options={[{ value: "chats", label: "Chats" }, { value: "goLive", label: "Go Live" }]} />
    <input class="field" type="search" aria-label="Search" placeholder="Search by title or project" bind:value={search} />
  </div>
  {#if !shown.length}
    <p class="t-caption secondary empty">
      {search.trim() ? "Nothing matches." : kind === "chats" ? "Saved chats show here." : "Sessions you start with Go Live show here."}
    </p>
  {/if}
  {#each shown as chat (chat.id)}
    <div class="row">
      <span class="text">
        <span class="title">{chat.title}</span>
        <span class="t-caption secondary">{detail(chat)}</span>
      </span>
      <Button title="Carry on with this chat in Chat" onclick={() => void open(chat)}>Open</Button>
      <Button kind="subtle" icon="trash" label="Delete {chat.title}" title="Delete this chat" onclick={() => (deleting = chat)} />
    </div>
  {/each}
</Section>

<Section header="Delete history" footer="Deleted chats go to the Recycle Bin, where you can still recover them. Chats you haven't saved yet aren't touched.">
  <Labeled title="Delete from">
    <select class="field" aria-label="Delete from" bind:value={span}>
      {#each Object.entries(spans) as [value, title] (value)}<option {value}>{title}</option>{/each}
    </select>
  </Labeled>
  <Labeled title="Delete">
    <select class="field" aria-label="Delete" bind:value={clear}>
      {#each Object.entries(clears) as [value, title] (value)}<option {value}>{title}</option>{/each}
    </select>
  </Labeled>
  <div class="row">
    <span class="text secondary count">{doomed.length === 1 ? "1 saved chat" : `${doomed.length} saved chats`}</span>
    <Button disabled={!doomed.length} onclick={() => (clearing = true)}>Delete History…</Button>
  </div>
</Section>

{#if deleting}
  {@const chat = deleting}
  <Dialog label="Delete chat" onclose={() => (deleting = null)} width={420}>
    <h2 class="t-title3">Delete “{chat.title}”?</h2>
    <p>The chat's file goes to the Recycle Bin, where you can still recover it.</p>
    {#snippet footer()}
      <Button kind="primary" onclick={() => { deleting = null; void chats.deleteSaved([chat.id]); }}>Move to Recycle Bin</Button>
      <Button onclick={() => (deleting = null)}>Cancel</Button>
    {/snippet}
  </Dialog>
{/if}
{#if clearing}
  <Dialog label="Delete history" onclose={() => (clearing = false)} width={420}>
    <h2 class="t-title3">{doomed.length === 1 ? "Delete 1 chat?" : `Delete ${doomed.length} chats?`}</h2>
    <p>{clears[clear]}, {spans[span].toLowerCase()}, will be moved to the Recycle Bin. Open chats among them close.</p>
    {#snippet footer()}
      <Button kind="primary" onclick={() => { clearing = false; void chats.deleteSaved(doomed.map((c) => c.id)); }}>Move to Recycle Bin</Button>
      <Button onclick={() => (clearing = false)}>Cancel</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .bar {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 8px 12px;
  }
  .bar input {
    flex: 1;
    min-width: 0;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    font-variant-numeric: tabular-nums;
  }
  .empty {
    margin: 0;
    padding: 8px 12px;
  }
</style>
