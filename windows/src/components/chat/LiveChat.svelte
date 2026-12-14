<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { message } from "../../lib/bridge";
  import { brain } from "../../lib/brain.svelte";
  import { chats, type ChatView } from "../../lib/chats.svelte";
  import { dictation } from "../../lib/dictation.svelte";
  import { prefs } from "../../lib/prefs.svelte";
  import { currentTurn, excerpt, listenOptions, liveCommand, readAloud, tooShort, withoutAINotes } from "../../lib/voice";
  import Button from "../Button.svelte";

  let { view, close }: { view: ChatView; close: () => void } = $props();
  const room = $derived(view.chat.id);
  const audience = $derived(view.members.people.map((p) => p.name).join(", "));
  let active = $state("");
  let listening = $state(false);
  let waiting = $state(false);
  let speaking = $state(false);
  let transcript = $state("");
  let issue = $state("");
  let reply = $state("");
  let ready = $state(false);
  let through = $state(0);
  let timeout: ReturnType<typeof setTimeout> | undefined;
  let subscribed = "";
  const paused = $derived(!listening && !speaking && !waiting);
  const pushToTalk = $derived(prefs.values.liveTalkKey !== "");
  const keyName = $derived(prefs.values.liveTalkKey === "rightAlt" ? "Right Alt" : "Right Ctrl");

  function mute() {
    const target = active;
    active = "";
    clearTimeout(timeout);
    if (target && listening) void invoke("dictation_stop", { target });
    if (speaking) window.speechSynthesis?.cancel();
    listening = waiting = speaking = false;
  }
  function end() { mute(); close(); }
  async function start(overReply = false) {
    if (!ready || !(paused || (overReply && pushToTalk && speaking && !listening)) || document.hidden || room !== chats.shown || !audience || view.council.on) return;
    subscribed = audience;
    issue = transcript = "";
    const target = "live-" + crypto.randomUUID();
    active = target;
    listening = true;
    timeout = setTimeout(() => { if (active === target && (waiting || listening)) { mute(); issue = "Live timed out."; } }, 120000);
    try {
      await invoke("dictation_start", { target, listen: listenOptions(prefs.values), windowsSpeech: prefs.values.windowsSpeech });
      if (target !== active) void invoke("dictation_stop", { target });
    } catch (error) {
      if (target === active) { mute(); issue = message(error); }
    }
  }
  type Heard = { target: string; listening: boolean; text: string; issue: string; talking?: boolean };
  async function heard(event: Heard) {
    if (!currentTurn(active, event.target, room, chats.shown) || !listening) return;
    if (document.hidden || audience !== subscribed || view.council.on) { mute(); return; }
    // The talk key went down: stop reading the reply.
    if (event.talking) { if (speaking) window.speechSynthesis?.cancel(); return; }
    transcript = event.text;
    if (event.listening) return;
    listening = false;
    if (event.issue) { mute(); issue = event.issue; return; }
    // Hands-free, a stray word on its own is most likely someone nearby: listen again.
    if (!pushToTalk && prefs.values.liveNearVoiceOnly && tooShort(event.text)) {
      transcript = "";
      if (!speaking && !waiting) void start();
      return;
    }
    const command = liveCommand(event.text);
    if (command === "end") { end(); return; }
    if (command !== "say") { mute(); return; }
    through = view.posts.at(-1)?.id ?? 0;
    waiting = true;
    try {
      await invoke("chat_action", { id: room, action: "say", params: { text: transcript, spoken: true } });
      if (event.target === active) await chats.refresh();
    } catch (error) {
      if (event.target === active) { mute(); issue = message(error); }
    }
  }
  $effect(() => {
    if (active && (room !== chats.shown || audience !== subscribed || view.council.on || brain.settingsOpen)) mute();
    if (waiting && view.issue) { issue = view.issue; mute(); return; }
    if (!waiting || view.chat.typing.length || view.chat.busy) return;
    const last = view.posts.at(-1);
    if (!last || last.kind === "owner" || last.id <= through) return;
    waiting = false;
    clearTimeout(timeout);
    reply = withoutAINotes(last.message);
    speaking = true;
    // Push to talk listens through the reply; `start` switches `active` before its first await.
    if (pushToTalk) void start(true);
    const target = active;
    readAloud(excerpt(last.message), prefs.values.liveVoice, prefs.values.liveSpeed, () => {
      if (active !== target) return;
      timeout = setTimeout(() => {
        if (active !== target) return;
        speaking = false;
        void start();
      }, 450);
    });
  });
  onMount(() => {
    void dictation.watch();
    let disposed = false;
    const visible = listen<boolean>("main-visible", (e) => { if (!e.payload) mute(); });
    const off = listen<Heard>("dictation", (e) => void heard(e.payload));
    void off.then(() => { if (!disposed) ready = true; });
    const hide = () => { if (document.hidden) mute(); };
    document.addEventListener("visibilitychange", hide);
    return () => {
      disposed = true;
      mute();
      document.removeEventListener("visibilitychange", hide);
      void off.then((stop) => stop());
      void visible.then((stop) => stop());
    };
  });
</script>

<div class="card live">
  <strong>Live voice · {listening ? "Listening" : waiting ? "Waiting for a reply" : speaking ? "Playing reply" : "Muted"}</strong>
  <p class="secondary">{!audience ? "Add an AI to the chat to start." : pushToTalk ? "Hold " + keyName + " while you speak; when you let go, it's posted to this chat with " + audience + ". Pressing it stops a reply." : "After a pause, speech is posted to this chat with " + audience + ". Listening pauses during replies."}</p>
  {#if transcript}<p class="selectable"><em>“{transcript}”</em></p>{/if}
  {#if reply}<p class="selectable">{reply}</p>{/if}
  {#if issue}<p role="alert">{issue}</p>{/if}
  <div class="row">
    {#if paused}
      <Button icon="mic" disabled={!ready || !audience || view.council.on || view.chat.busy} onclick={() => start()}>Start Listening</Button>
      <Button onclick={() => brain.openSettings("voice")}>Voice</Button>
    {:else}
      <Button onclick={mute}>{speaking ? "Stop Speaking" : "Mute"}</Button>
    {/if}
    <Button onclick={end}>End</Button>
  </div>
</div>
<style>
  .live { display: grid; gap: 8px; padding: 12px; max-height: 38vh; overflow: auto; }
  p { margin: 0; overflow-wrap: anywhere; }
</style>
