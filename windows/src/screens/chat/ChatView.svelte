<script lang="ts">
  import SoloChip from "../../components/chat/SoloChip.svelte";
  import LiveChat from "../../components/chat/LiveChat.svelte";
  import ThinkingMark from "../../components/ThinkingMark.svelte";
  import LiveMark from "../../components/chat/LiveMark.svelte";
  import DictationMark from "../../components/chat/DictationMark.svelte";
  import { prefs } from "../../lib/prefs.svelte";
  // One chat, as the Mac's ChatView: the owner, the AIs EditR runs and any AI chats invited in.
  // In Group mode each AI answers in turn; in Council mode they work each question out together
  // and answer as MixR, with how the council worked folded under each answer.
  import { tick } from "svelte";
  import { budgetSummary, bytes, colourOf } from "../../lib/chat";
  import { chats, type ChatView } from "../../lib/chats.svelte";
  import { dictation, withSpeech } from "../../lib/dictation.svelte";
  import Avatar from "../../components/chat/Avatar.svelte";
  import Bubble from "../../components/chat/Bubble.svelte";
  import CouncilMore from "../../components/chat/CouncilMore.svelte";
  import CouncilWork from "../../components/chat/CouncilWork.svelte";
  import EffortSlider from "../../components/chat/EffortSlider.svelte";
  import MixRMark from "../../components/chat/MixRMark.svelte";
  import SaveChat from "../../components/chat/SaveChat.svelte";
  import { brain } from "../../lib/brain.svelte";
  import Button from "../../components/Button.svelte";
  import Icon from "../../components/Icon.svelte";
  import Menu, { type MenuItem } from "../../components/Menu.svelte";
  import Segmented from "../../components/Segmented.svelte";
  import PermissionBadge from "../../components/permissions/PermissionBadge.svelte";

  let { view }: { view: ChatView } = $props();

  let live = $state(false);
  let draft = $state("");
  let saving = $state(false);
  let more = $state(false);
  let scroller: HTMLDivElement | undefined = $state();
  let field: HTMLTextAreaElement | undefined = $state();
  let shownId = "";
  let draftTimer: ReturnType<typeof setTimeout> | undefined;
  // Each chat keeps its unsent draft while you look at others.
  $effect(() => {
    if (view.chat.id !== shownId) {
      live = chats.openVoice;
      chats.openVoice = false;
      shownId = view.chat.id;
      draft = view.draft;
    }
  });
  function typed() {
    clearTimeout(draftTimer);
    const id = view.chat.id;
    const text = draft;
    draftTimer = setTimeout(() => void chats.keepDraft(id, text), 300);
    fit();
  }
  /** Speak the message: what's heard goes after what was typed, and Enter still sends. */
  function speak() {
    const before = draft;
    void dictation.toggle("chat", (heard) => {
      draft = withSpeech(before, heard);
      typed();
    });
  }
  const hearing = $derived(dictation.listening === "chat");
  /** Live's microphone level, for the bars and glow on the Live button. */
  const liveLevel = $derived(live && dictation.level.target.startsWith("live-") ? dictation.level.value : 0);
  // Stop listening when the chat is left.
  $effect(() => () => {
    if (dictation.listening === "chat") void dictation.stop();
  });

  function fit() {
    if (!field) return;
    field.style.height = "auto";
    field.style.height = `${Math.min(field.scrollHeight, 20 * 22 + 16)}px`;
  }

  const council = $derived(view.council);
  const people = $derived(view.members.people);
  const tooLong = $derived(bytes(draft) > view.messageLimit);
  const title = $derived(view.chat.live && view.posts.length ? view.chat.title : "Chat");
  // Solo, Group or Council: Solo when the room says so, as on the Mac.
  const mode = $derived(view.mode ?? (council.on ? "council" : "group"));
  const solo = $derived(mode === "solo");
  const status = $derived.by(() => {
    if (council.running) {
      const round = council.live.at(-1)?.round ?? 0;
      const lead = [...council.live].reverse().find((e) => e.role === "leader")?.speaker ?? people.find((p) => p.member)?.name ?? "";
      return `The council is working · round ${Math.max(round, 1)} · ${lead} leads`;
    }
    const mode = solo ? "Solo" + (view.solo?.member ? " · " + view.solo.member : "") : council.on ? "Council" : "Group";
    if (!view.chat.live) return mode;
    const saved = view.autosave
      ? view.chatId
        ? `saved as “${view.chatTitle}”`
        : "saves as it goes"
      : view.chatId
        ? `continuing “${view.chatTitle}”`
        : "not saved";
    return `${mode} · ${view.chat.onAir ? "on air" : "off air"} · ${saved}`;
  });
  const menu: MenuItem[] = $derived([
    { label: "Stay Tuned", checked: view.stayTuned, action: () => void chats.act("stayTuned", { on: !view.stayTuned }) },
    { label: "Save History", checked: view.autosave, action: () => void chats.act("history", { on: !view.autosave }) },
    "separator",
    {
      label: view.chatId ? "Name…" : "Save…",
      icon: view.chatId ? "edit" : "save",
      disabled: !view.posts.length,
      action: () => (saving = true),
    },
  ]);

  // The council's clock, ticking between updates.
  let started = $state<number | null>(null);
  let now = $state(Date.now());
  $effect(() => {
    started = council.running && council.seconds !== null ? Date.now() - council.seconds * 1000 : null;
  });
  $effect(() => {
    if (!council.running) return;
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
  const elapsed = $derived(started ? Math.max(0, Math.floor((now - started) / 1000)) : 0);

  // Follow the latest message, and the council's steps while it works.
  $effect(() => {
    void view.posts.at(-1)?.id;
    void council.live.length;
    void view.chat.typing.length;
    void tick().then(() => scroller?.scrollTo({ top: scroller.scrollHeight, behavior: "smooth" }));
  });

  async function send() {
    if (council.running || tooLong || !draft.trim()) return;
    const text = draft;
    draft = "";
    clearTimeout(draftTimer);
    void chats.keepDraft(view.chat.id, "");
    await tick();
    fit();
    const sent = await chats.act("say", { text });
    if (sent === undefined) draft = text;
  }
  function key(event: KeyboardEvent) {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void send();
    }
  }
</script>

<div class="chat">
  <header>
    <div class="heading">
      <div class="title-line">
        <h1 class="t-title title">{title}</h1>
        <PermissionBadge />
        <Button kind="subtle" icon="laptop" label="Computer Use" title="Computer Use for this chat" onclick={() => brain.openSettings("computer")} />
      </div>
      <div class="status t-callout secondary">
        {#if view.chat.onAir}<span class="on-air" aria-hidden="true"></span>{/if}
        <span class="status-text">{status}</span>
      </div>
      <div class="controls">
        <span title="Solo: one AI answers, and the effort slider picks which model. Group: each AI answers in turn. Council: they work it out together and answer as one (MixR).">
          <Segmented
            label="Mode"
            value={mode}
            disabled={council.running}
            onchange={(next) => void chats.act("mode", { mode: next })}
            options={[
              { value: "solo", label: "Solo" },
              { value: "group", label: "Group" },
              { value: "council", label: "Council" },
            ]}
          />
        </span>
        {#if view.chat.live}
          <Menu items={menu} label="Chat" title="Stay Tuned for invited AI chats, saving and the chat's name">
            {#snippet trigger()}<Icon name="moreCircle" /><span>Chat</span>{/snippet}
          </Menu>
        {/if}
      </div>
    </div>
  </header>

  {#if view.issue}
    <div class="issue t-callout">
      <span class="warning"><Icon name="warning" /></span>
      <span class="selectable">{view.issue}</span>
      <Button kind="subtle" onclick={() => void chats.act("dismiss")}>Dismiss</Button>
    </div>
  {/if}

  <div class="posts scroll" bind:this={scroller}>
    {#if !view.posts.length}
      <div class="empty">
        <Icon name={council.on ? "council" : "onAir"} size={28} />
        <span class="secondary">
          {!people.length
            ? "Add AIs EditR runs, or invite AI chats you already have, from the list beside the chat."
            : council.on
              ? "Ask anything. The council works it out together and replies as one."
              : "Say hello. Each AI answers in turn; @Name one to hear only from it."}
        </span>
      </div>
    {/if}
    {#each view.posts as post, i (post.id)}
      <div class="post">
        <Bubble {post} showName={i === 0 || view.posts[i - 1].sender !== post.sender} />
        {#if council.outcomes[String(post.id)]}<CouncilWork outcome={council.outcomes[String(post.id)]} />{/if}
      </div>
    {/each}
    {#each view.chat.typing as name (name)}
      <div class="typing">
        {#if prefs.values.style === "retro"}
          <Avatar {name} onDevice size={28} />
        {:else}
          <span class="hop"><Avatar {name} onDevice size={28} /></span>
        {/if}
        <ThinkingMark tint={colourOf(name)} />
        <span class="t-caption secondary">{name} is writing…</span>
      </div>
    {/each}
    {#if council.running}
      <div class="card working" role="status">
        <MixRMark active size={28} />
        <div class="working-text">
          <span class="t-caption secondary"
            >Working it out · {Math.floor(elapsed / 60)}:{String(elapsed % 60).padStart(2, "0")} · {chats.setup
              ? budgetSummary(chats.setup.budget)
              : ""}</span
          >
          <CouncilWork events={council.live.slice(-3)} />
        </div>
      </div>
    {/if}
  </div>

  {#if live && !council.on}
    {#key view.chat.id}<LiveChat {view} close={() => (live = false)} />{/key}
  {/if}
  <div class="composer">
    <div class="line">
      <textarea
        class="field message"
        rows="1"
        placeholder={council.on ? "Ask the council…" : solo ? "Message " + (view.solo?.stops[view.solo.level ?? view.solo.start]?.name ?? "the AI") : "Message the chat · @Name to address an AI"}
        aria-label="Message"
        bind:this={field}
        bind:value={draft}
        oninput={typed}
        onkeydown={key}
      ></textarea>
      {#if tooLong}<span class="t-caption too-long">{bytes(draft)} / {view.messageLimit} bytes</span>{/if}
      <button
        type="button"
        class="mic"
        class:hearing
        title={hearing ? "Stop listening" : "Speak your message. EditR listens on this PC until you press this again."}
        aria-label={hearing ? "Stop listening" : "Speak"}
        aria-pressed={hearing}
        disabled={live}
        onclick={speak}
      >
        <DictationMark listening={hearing} level={dictation.levelFor("chat")} />
      </button>
      {#if !council.on}
        <button
          type="button"
          class="live-button"
          aria-pressed={live}
          aria-label={live ? "End Live" : "Go Live"}
          title={live ? "End Live voice in this chat" : "Talk with the chat hands-free: speak, and the replies are read to you"}
          disabled={hearing && !live}
          onclick={() => (live = !live)}
        >
          <LiveMark on={live} level={liveLevel} />
        </button>
      {/if}
      {#if solo && view.solo}<SoloChip solo={view.solo} disabled={view.chat.busy} />{/if}
      {#if council.running}
        <Button kind="primary" icon="stop" title="Stop the council" onclick={() => void chats.act("stop")}>Stop</Button>
      {:else}
        <button type="button" class="send" title="Send (Enter)" aria-label="Send" disabled={tooLong || !draft.trim()} onclick={send}>
          <Icon name="send" size={26} />
        </button>
      {/if}
    </div>
    {#if dictation.issueFor("chat")}
      <span class="t-caption issue row tight"><Icon name="warning" size={12} />{dictation.issueFor("chat")}</span>
    {/if}
    {#if council.on && chats.setup}
      <div class="line effort-line">
        <EffortSlider budget={chats.setup.budget} onchange={(budget) => void chats.changeSetup("budget", { budget })} />
        <Button icon="options" title="Budget by rounds, time or usage, and how readily the council changes its lead" onclick={() => (more = true)}
          >More</Button
        >
      </div>
    {/if}
  </div>
</div>

{#if saving}<SaveChat {view} onclose={() => (saving = false)} />{/if}
{#if more}<CouncilMore onclose={() => (more = false)} />{/if}

<style>
  .chat {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    height: 100%;
  }
  header {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 18px 22px 12px;
    padding-inline: max(18px, (100% - 760px) / 2);
    border-bottom: 1px solid var(--hairline);
  }
  .heading {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }
  .title-line {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .title {
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .status-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .on-air {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 999px;
    background: #ff3b30;
    animation: pulse 1.6s ease-in-out infinite;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 10px;
    padding-top: 4px;
  }
  .issue {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 22px 0;
    padding-inline: max(18px, (100% - 760px) / 2);
  }
  .warning {
    display: inline-flex;
    color: var(--caution);
  }
  .posts {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 22px;
    padding-inline: max(18px, (100% - 760px) / 2);
  }
  .post {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding-top: 60px;
    text-align: center;
    color: var(--text-2);
  }
  .typing {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .hop {
    display: inline-flex;
    animation: hop 0.9s ease-in-out infinite;
  }
  .working {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 12px;
  }
  .working-text {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .composer {
    /* One row height for the message box, microphone, Live, the Solo chip and Send, as the
       Mac's ComposerRow. */
    --composer-row: 30px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 18px;
    padding-inline: max(18px, (100% - 760px) / 2);
    border-top: 1px solid var(--hairline);
    background: var(--surface);
    container-type: inline-size;
  }
  :global([data-style="native"]) .composer {
    background: transparent;
  }
  .line {
    display: flex;
    align-items: flex-end;
    gap: 8px;
  }
  .line > :global(*) {
    min-height: var(--composer-row);
  }
  .line > :global(*:not(.message)) {
    flex: none;
  }
  /* In a narrow chat the message box takes the whole row and its buttons sit under it, on the
     right, so nothing runs past the chat into the AIs beside it. */
  @container (max-width: 480px) {
    .line:not(.effort-line) {
      flex-wrap: wrap;
      justify-content: flex-end;
      row-gap: 8px;
    }
    .line .message {
      flex-basis: 100%;
    }
    .line > :global(*:not(.message)) {
      flex-shrink: 1;
      min-width: 0;
    }
  }
  .live-button {
    display: inline-flex;
    align-items: center;
    padding: 0;
    border: none;
    background: none;
    color: inherit;
    border-radius: 999px;
  }
  .live-button:disabled {
    opacity: 0.45;
  }
  .effort-line {
    align-items: center;
    gap: 14px;
  }
  .message {
    flex: 1;
    resize: none;
    min-height: var(--composer-row);
    max-height: min(456px, 50vh);
    padding: 4px 12px;
    line-height: 20px;
  }
  .too-long {
    color: var(--caution);
    align-self: center;
  }
  .send {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--composer-row);
    height: var(--composer-row);
    padding: 0;
    border: none;
    background: none;
    color: var(--primary);
    border-radius: 999px;
  }
  .mic {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--composer-row);
    height: var(--composer-row);
    padding: 0;
    border: none;
    background: none;
    color: var(--text-2);
    border-radius: 999px;
  }
  .mic:hover {
    background: var(--secondary-container);
  }
  .mic.hearing {
    color: var(--danger);
  }
  .issue {
    color: var(--warning, var(--danger));
  }
  .send:disabled {
    color: var(--text-2);
    opacity: 0.45;
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
  @keyframes hop {
    50% {
      translate: 0 -2px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .on-air,
    .hop {
      animation: none;
    }
  }
</style>
