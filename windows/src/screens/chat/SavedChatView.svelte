<script lang="ts">
  // A saved chat to read, continue, rename, move or delete, as the Mac's SavedChatView.
  import { chats, type SavedChatContent } from "../../lib/chats.svelte";
  import { savedChatItems } from "../../lib/savedChats.svelte";
  import Button from "../../components/Button.svelte";
  import Icon from "../../components/Icon.svelte";
  import Menu from "../../components/Menu.svelte";
  import Bubble from "../../components/chat/Bubble.svelte";

  let { chat }: { chat: SavedChatContent } = $props();

  const meta = $derived(
    [chat.project, `${chat.messages.length} message${chat.messages.length === 1 ? "" : "s"}`, savedWhen(chat.updated)]
      .filter(Boolean)
      .join(" · "),
  );
  const items = $derived(savedChatItems(chat));
</script>

<script lang="ts" module>
  /** "saved 3 days ago", as the Mac's relative dates. */
  export function savedWhen(iso: string): string {
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) return iso;
    const seconds = Math.round((date.getTime() - Date.now()) / 1000);
    const format = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });
    const units: [Intl.RelativeTimeFormatUnit, number][] = [
      ["year", 31536000],
      ["month", 2592000],
      ["week", 604800],
      ["day", 86400],
      ["hour", 3600],
      ["minute", 60],
    ];
    for (const [unit, size] of units) if (Math.abs(seconds) >= size) return `saved ${format.format(Math.round(seconds / size), unit)}`;
    return "saved just now";
  }
</script>

<div class="saved">
  <header>
    <div class="heading">
      <h1 class="t-title2 title selectable">{chat.title}</h1>
      <span class="t-callout secondary">{meta}</span>
    </div>
    <Menu {items} label="Chat actions" title="Rename, move or delete this chat" align="right">
      {#snippet trigger()}<Icon name="moreCircle" />{/snippet}
    </Menu>
    <Button
      kind="primary"
      icon="onAir"
      title="Go on air with this chat's messages. Invite AIs again with the new room code."
      onclick={() => void chats.continueSaved(chat.id)}>Continue This Chat</Button
    >
  </header>
  <div class="posts scroll">
    {#each chat.messages as post, i (post.id)}
      <Bubble {post} showName={i === 0 || chat.messages[i - 1].sender !== post.sender} />
    {/each}
  </div>
</div>

<style>
  .saved {
    flex: 1;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
  }
  header {
    display: flex;
    align-items: flex-start;
    gap: 14px;
    padding: 18px 22px 12px;
    border-bottom: 1px solid var(--hairline);
  }
  .heading {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .title {
    margin: 0;
  }
  .posts {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 22px;
  }
</style>
