<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { colors } from "./lib/delegation";
  import { stopControls } from "./lib/computer";

  interface Status {
    driver: string;
    held?: boolean;
    worker?: number;
    step: string;
    pointer: boolean;
    style: string;
    approval?: { id: string; image: string; full: boolean; confirm: boolean; grant: boolean; point?: [number, number] };
  }
  let status = $state<Status>();
  const controls = $derived(stopControls(status?.style ?? "both"));
  const approval = $derived(status?.approval);
  let image = $state<HTMLImageElement>();
  let scale = $state(0);
  let sent = $state("");
  const stop = () => invoke("direct_stop");
  function answer(choice: string) {
    if (!approval || sent === approval.id) return;
    sent = approval.id;
    void invoke("direct_answer", { id: sent, choice }).catch(stop);
  }
  onMount(() => {
    let live = true;
    let timer: ReturnType<typeof setTimeout>;
    async function refresh() {
      try {
        status = await invoke<Status>("direct_status");
        if (live) timer = setTimeout(refresh, 120);
      } catch {
        await stop();
      }
    }
    void refresh();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  });
</script>

<main>
  <header>
    <div>
      <strong>{#if status?.pointer}<span aria-hidden="true">➤ </span>{/if}{status?.driver ?? "Direct"}{status?.driver === "Stop test" ? "" : " · Notepad"}</strong>
      <div class="step">{status?.held ? "Paused by phone" : status?.step ?? "Starting…"}</div>
    </div>
    {#if controls.clickable}
      <button onclick={stop}>Ctrl+Alt+Esc</button>
    {:else if controls.hint}
      <kbd>Ctrl+Alt+Esc</kbd>
    {/if}
    {#if controls.button}<button class="stop" onclick={stop}>Stop</button>{/if}
  </header>
  {#if approval}
    <div class="approval" role="dialog" aria-label="Allow input in Notepad?">
      <strong>{approval.confirm ? "Review this edit or action" : "Allow input in Notepad?"}</strong>
      <p dir="auto">{status?.step}</p>
      <div class="preview">
        <img bind:this={image} alt="Approved Notepad window" src={"data:image/jpeg;base64," + approval.image}
          onload={() => (scale = image ? image.clientWidth / image.naturalWidth : 0)} />
        {#if status?.pointer && approval.point && image && scale}
          <span class="marker" style:background={colors[status.worker ?? 0]} style:left={approval.point[0] * scale + "px"} style:top={approval.point[1] * scale + "px"}>◉ {status.driver}</span>
        {/if}
      </div>
      <div>{approval.full ? "Keyboard and pointer" : "Pointer only"} · Edits always ask again.</div>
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
  header, footer { display: flex; gap: 10px; align-items: center; }
  header { height: 64px; padding: 0 14px; }
  header > div { flex: 1; min-width: 0; }
  span { color: #ffac55; }
  .step { text-overflow: ellipsis; white-space: nowrap; overflow: hidden; }
  .approval { padding: 12px 16px; }
  p { overflow-wrap: anywhere; max-height: 76px; overflow: auto; white-space: pre-wrap; }
  .preview { position: relative; width: fit-content; margin: 6px auto; max-width: 100%; }
  img { display: block; max-width: 100%; max-height: 170px; }
  .marker { position: absolute; transform: translate(-7px, -10px); color: #211709; background: #ffac55; white-space: nowrap; pointer-events: none; }
  footer { justify-content: flex-end; margin-top: 14px; }
  button { background: #414451; border-radius: 6px; color: white; padding: 8px 12px; border: 1px solid #707280; }
  button:hover { background: #545868; }
  button:focus-visible { outline: 2px solid white; }
  .stop { background: #952e22; }
</style>
