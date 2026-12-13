<script lang="ts">
  // Reorganize with AI, as the Mac's ReorganizeSheet: choose memories, say how to reorganize
  // them, and check the result before it's saved. The AI keeps working if the sheet is hidden;
  // a backup reverts it for a day. The instruction can be spoken.
  import { brain } from "../lib/brain.svelte";
  import { dictation, withSpeech } from "../lib/dictation.svelte";
  import { count } from "../lib/format";
  import { reorganizer } from "../lib/memoryAI.svelte";
  import { until, type AIChoice, type Backup } from "../lib/reorganize";
  import AIChoiceRows from "../components/ai/AIChoiceRows.svelte";
  import ChangeRow from "../components/ai/ChangeRow.svelte";
  import Avatar from "../components/chat/Avatar.svelte";
  import MixRMark from "../components/chat/MixRMark.svelte";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Icon from "../components/Icon.svelte";

  const view = $derived(reorganizer.view);
  let filter = $state("");
  let instruction = $state(reorganizer.view?.instruction ?? "");
  let showMore = $state(false);
  let moreAnchor: HTMLDivElement | undefined = $state();
  let confirmRevert = $state<{ backup: Backup; message: string } | null>(null);
  let now = $state(Date.now());

  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
  // What the owner types is kept on the Rust side, so it's there when the sheet opens again.
  $effect(() => {
    const text = instruction;
    const timer = setTimeout(() => {
      if (text !== reorganizer.view?.instruction) void reorganizer.set({ instruction: text });
    }, 250);
    return () => clearTimeout(timer);
  });
  // Cleared after an apply.
  $effect(() => {
    if (view && view.instruction === "" && view.phase === "applied") instruction = "";
  });

  const close = () => (reorganizer.shown = false);
  const selected = $derived(new Set(view?.selected ?? []));
  const kindNames: Record<string, string> = { profile: "Profile", project: "Projects", knowledge: "Knowledge", journal: "Journal" };
  const kinds = $derived([
    "profile",
    "project",
    "knowledge",
    "journal",
    ...[...new Set(brain.notes.map((n) => n.type))].filter((k) => !(k in kindNames)).sort(),
  ]);
  const visible = $derived(
    filter
      ? brain.notes.filter((n) => n.title.toLowerCase().includes(filter.toLowerCase()) || n.path.toLowerCase().includes(filter.toLowerCase()))
      : brain.notes,
  );
  const ready = $derived(!!view && selected.size > 0 && instruction.trim() !== "" && !!view.choice);

  function choose(paths: string[], on: boolean) {
    const next = new Set(selected);
    for (const p of paths) {
      if (on) next.add(p);
      else next.delete(p);
    }
    void reorganizer.set({ selected: [...next] });
  }
  function setChoice(choice: AIChoice) {
    void reorganizer.set({ choice });
  }
  function speak() {
    const before = instruction;
    void dictation.toggle("reorganize", (heard) => (instruction = withSpeech(before, heard)));
  }
  // Listening stops when the sheet closes, as on the Mac.
  $effect(() => () => {
    if (dictation.listening === "reorganize") void dictation.stop();
  });
  async function start() {
    if (dictation.listening === "reorganize") await dictation.stop();
    await reorganizer.set({ instruction });
    await reorganizer.start();
  }
  async function revert(backup: Backup) {
    const message = await reorganizer.revert(backup.id);
    if (message) confirmRevert = { backup, message };
  }
  function elapsed(since: number) {
    const s = Math.max(0, Math.floor((now - since) / 1000));
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }
  function onDevice(choice: AIChoice) {
    return choice.member.engine === "lmStudio" && !choice.council;
  }
</script>

<svelte:window
  onmousedown={(e) => {
    if (showMore && !moreAnchor?.contains(e.target as Node)) showMore = false;
  }}
/>

<Dialog label="Reorganize with AI" onclose={close} width={720}>
  <div class="sheet">
    <header class="row top">
      <span class="accent"><Icon name="wand" size={26} /></span>
      <div class="stack tight">
        <h2 class="t-title2">Reorganize with AI</h2>
        <span class="t-callout secondary">Choose memories, say how to reorganize them, and check the result before it's saved.</span>
      </div>
    </header>
    <hr />
    {#if view}
      <div class="body">
        {#if view.phase === "choosing"}
          <div class="choosing">
            <div class="notes stack">
              <div class="row">
                <h3 class="t-headline">Memories</h3>
                <span class="spacer"></span>
                <span class="t-caption secondary">{selected.size} chosen</span>
              </div>
              <input class="field" placeholder="Filter" aria-label="Filter memories" bind:value={filter} />
              <div class="list scroll">
                {#each kinds as kind (kind)}
                  {@const notes = visible.filter((n) => n.type === kind)}
                  {#if notes.length}
                    {@const all = notes.every((n) => selected.has(n.path))}
                    <div class="kind row">
                      <span class="t-caption secondary">{kindNames[kind] ?? kind[0].toUpperCase() + kind.slice(1)}</span>
                      <span class="spacer"></span>
                      <Button kind="link" onclick={() => choose(notes.map((n) => n.path), !all)}>{all ? "None" : "All"}</Button>
                    </div>
                    {#each notes as note (note.path)}
                      <label class="note">
                        <input type="checkbox" checked={selected.has(note.path)} onchange={(e) => choose([note.path], e.currentTarget.checked)} />
                        <span class="stack tight names">
                          <span class="ellipsis">{note.title}</span>
                          <span class="t-caption2 secondary ellipsis">{note.path}</span>
                        </span>
                      </label>
                    {/each}
                  {/if}
                {/each}
              </div>
            </div>
            <div class="instruction stack">
              <h3 class="t-headline">How should they be reorganized?</h3>
              <textarea
                class="field"
                rows="5"
                aria-label="How to reorganize them"
                placeholder="For example: Merge these into one note per person, with headings for work and family."
                bind:value={instruction}
              ></textarea>
              <div class="row">
                <Button
                  icon={dictation.listening === "reorganize" ? "micFill" : "mic"}
                  title={dictation.listening === "reorganize" ? "Stop listening" : "Say how to reorganize. EditR listens on this PC until you press this again."}
                  onclick={speak}>{dictation.listening === "reorganize" ? "Stop Listening" : "Speak"}</Button
                >
                {#if dictation.issueFor("reorganize")}<span class="t-caption issue">{dictation.issueFor("reorganize")}</span>{/if}
              </div>
              <div class="row using">
                <span class="secondary">Using</span>
                {#if view.choice}
                  <Avatar name={view.choice.council ? "MixR" : (view.ai.name ?? "AI")} onDevice={onDevice(view.choice)} size={20} />
                  <strong>{view.ai.name}</strong>
                  {#if !view.choice.council && view.choice.member.effort}
                    <span class="secondary">· {view.choice.member.effort} effort</span>
                  {/if}
                {:else}
                  <span class="secondary">no AI yet</span>
                {/if}
                <span class="spacer"></span>
                <div class="more-anchor" bind:this={moreAnchor}>
                  <Button icon="options" title="Choose which AI reorganizes, its model and effort, or the MixR council" onclick={() => (showMore = !showMore)}
                    >More</Button
                  >
                  {#if showMore}
                    <div class="popover card" role="dialog" aria-label="Which AI reorganizes">
                      <AIChoiceRows ai={view.ai} choice={view.choice} onchange={setChoice} />
                    </div>
                  {/if}
                </div>
              </div>
              {#if !view.ai.options.length}
                <p class="t-caption warning">
                  No AI was found on this PC. Install Claude Code, Codex or Antigravity, download Phi-4-mini in Settings › On-Device AI, or start LM Studio or Ollama, then open Reorganize again.
                </p>
              {/if}
              <p class="t-caption secondary">
                The AI sees only the memories you choose. You'll see every change before anything is saved, and you can undo it for a day.
              </p>
              {#if view.backups.length}
                <div class="stack recent">
                  <h4 class="t-subheadline strong">Recent reorganizations</h4>
                  {#each view.backups as backup (backup.id)}
                    <div class="row">
                      <span class="stack tight grow">
                        <span class="ellipsis">{backup.prompt || count(backup.paths.length, "note")}</span>
                        <span class="t-caption secondary">{count(backup.paths.length, "note")} · {backup.ai} · {until(backup)}</span>
                      </span>
                      <Button icon="undo" title="Put these notes back as they were before the AI reorganized them" onclick={() => void revert(backup)}
                        >Revert</Button
                      >
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          </div>
        {:else if view.phase === "working"}
          <div class="centre working" role="status">
            <MixRMark active size={64} />
            <strong class="t-headline">{view.ai.name ?? "The AI"} is reorganizing {count(selected.size, "note")}…</strong>
            <span class="secondary mono">{elapsed(view.since)}</span>
            {#if view.progress}<span class="t-caption secondary clamp">{view.progress}</span>{/if}
            <span class="t-caption secondary">Nothing is changed yet. You'll see the result first.</span>
          </div>
        {:else if view.phase === "preview"}
          <div class="preview scroll stack">
            {#if view.plan.summary}
              <p class="row selectable summary"><Icon name="comment" />{view.plan.summary}</p>
            {/if}
            {#if view.plan.skipped.length}
              <p class="t-caption warning row">
                <Icon name="hand" size={14} />Left alone because you didn't choose them: {view.plan.skipped.join(", ")}
              </p>
            {/if}
            {#each view.plan.changes as change (change.path)}
              <ChangeRow {change} />
            {/each}
          </div>
        {:else}
          {@const backup = view.backup}
          <div class="centre applied">
            <span class="done"><Icon name="doneFill" size={44} /></span>
            <strong class="t-title3">Reorganized {count(backup.paths.length, "note")}</strong>
            <p class="secondary">
              Don't like it? Revert puts every note back as it was. You can {until(backup)}; after that the backup is deleted, and earlier
              versions stay in History.
            </p>
            <Button icon="undo" title="Put these notes back as they were before the AI reorganized them" onclick={() => void revert(backup)}>Revert</Button>
          </div>
        {/if}
      </div>
      {#if view.issue}
        <p class="issue warning row t-callout selectable"><Icon name="warning" size={16} />{view.issue}</p>
      {/if}
    {/if}
  </div>
  {#snippet footer()}
    {#if view?.phase === "choosing"}
      <Button onclick={close}>Close</Button>
      <span class="spacer"></span>
      <Button kind="primary" icon="wand" disabled={!ready} title="Ask the AI for a reorganized version to check before saving" onclick={() => void start()}
        >Reorganize</Button
      >
    {:else if view?.phase === "working"}
      <Button title="Keep working in the background; open Reorganize again to see the result" onclick={close}>Hide</Button>
      <span class="spacer"></span>
      <Button onclick={() => void reorganizer.cancel()}>Stop</Button>
    {:else if view?.phase === "preview"}
      {@const n = view.plan.changes.length}
      <Button title="Throw away the AI's version and change your instruction" onclick={() => void reorganizer.set({ choosing: true })}>Discard</Button>
      <span class="spacer"></span>
      <Button title="Ask the AI again with the same instruction" onclick={() => void reorganizer.start()}>Try Again</Button>
      <Button kind="primary" icon="check" title="Save the reorganized notes. A backup lets you revert for a day." onclick={() => void reorganizer.apply()}
        >Apply {n} {n === 1 ? "Change" : "Changes"}</Button
      >
    {:else if view?.phase === "applied"}
      {@const id = view.backup.id}
      <Button
        title="Delete the backup now instead of in a day"
        onclick={() => {
          void reorganizer.keep(id);
          close();
        }}>Keep Changes</Button
      >
      <span class="spacer"></span>
      <Button onclick={() => void reorganizer.set({ choosing: true })}>Reorganize More</Button>
      <Button
        kind="primary"
        onclick={() => {
          void reorganizer.set({ choosing: true });
          close();
        }}>Done</Button
      >
    {:else}
      <Button onclick={close}>Close</Button>
    {/if}
  {/snippet}
</Dialog>

{#if confirmRevert}
  {@const item = confirmRevert}
  <Dialog label="Revert anyway?" onclose={() => (confirmRevert = null)} width={440}>
    <h2 class="t-title3">Revert anyway?</h2>
    <p class="selectable">{item.message}</p>
    {#snippet footer()}
      <Button onclick={() => (confirmRevert = null)}>Cancel</Button>
      <Button
        kind="primary"
        onclick={() => {
          confirmRevert = null;
          void reorganizer.revert(item.backup.id, true);
        }}>Revert Anyway</Button
      >
    {/snippet}
  </Dialog>
{/if}

<style>
  .issue {
    color: var(--warning, var(--danger));
  }
  .sheet {
    display: flex;
    flex-direction: column;
    height: 520px;
    margin: -24px;
  }
  .top {
    gap: 10px;
    padding: 20px 20px 12px;
  }
  .accent {
    color: var(--primary);
    display: inline-flex;
  }
  h2,
  h3,
  h4,
  p {
    margin: 0;
  }
  hr {
    margin: 0;
  }
  .tight {
    gap: 2px;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .choosing {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .notes {
    flex: none;
    width: 280px;
    padding: 16px;
    border-right: 1px solid var(--hairline);
    min-height: 0;
  }
  .list {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .kind {
    padding: 6px 2px 2px;
  }
  .note {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 3px 4px;
    border-radius: var(--r-control);
  }
  .note:hover {
    background: var(--secondary-container);
  }
  .names {
    min-width: 0;
  }
  .ellipsis {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .instruction {
    flex: 1;
    min-width: 0;
    padding: 16px;
    gap: 12px;
    overflow-y: auto;
  }
  textarea {
    min-height: 110px;
  }
  .using {
    position: relative;
  }
  .more-anchor {
    position: relative;
  }
  .popover {
    position: absolute;
    right: 0;
    top: calc(100% + 6px);
    width: 340px;
    z-index: 5;
    background: var(--surface-solid);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18);
  }
  .recent {
    gap: 6px;
  }
  .strong {
    font-weight: 600;
  }
  .centre {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 12px;
  }
  .working {
    padding-top: 100px;
  }
  .applied {
    padding-top: 90px;
  }
  .applied p {
    max-width: 460px;
  }
  .clamp {
    max-width: 480px;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .done {
    color: var(--positive);
    display: inline-flex;
  }
  .preview {
    flex: 1;
    padding: 20px;
    gap: 12px;
  }
  .summary {
    align-items: flex-start;
  }
  .warning {
    color: var(--caution);
  }
  .issue {
    padding: 0 20px 10px;
  }
</style>
