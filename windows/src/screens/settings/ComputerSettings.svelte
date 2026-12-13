<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { message } from "../../lib/bridge";
  import { stillCurrent, type Permissions, type Preview } from "../../lib/computer";
  import Button from "../../components/Button.svelte";
  import Dialog from "../../components/Dialog.svelte";
  import Activity from "../../components/Activity.svelte";

  let info = $state<Permissions>();
  let result = $state<Preview>();
  let question = $state<"sample" | "notepad">();
  let busy = $state(false);
  let issue = $state("");
  let generation = 0;
  let sample = $state(false);
  const check = () => invoke<Permissions>("computer_permissions");

  function clear() {
    generation++;
    result = undefined;
    question = undefined;
    if (busy) void invoke("computer_stop");
    busy = false;
    issue = "";
  }

  async function refresh() {
    clear();
    const id = generation;
    info = undefined;
    try {
      const status = await check();
      if (id === generation) info = status;
    } catch (error) {
      if (id === generation) issue = message(error);
    }
  }

  onMount(() => {
    void refresh();
    return clear;
  });

  async function capture() {
    const target = question;
    if (!info || !target) return;
    clear();
    sample = target === "sample";
    const id = generation;
    busy = true;
    try {
      const frame = await invoke<Preview>("computer_preview", { approved: target === "sample" ? "sample" : info.notepad });
      if (id === generation) result = frame;
    } catch (error) {
      if (id === generation) issue = message(error);
    } finally {
      if (id === generation) busy = false;
    }
  }

  $effect(() => {
    const before = info;
    if (!result || !before?.notepad || sample) return;
    let current = true;
    const timer = setInterval(async () => {
      const now = await check().catch(() => null);
      if (current && (!now || !stillCurrent(before, now))) void refresh();
    }, 500);
    return () => {
      current = false;
      clearInterval(timer);
    };
  });
</script>

<h2 class="t-headline">Permissions</h2>
<div class="card stack">
  {#if info}
    <div class="row">Window capture <span class="spacer"></span>{info.supported ? "Ask each time" : "Unavailable"}</div>
    <div class="row">UI Automation <span class="spacer"></span>{info.automation ? "Available" : "Unavailable"}</div>
    {#if !info.supported}
      <p class="secondary">Check Windows screenshot permissions and install Windows updates before trying again.</p>
    {/if}
    {#if !info.automation}<p class="secondary">Windows accessibility services are unavailable. Restart Windows and check again.</p>{/if}
  {:else if !issue}
    <div role="status"><Activity /> Checking Windows…</div>
  {/if}
  <p class="secondary">Read only. EditR cannot click or type. Each preview stays in memory on this PC and isn’t sent to an AI.</p>
  <Button disabled={busy} onclick={refresh}>Check Again</Button>
</div>

<h2 class="t-headline">Preview one window</h2>
<div class="card stack">
  <p>Try a sample, or open one Notepad window and choose Check Again. Keep it visible and still. Other windows and the desktop are excluded.</p>
  <div class="row">
    <Button disabled={!info?.supported || busy} onclick={() => (question = "sample")}>Try Sample…</Button>
    <Button disabled={!info?.supported || !info.notepad || busy} onclick={() => (question = "notepad")}>Preview Notepad…</Button>
  </div>
  {#if busy}
    <div role="status"><Activity /> Taking one screenshot…</div>
    <Button onclick={clear}>Stop</Button>
  {:else if result}
    <img src={"data:image/jpeg;base64," + result.picture} alt="Approved window preview" />
    <div class="row"><span class="secondary">{result.text}</span><span class="spacer"></span><Button onclick={clear}>Clear</Button></div>
  {/if}
  {#if issue}<p role="alert">{issue}</p>{/if}
</div>

{#if question}
  <Dialog label="Allow one screenshot?" onclose={() => (question = undefined)}>
    <h2 class="t-title2">Allow one screenshot?</h2>
    <p>{question === "sample" ? "EditR will open and capture a temporary sample window." : "Everything visible in the single Notepad window, including tab names, will appear here. Close sensitive documents first."}</p>
    {#snippet footer()}
      <Button onclick={() => (question = undefined)}>Cancel</Button>
      <Button kind="primary" onclick={capture}>Allow Once</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  h2 { margin: 20px 0 8px; }
  .card { padding: 16px; }
  p { margin: 0; }
  img { max-width: 100%; max-height: 320px; object-fit: contain; }
</style>
