<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { colors } from "./lib/delegation";
  import { approvalText, stopControls, type Approval } from "./lib/computer";
  import { excerpt, goLiveCommand, listenOptions, readAloud, tooShort } from "./lib/voice";
  import { prefs } from "./lib/prefs.svelte";
  import { message } from "./lib/bridge";

  interface Live {
    heard: string;
    reply: string;
    replyId: number;
    speak: boolean;
    options: string[];
    busy: boolean;
  }
  interface Status {
    driver: string;
    held?: boolean;
    worker?: number;
    step: string;
    pointer: boolean;
    style: string;
    acting?: string;
    running?: boolean;
    approval?: Approval;
    live?: Live;
  }
  let status = $state<Status>();
  const controls = $derived(stopControls(status?.style ?? "both"));
  const approval = $derived(status?.approval);
  const words = $derived(approval && approvalText(approval));
  const live = $derived(status?.live);
  let image = $state<HTMLImageElement>();
  let scale = $state(0);
  let sent = $state("");
  const stop = () => invoke("direct_stop");
  function answer(choice: string) {
    if (!approval || sent === approval.id) return;
    sent = approval.id;
    void invoke("direct_answer", { id: sent, choice }).catch(stop);
  }

  // Go Live: the bubble listens, hands what it hears to Rust, and reads replies aloud.
  let muted = $state(false);
  let speaking = $state(false);
  let target = $state("");
  let partial = $state("");
  let issue = $state("");
  let lastReply = -1;

  // Push to talk listens through a reply, so pressing the key can stop it.
  const pushToTalk = $derived(prefs.values.liveTalkKey !== "");
  function listenNow() {
    if (!live || muted || (speaking && !pushToTalk) || target) return;
    const id = "live-" + crypto.randomUUID();
    target = id;
    partial = "";
    invoke("dictation_start", { target: id, listen: listenOptions(prefs.values), windowsSpeech: prefs.values.windowsSpeech }).catch((error) => {
      if (target !== id) return;
      target = "";
      muted = true;
      issue = message(error);
    });
  }
  function quiet() {
    if (target) void invoke("dictation_stop", { target });
    target = "";
    partial = "";
  }
  function toggleMute() {
    muted = !muted;
    issue = "";
    if (muted) quiet();
    else listenNow();
    void invoke("direct_release");
  }
  async function say(text: string) {
    issue = "";
    try {
      await invoke("golive_say", { text });
    } catch (error) {
      issue = message(error);
    }
  }
  async function voiceAnswer(choice: "once" | "chat") {
    if (!approval || sent === approval.id) return;
    const id = approval.id;
    if (await invoke<boolean>("direct_answer", { id, choice, spoken: true })) sent = id;
    else issue = "Click to answer this one. It may send, pay or delete something.";
  }
  async function heard(text: string) {
    const approving = !!approval && sent !== approval.id;
    const options = live?.options ?? [];
    // Hands-free, a stray word on its own is dropped unless it's a command or an option.
    if (!pushToTalk && prefs.values.liveNearVoiceOnly && tooShort(text) && goLiveCommand(text, options).kind !== "option") return;
    const c = goLiveCommand(text, options, approving, !!status?.held);
    switch (c.kind) {
      case "allow": return voiceAnswer("once");
      case "always": return voiceAnswer(approval?.grant && !approval.confirm ? "chat" : "once");
      case "deny": return answer("deny");
      case "pause": return void invoke("golive_hold", { on: true });
      case "continue": return void invoke("golive_hold", { on: false });
      case "stop": return void stop();
      case "end": return void invoke("golive_stop");
      case "mute": muted = true; return;
      case "option": return say(c.option);
      case "say": return say(c.text);
    }
  }
  function choose(option: string) {
    void invoke("direct_release");
    void say(option);
  }

  $effect(() => {
    // A new reply: read it aloud (not "Stopped." or a refusal), then listen again.
    if (!live) return;
    if (lastReply < 0) { lastReply = live.replyId; return; }
    if (live.replyId === lastReply) return;
    lastReply = live.replyId;
    if (!live.speak || !excerpt(live.reply)) return;
    if (!pushToTalk) quiet();
    speaking = true;
    readAloud(excerpt(live.reply), prefs.values.liveVoice, prefs.values.liveSpeed, () => {
      speaking = false;
      listenNow();
    });
  });
  $effect(() => {
    if (live && !muted && (!speaking || pushToTalk) && !target) listenNow();
  });

  onMount(() => {
    let alive = true;
    let timer: ReturnType<typeof setTimeout>;
    void prefs.load().catch(() => {});
    type Heard = { target: string; listening: boolean; text: string; issue: string; talking?: boolean };
    const off = listen<Heard>("dictation", (e) => {
      if (e.payload.target !== target) return;
      // The talk key went down: stop reading the reply.
      if (e.payload.talking) { window.speechSynthesis?.cancel(); return; }
      partial = e.payload.text;
      if (e.payload.listening) return;
      target = "";
      partial = "";
      if (e.payload.issue) {
        issue = e.payload.issue;
        muted = true;
        return;
      }
      if (e.payload.text.trim()) void heard(e.payload.text);
      listenNow();
    });
    async function refresh() {
      try {
        status = await invoke<Status>("direct_status");
        if (alive) timer = setTimeout(refresh, 120);
      } catch {
        await stop();
      }
    }
    void refresh();
    return () => {
      alive = false;
      clearTimeout(timer);
      quiet();
      window.speechSynthesis?.cancel();
      void off.then((f) => f());
    };
  });
</script>

<main>
  <header>
    <div>
      <strong>{#if status?.pointer}<span aria-hidden="true">➤ </span>{/if}{status?.driver ?? "Direct"}{status?.driver === "Stop test" ? "" : " · " + (status?.acting ?? "Notepad")}</strong>
      <div class="step">{status?.held ? "Paused" : status?.step ?? "Starting…"}</div>
    </div>
    {#if status?.running || !live}
      {#if controls.clickable}
        <button onclick={stop}>Ctrl+Alt+Esc</button>
      {:else if controls.hint}
        <kbd>Ctrl+Alt+Esc</kbd>
      {/if}
      {#if controls.button}<button class="stop" onclick={stop}>Stop</button>{/if}
    {/if}
  </header>
  {#if live}
    <section class="live" aria-label="Go Live">
      <div class="bar">
        <span class="dot" class:on={!!target && !muted} aria-hidden="true">●</span>
        <span class="state" role="status">
          {#if muted}Muted{:else if partial}“{partial}”{:else if speaking}Reading the reply{:else if target}{pushToTalk ? "Hold " + (prefs.values.liveTalkKey === "rightAlt" ? "Right Alt" : "Right Ctrl") + " to talk" : "Listening"}{:else}…{/if}
        </span>
        <button onclick={toggleMute}>{muted ? "Unmute" : "Mute"}</button>
        <button class="stop" onclick={() => void invoke("golive_stop")}>End</button>
      </div>
      {#if live.heard && !partial}<p class="heard" dir="auto">You: “{live.heard}”</p>{/if}
      {#if live.reply}<p class="reply" dir="auto">{live.reply}</p>{/if}
      {#if live.options.length}
        <div class="options">{#each live.options as option}<button onclick={() => choose(option)}>{option}</button>{/each}</div>
      {/if}
      {#if issue}<p role="alert">{issue}</p>{/if}
    </section>
  {/if}
  {#if approval && words}
    <div class="approval" role="dialog" aria-label={words.title}>
      <strong>{words.title}</strong>
      <p dir="auto">{status?.step}</p>
      {#if approval.image}<div class="preview">
        <img bind:this={image} alt={"Screenshot for " + (approval.app ?? "Notepad")} src={"data:image/jpeg;base64," + approval.image}
          onload={() => (scale = image ? image.clientWidth / image.naturalWidth : 0)} />
        {#if status?.pointer && approval.point && image && scale}
          <span class="marker" style:background={colors[status.worker ?? 0]} style:left={approval.point[0] * scale + "px"} style:top={approval.point[1] * scale + "px"}>◉ {status.driver}</span>
        {/if}
      </div>{/if}
      <div>{words.detail}</div>
      {#if live}<div class="hint">{approval.confirm ? "Click to answer: this one can't be answered by voice." : approval.grant ? "Or say “allow”, “always” or “deny”." : "Or say “allow” or “deny”."}</div>{/if}
      <footer>
        <button onclick={() => answer("deny")}>Deny and Stop</button>
        <button onclick={() => answer("once")}>Allow Once</button>
        {#if approval.grant && !approval.confirm}<button onclick={() => answer("chat")}>Allow for Chat</button>{/if}
      </footer>
    </div>
  {/if}
</main>

<style>
  main { height: 100vh; overflow: auto; background: #202129; color: #fafafa; font: 14px "Segoe UI", sans-serif; }
  header, footer, .bar { display: flex; gap: 10px; align-items: center; }
  header { height: 64px; padding: 0 14px; }
  header > div { flex: 1; min-width: 0; }
  span { color: #ffac55; }
  .step { text-overflow: ellipsis; white-space: nowrap; overflow: hidden; }
  .live { padding: 0 14px 10px; display: grid; gap: 6px; }
  .bar .state { flex: 1; min-width: 0; color: #fafafa; text-overflow: ellipsis; white-space: nowrap; overflow: hidden; }
  .dot { color: #707280; font-size: 12px; }
  .dot.on { color: #ff4d4d; animation: pulse 1.2s ease-in-out infinite; }
  @media (prefers-reduced-motion: reduce) { .dot.on { animation: none; } }
  @keyframes pulse { 50% { opacity: 0.35; } }
  .heard { color: #c9cad3; font-style: italic; max-height: 40px; }
  .reply { max-height: 60px; }
  .options { display: flex; flex-wrap: wrap; gap: 6px; }
  .hint { color: #c9cad3; margin-top: 4px; }
  .approval { padding: 12px 16px; }
  p { margin: 0; overflow-wrap: anywhere; max-height: 76px; overflow: auto; white-space: pre-wrap; }
  .preview { position: relative; width: fit-content; margin: 6px auto; max-width: 100%; }
  img { display: block; max-width: 100%; max-height: 170px; }
  .marker { position: absolute; transform: translate(-7px, -10px); color: #211709; background: #ffac55; white-space: nowrap; pointer-events: none; }
  footer { justify-content: flex-end; margin-top: 14px; }
  button { background: #414451; border-radius: 6px; color: white; padding: 8px 12px; border: 1px solid #707280; }
  button:hover { background: #545868; }
  button:focus-visible { outline: 2px solid white; }
  .stop { background: #952e22; }
</style>
