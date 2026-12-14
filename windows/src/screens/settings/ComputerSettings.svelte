<script lang="ts">
  import ModelEffort from "./ModelEffort.svelte";
  import { colors, engines, validCrew, type Worker, delegation, paceIndex, paces, sharing, workers, type Mode } from "../../lib/delegation";
  import { describe, needsFocus, type Plan } from "../../lib/plan";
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

  let mode = $state<Mode>("direct");
  let crew = $state<Worker[]>([{ name: "Reader", kind: "local", effort: "" }, { name: "Editor", kind: "local", effort: "" }]);
  let worker = $state<keyof typeof workers>("haiku");
  const pace = $derived(paceIndex(prefs.values.usrPace));
  let planner = $state("");
  let planning = $state(false);
  async function draft() {
    planning = true;
    localReport = "";
    try {
      localTask = await invoke<string>("draft_steps", { model: planner, goal: localTask });
      await review();
    } catch (error) {
      localReport = message(error);
    } finally {
      planning = false;
    }
  }

  let localReport = $state("");
  let background = $state(false);
  let borrow = $state(false);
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
    if (background && needsFocus(plan.steps) && !borrow) return;
    const useScreen = borrow;
    borrow = false;
    plan = undefined;
    running = true;
    clear();
    try {
      const key = localModel?.key ?? "";
      localReport = await invoke<string>("local_start", { task: {
        background, borrow: background && useScreen,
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
        delegation: delegation(mode, pace, worker, { key: localModel?.key ?? "", fast: slot === "fast",
          effort: effortFor(prefs.values.usrEfforts, "lmstudio", localModel?.key ?? "", reasoningLevels) }, crew),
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
      if (id === generation) {
        direct = seats;
        if (seats.phoneMode && !running) {
          consent = false;
          if (seats.phoneMode === "off") report = "Phone selection cleared.";
          else mode = seats.phoneMode;
        }
      }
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
  <label><input type="checkbox" disabled={running} bind:checked={background} onchange={() => (borrow = false)} /> Work in the background</label>
  {#if background}
    <p class="secondary">Wait for labels or scroll in Notepad without moving the pointer. If Windows cannot scroll this way, the task stops.</p>
    <label><input type="checkbox" disabled={running} bind:checked={borrow} /> Borrow the screen for foreground steps</label>
  {/if}
  <textarea class="field" rows="3" maxlength="2000" disabled={planning} aria-label="On-Device steps" placeholder={'Type "Hello", then press Enter'} bind:value={localTask}></textarea>
  <label class="option">Find targets
    <select class="field" bind:value={slot}>
      <option value="none">Windows controls and text</option>
      <option value="fast">Also use Fast</option>
      <option value="medium">Also use Medium</option>
    </select>
  </label>
  {#if !ready}<p>Choose an installed finder in Settings › Models. Reasoning models cannot locate targets here.</p>{/if}
  {#if studio.data?.phi || studio.data?.models.some((m) => m.type === "llm")}
    <label class="option">Local planner
      <select class="field" disabled={planning} bind:value={planner}>
        <option value="">Use my steps</option>
        {#if studio.data.phi}<option value="editr:phi-4-mini">Phi-4-mini</option>{/if}
        {#each studio.data.models.filter((m) => m.type === "llm") as m}<option value={m.key}>{m.key}</option>{/each}
      </select>
    </label>
  {/if}
  <Button disabled={planning || running || busy || !localTask.trim() || !ready} onclick={() => planner ? draft() : review()}>
    {planning ? "Planning…" : planner ? "Draft and Review Steps…" : "Review Steps…"}
  </Button>
  {#if running && background}<Button onclick={() => void invoke("direct_stop")}>Stop</Button>{/if}
  {#if localReport}<p class="selectable" role="status">{localReport}</p>{/if}
</div>

{#if plan}
  <Dialog label="Review local steps" onclose={() => (plan = undefined)}>
    <h2 class="t-title2">Review local steps</h2>
    {#if background}
      <p>{needsFocus(plan.steps) ? (borrow ? "This entire task will bring Notepad to the front and use the screen." : "This task needs the foreground. Cancel and choose Borrow the screen to continue.") : "Allow these background checks and scrolls without focusing Notepad?"}</p>
    {/if}
    <ol class="scroll">{#each plan.steps as step}<li>{describe(step)}</li>{/each}</ol>
    {#if plan.done}<p>Check the result · {plan.done}</p>{/if}
    <p>Allow screenshots of the entire Notepad window, including tab names, on this PC{localModel ? " with " + localModel.key : ""}? Stop with Ctrl+Alt+Esc.</p>
    {#if !info?.notepad}<p>Open one Notepad window and choose Check Again to run these steps.</p>{/if}
    {#snippet footer()}
      <Button onclick={() => (plan = undefined)}>Cancel</Button>
      <Button kind="primary" disabled={!plan || (background && needsFocus(plan.steps) && !borrow) || !direct || !info?.supported || !info.automation || !info.notepad || !ready} onclick={runLocal}>Allow and Start</Button>
    {/snippet}
  </Dialog>
{/if}

<h2 class="t-headline">Work with a driver</h2>
<div class="card stack">
  <label class="option">Mode
    <select class="field" bind:value={mode} disabled={running}>
      <option value="direct">Direct</option>
      <option value="hybrid">Hybrid · local executor</option>
      <option value="crew">Crew · named workers</option>
      <option value="tandem">Tandem · second AI</option>
    </select>
  </label>
  {#if mode !== "direct"}
    <label class="option">Pace · {paces[pace]}
      <input type="range" min="0" max="4" step="1" value={pace} oninput={(e) => prefs.set("usrPace", e.currentTarget.valueAsNumber)} />
    </label>
    {#if mode === "crew"}
      {#each crew as seat, i}
        <div class="crew">
          <span style:color={colors[i]} aria-hidden="true">●</span>
          <input class="field" aria-label={"Worker " + (i + 1)} bind:value={seat.name} maxlength="32" />
          <select class="field" aria-label={"Executor " + (i + 1)} bind:value={seat.kind}>
            {#each Object.entries(engines) as [id, title]}<option value={id}>{title}</option>{/each}
          </select>
          <select class="field" aria-label={"Effort " + (i + 1)} bind:value={seat.effort}>
            <option value="">Default</option>
            {#each reasoningLevels as level}<option value={level}>{level}</option>{/each}
          </select>
          <Button disabled={crew.length === 1} onclick={() => crew.splice(i, 1)}>Remove</Button>
        </div>
      {/each}
      {#if !validCrew(crew)}<p>Use short, distinct names with letters, numbers, spaces, underscores or hyphens.</p>{/if}
      <Button disabled={crew.length >= 6} onclick={() => crew.push({ name: "Worker " + (crew.length + 1), kind: "local", effort: "" })}>Add Worker</Button>
    {:else if mode === "tandem"}
      <label class="option">Executor
        <select class="field" bind:value={worker}>
          {#each Object.entries(workers) as [id, name]}<option value={id}>{name}</option>{/each}
        </select>
      </label>
    {:else}
      <p>Uses the On-Device target finder selected above. Each hand-off accepts up to {[1, 3, 8, 20, 50][pace]} steps.</p>
    {/if}
    <p class="secondary">{sharing(mode, worker)}</p>
  {/if}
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
    <Button kind="primary" disabled={!info?.supported || !info.automation || !info.notepad || !driver || !task.trim() || busy || planning || (mode === "crew" && (!validCrew(crew) || (!ready && crew.some((w) => w.kind === "local")))) || (mode === "hybrid" && !ready)} onclick={() => (consent = true)}>Review Task…</Button>
  {/if}
  {#if report}<p class="selectable" role="status">{report}</p>{/if}
  {#if direct?.log}<Button onclick={() => direct?.log && void revealItemInDir(direct.log)}>Show ComputerUse.log</Button>{/if}
</div>

{#if consent && driver}
  <Dialog label="Share Notepad for this task?" onclose={() => (consent = false)}>
    <h2 class="t-title2">Share Notepad with {driver.name}?</h2>
    <p>{task}</p>
    {#if mode === "crew"}{#each crew as seat}<p>{seat.name} · {engines[seat.kind]} · {seat.effort || "default"}</p>{/each}{/if}
    <p>{sharing(mode, worker)} Normal usage charges may apply. Close sensitive documents first. EditR steps aside until the turn ends.</p>
    {#if driver.kind === "gemini" || (mode === "tandem" && worker === "gemini") || (mode === "crew" && crew.some((w) => w.kind === "gemini"))}<p>Antigravity will register the EditR computer server. It stays inactive outside approved runs.</p>{/if}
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
  .crew { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
  .crew input { min-width: 80px; flex: 1; }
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
