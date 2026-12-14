<script lang="ts">
  // One message: the owner's on the right in the accent colour, everyone else's on the left in
  // their own colour with their avatar, name and time, as on the Mac.
  import { colourOf } from "../../lib/chat";
  import type { Post } from "../../lib/chats.svelte";
  import Icon from "../Icon.svelte";
  import Avatar from "./Avatar.svelte";

  let { post, showName }: { post: Post; showName: boolean } = $props();
  const mine = $derived(post.kind === "owner");
  const tint = $derived(mine ? "var(--primary)" : colourOf(post.sender));
  const time = $derived(new Date(post.date).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }));
</script>

<div class="bubble-row" class:mine>
  {#if !mine}
    <span class="avatar" style:visibility={showName ? "visible" : "hidden"}>
      <Avatar name={post.sender} onDevice={post.kind === "onDevice"} size={28} />
    </span>
  {/if}
  <div class="stack">
    {#if showName && !mine}
      <span class="name t-caption" style:color={tint}>
        {post.sender}
        {#if post.kind === "onDevice"}<span class="secondary" title="Runs on this PC"><Icon name="laptop" size={12} /></span>{/if}
      </span>
    {/if}
    <div class="bubble selectable" style:--tint={tint}>{#if post.spoken}<Icon name="mic" size={14} /> <em>“{post.message}”</em>{:else}{post.message}{/if}</div>
    <span class="t-caption2 time">{time}</span>
  </div>
</div>

<style>
  .bubble-row {
    display: flex;
    align-items: flex-end;
    gap: 8px;
    padding-right: 80px;
  }
  .bubble-row.mine {
    justify-content: flex-end;
    padding-right: 0;
    padding-left: 80px;
  }
  .avatar {
    display: inline-flex;
  }
  .stack {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    min-width: 0;
  }
  .mine .stack {
    align-items: flex-end;
  }
  .name {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-weight: 600;
  }
  .bubble {
    padding: 8px 12px;
    border-radius: 16px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    background: color-mix(in srgb, var(--tint) 14%, transparent);
    border: 1px solid color-mix(in srgb, var(--tint) 30%, transparent);
  }
  .mine .bubble {
    background: var(--tint);
    border-color: transparent;
    color: var(--on-primary);
  }
  :global([data-style="folio"]) .bubble {
    border-radius: 6px;
  }
  :global([data-style="bloom"]) .bubble {
    border-radius: 20px;
  }
  .time {
    color: var(--text-2);
    opacity: 0.7;
  }
</style>
