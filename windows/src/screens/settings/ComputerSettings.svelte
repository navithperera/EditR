<script lang="ts">
  import ModelEffort from "./ModelEffort.svelte";
  import { describe, type Plan } from "../../lib/plan";
  import { studio } from "../../lib/studio.svelte";
  import { pickModel, executor, reasoningLevels } from "../../lib/models";
  import { effortFor } from "../../lib/models";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { message } from "../../lib/bridge";
  import { prefs } from "../../lib/prefs.svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { chooseDriver, stopStyles, type DirectInfo, stillCurrent, type Permissions, type Preview } from "../../lib/computer";
  import Button from "../../components/Button.svelte";
  import Dialog from "../../components/Dialog.svelte";
  import Activity from "../../components/Activity.svelte";

  let direct = $state<DirectInfo>();
  let selected = $state("");
  let task = $state("");
  let consent = $state(false);
  let running = $state(false);
  let report = $state("");
  const driver = $derived(direct && chooseDriver(direct, selected));

  let localReport = $state("");
  let localTask = $state("");
  let plan = $state<Plan>();
  let slot = $state<"none" | "fast" | "medium">("none");
  const localModel = $derived(slot === "none" ? undefined : pickModel(studio.data?.models ?? [], slot,
    slot === "fast" ? prefs.values["usrModel.holo"] : prefs.values["usrModel.medium"]));
  const ready = $derived(slot === "none" || (localModel && executor(slot, localModel.key, prefs.values["usrReasons.medium"]) === "finder"));

  async function review() {
    localReport = "";
    try {
      plan = await invoke<Plan>("local_plan", { task: localTask });
    } catch (error) {
      localReport = message(error);
    }
  }
  async function runLocal() {
    if (!plan || !direct || !info?.notepad || running || !ready) return;
    plan = undefined;
    running = true;
    clear();
    try {
      const key = localModel?.key ?? "";
      localReport = await invoke<string>("local_start", { task: {
        prompt: localTask, approved: info.notepad, room: direct.room,
        style: prefs.values.usrStopStyle, pointer: prefs.values.usrPointer,
        finder: { key, fast: slot === "fast", effort: effortFor(prefs.values.usrEfforts, "lmstudio", key, reasoningLevels) },
      } });
    } catch (error) {
      localReport = message(error);
    } finally {
      running = false;
      await refresh();
    }
  }

  async function testStop() {
    clear();
    running = true;
    try {
      report = await invoke<string>("direct_test_stop", { style: prefs.values.usrStopStyle });
    } catch (error) {
      report = message(error);
    } finally {
      running = false;
      await refresh();
    }
  }

  async function start() {
    if (!driver || !direct || !info?.notepad || running || !consent) return;
    consent = false;
    clear();
    running = true;
    report = "";
    try {
      report = await invoke<string>("direct_start", { task: {
        effort: effortFor(prefs.values.usrEfforts, driver.kind, driver.model, driver.efforts ?? []),
        room: direct.room, driver: driver.name, prompt: task, approved: info.notepad,
        style: prefs.values.usrStopStyle, pointer: prefs.values.usrPointer,
      } });
    } catch (error) {
      report = message(error);
    } finally {
      running = false;
      await refresh();
    }
  }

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
      const [status, seats] = await Promise.all([check(), invoke<DirectInfo>("direct_info")]);
      if (id === generation) direct = seats;
      if (id === generation) info = status;
    } catch (error) {
      if (id === generation) issue = message(error);
    }
  }

  onMount(() => {
    void studio.refresh();
    void refresh();
    return () => {
      clear();
      if (running) void invoke("direct_stop");
    };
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
  <p class="secondary">Local previews stay on this PC. Direct sends the approved Notepad window to your chosen AI and asks before input.</p>
  <Button disabled={busy || running} onclick={refresh}>Check Again</Button>
</div>

<h2 class="t-headline">On-Device</h2>
<div class="card stack">
  <p>Give steps for one open Notepad editor. Review them here before sharing the window. No cloud driver is used.</p>
  <textarea class="field" rows="3" maxlength="2000" aria-label="On-Device steps" placeholder={'Type "Hello", then press Enter'} bind:value={localTask}></textarea>
  <label class="option">Find targets
    <select class="field" bind:value={slot}>
      <option value="none">Windows controls and text</option>
      <option value="fast">Also use Fast</option>
      <option value="medium">Also use Medium</option>
    </select>
  </label>
  {#if !ready}<p>Choose an installed finder in Settings › Models. Reasoning models cannot locate targets here.</p>{/if}
  <Button disabled={running || busy || !localTask.trim() || !ready} onclick={review}>Review Steps…</Button>
  {#if localReport}<p class="selectable" role="status">{localReport}</p>{/if}
</div>

{#if plan}
  <Dialog label="Review local steps" onclose={() => (plan = undefined)}>
    <h2 class="t-title2">Review local steps</h2>
    <ol class="scroll">{#each plan.steps as step}<li>{describe(step)}</li>{/each}</ol>
    {#if plan.done}<p>Check the result · {plan.done}</p>{/if}
    <p>Allow screenshots of the entire Notepad window, including tab names, on this PC{localModel ? " with " + localModel.key : ""}? Stop with Ctrl+Alt+Esc.</p>
    {#if !info?.notepad}<p>Open one Notepad window and choose Check Again to run these steps.</p>{/if}
    {#snippet footer()}
      <Button onclick={() => (plan = undefined)}>Cancel</Button>
      <Button kind="primary" disabled={!direct || !info?.supported || !info.automation || !info.notepad || !ready} onclick={runLocal}>Allow and Start</Button>
    {/snippet}
  </Dialog>
{/if}

<h2 class="t-headline">Direct</h2>
<div class="card stack">
  {#if direct && driver}
    <label class="option"><span title={direct.title}>Driver · {direct.title || "Current chat"}</span>
      <select class="field grow" value={driver.name} onchange={(e) => (selected = e.currentTarget.value)}>
        {#each direct.drivers as seat (seat.name)}
          <option value={seat.name}>{seat.name}</option>
        {/each}
      </select>
    </label>
    <ModelEffort engine={driver.kind} model={driver.model} levels={driver.efforts ?? []} />
    <textarea maxlength="2000" class="field" placeholder="What should the AI do in Notepad?" aria-label="Direct task" rows="3" bind:value={task}></textarea>
  {:else}
    <p>Add Claude Code, Codex or Gemini to the current chat, then choose Check Again.</p>
  {/if}
  <p class="secondary">
    {info?.notepad ? "One Notepad window is available." : "Open one Notepad window and choose Check Again."}
    Only its text area accepts input. Stop with Ctrl+Alt+Esc or move the mouse during a task.
  </p>
  <label class="option"><span>Stop display</span>
    <select class="field grow" value={prefs.values.usrStopStyle} onchange={(e) => prefs.set("usrStopStyle", e.currentTarget.value)}>
      {#each Object.entries(stopStyles) as [key, title] (key)}
        <option value={key}>{title}</option>
      {/each}
    </select>
  </label>
  <label><input type="checkbox" checked={prefs.values.usrPointer} onchange={(e) => prefs.set("usrPointer", e.currentTarget.checked)} /> Show the driver pointer</label>
  {#if running}
    <Button onclick={() => void invoke("direct_stop")}>Stop</Button>
  {:else}
    <Button disabled={busy} onclick={testStop}>Test Stop Without an AI</Button>
    <Button kind="primary" disabled={!info?.supported || !info.automation || !info.notepad || !driver || !task.trim() || busy} onclick={() => (consent = true)}>Review Task…</Button>
  {/if}
  {#if report}<p class="selectable" role="status">{report}</p>{/if}
  {#if direct?.log}<Button onclick={() => direct?.log && void revealItemInDir(direct.log)}>Show ComputerUse.log</Button>{/if}
</div>

{#if consent && driver}
  <Dialog label="Share Notepad for this task?" onclose={() => (consent = false)}>
    <h2 class="t-title2">Share Notepad with {driver.name}?</h2>
    <p>{task}</p>
    <p>The task and screenshots, including tab names, go to this AI. Its normal usage charges may apply. Close sensitive documents first. EditR steps aside until the turn ends.</p>
    {#if driver.kind === "gemini"}<p>Antigravity will register the EditR computer server. It stays inactive outside approved runs.</p>{/if}
    {#snippet footer()}
      <Button onclick={() => (consent = false)}>Cancel</Button>
      <Button kind="primary" onclick={start}>Share and Start</Button>
    {/snippet}
  </Dialog>
{/if}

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
  ol { max-height: 36vh; overflow-wrap: anywhere; white-space: pre-wrap; }
  .option {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 2fr);
    align-items: center;
    gap: 12px;
  }
  .option span {
    text-overflow: ellipsis;
    overflow: hidden;
    white-space: nowrap;
  }
  .option select { min-width: 0; }
  .card p { overflow-wrap: anywhere; }
  h2 { margin: 14px 0 4px; }
  .card { padding: 16px; }
  p { margin: 0; }
  img { max-width: 100%; max-height: 320px; object-fit: contain; }
</style>
