<script lang="ts">
  // The tray panel, the counterpart of the Mac's menu bar panel: changes waiting for review, a
  // quick way to add a memory, search, and the way back to the window.
  import { invoke } from "@tauri-apps/api/core";
  import { emit, listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { brain } from "./lib/brain.svelte";
  import { engine, message, openMain, panelFit, quit } from "./lib/bridge";
  import type { Area, Difference, Hit } from "./lib/types";
  import { local } from "./lib/local.svelte";
  import { look } from "./lib/look.svelte";
  import { prefs } from "./lib/prefs.svelte";
  import Button from "./components/Button.svelte";
  import Icon from "./components/Icon.svelte";
  import MiniAtlas from "./components/atlas/MiniAtlas.svelte";
  import PermissionCards from "./components/permissions/PermissionCards.svelte";
  import AskCards from "./components/asks/AskCards.svelte";
  import TrayChat from "./components/chat/TrayChat.svelte";
  import { permissions } from "./lib/permissions.svelte";
  import { asks } from "./lib/asks.svelte";

  look.apply(true);

  let capture = $state("");
  let query = $state("");
  let hits = $state<Hit[]>([]);
  let expanded = $state<string | null>(null);
  let previews = $state<Record<string, string>>({});

  $effect(() => {
    (async () => {
      await prefs.load();
      await look.start();
      // The mini atlas draws links too.
      brain.menuAtlas = true;
      await brain.start();
      await permissions.follow();
      await asks.follow();
      await local.start();
      // Fresh each time the panel opens.
      await getCurrentWindow().onFocusChanged(({ payload }) => payload && void brain.refresh());
      await listen("panel-refresh", () => void brain.refresh());
    })();
  });

  // The window takes the height of what it shows.
  let content: HTMLDivElement | undefined = $state();
  $effect(() => {
    const box = content;
    if (!box) return;
    const observer = new ResizeObserver(() => void panelFit(Math.ceil(box.getBoundingClientRect().height) + 2).catch(() => {}));
    observer.observe(box);
    return () => observer.disconnect();
  });

  $effect(() => {
    const term = query;
    if (!term) {
      hits = [];
      return;
    }
    let live = true;
    const timer = setTimeout(async () => {
      try {
        const result = await engine<Hit[]>(["search", "--query", term, "--limit", "5", ...brain.guardArgs]);
        if (live) hits = result;
      } catch (error) {
        if (live) brain.error = message(error);
      }
    }, 90);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  });

  /** Show the main window, at an area or a note. */
  async function open(target?: { area?: Area; path?: string }) {
    if (target) await emit("open-in-main", target);
    await openMain();
  }

  async function toggle(id: string) {
    if (expanded === id) {
      expanded = null;
      return;
    }
    expanded = id;
    if (previews[id] !== undefined) return;
    try {
      const d = await engine<Difference>(["proposals", "diff", "--id", id, ...brain.guardArgs]);
      previews[id] = d.hunks
        .filter((h) => h.kind !== "equal")
        .slice(0, 8)
        .map((h) => (h.kind === "insert" ? "+ " : "− ") + h.text)
        .join("");
    } catch (error) {
      brain.error = message(error);
    }
  }

  async function add(text: string) {
    await local.organize(text, null, "");
    if (!brain.error) capture = "";
  }
  async function addFromClipboard() {
    const text = await invoke<string>("clipboard_text").catch((error) => ((brain.error = message(error)), ""));
    if (!text.trim()) {
      if (!brain.error) brain.status = "The clipboard has no text.";
      return;
    }
    await local.organize(text, null, "");
  }

  function saveForLater() {
    void brain.change(["dump", "--content-stdin"], capture, () => {
      capture = "";
      brain.status = "Saved in the Inbox. Organize it later from the main window.";
    });
  }
</script>

<div class="panel scroll">
  <div class="content" bind:this={content}>
  <div class="row">
    <h1 class="t-headline">{brain.vault?.name ?? "EditR"}</h1>
    <span class="spacer"></span>
    <TrayChat />
  </div>

  <PermissionCards compact />
  <AskCards compact />

  {#if brain.vault}
    <MiniAtlas open={(path) => void open({ path })} />

    <section class="stack">
      <div class="row">
        <h2 class="t-subheadline bold">Waiting for your review</h2>
        <span class="spacer"></span>
        <span class="t-caption secondary" title="Change this in Settings › AI Changes"
          >{brain.mode === "direct" ? "AI changes apply at once" : "AI changes need approval"}</span
        >
      </div>
      {#if !brain.proposals.length}
        <span class="row secondary"><Icon name="approve" />Nothing to review</span>
      {/if}
      {#each brain.proposals.slice(0, 3) as p (p.proposal_id)}
        <div class="stack proposal">
          <span class="t-caption secondary">{p.source_ai} · {p.target_path}</span>
          <button type="button" class="link" title="Show what this change does" onclick={() => toggle(p.proposal_id)}>{p.title ?? p.reason}</button>
          {#if expanded === p.proposal_id && previews[p.proposal_id] !== undefined}
            <pre class="mono t-caption preview">{previews[p.proposal_id]}</pre>
          {/if}
          <div class="row">
            <Button
              icon="approve"
              disabled={previews[p.proposal_id] === undefined}
              title="Look at the change first, then approve it"
              onclick={() => void brain.change(["proposals", "approve", "--id", p.proposal_id])}>Approve</Button
            >
            <Button icon="dismissCircle" onclick={() => void brain.change(["proposals", "reject", "--id", p.proposal_id])}>Reject</Button>
          </div>
        </div>
      {/each}
      {#if brain.proposals.length > 3}
        <button type="button" class="link" onclick={() => open({ area: "review" })}>See all {brain.proposals.length} in the Review Queue</button>
      {/if}
    </section>

    <hr />
    <section class="stack">
      <h2 class="t-subheadline bold">Add a memory</h2>
      <textarea class="field" rows="2" placeholder="A thought or fact to remember…" aria-label="A thought or fact to remember" bind:value={capture}></textarea>
      <div class="row">
        {#if local.busy}
          <Button onclick={() => void local.cancel()}>Stop</Button>
        {:else}
          <Button
            icon="sparkle"
            disabled={!capture.trim()}
            title={local.importTitle}
            onclick={() => void add(capture)}>Add</Button
          >
        {/if}
        <Button icon="inbox" disabled={!capture.trim() || local.busy} onclick={saveForLater}>Save for Later</Button>
      </div>
      {#if local.progress}<span class="t-caption secondary">{local.progress}</span>{/if}
      <div>
        <button type="button" class="link" disabled={local.busy} onclick={() => void addFromClipboard()}>Add Memories from Clipboard</button>
      </div>
    </section>

    <hr />
    <input class="field" type="search" placeholder="Search memories" aria-label="Search memories" bind:value={query} />
    {#each hits as hit, i (i)}
      <div class="hit">
        <div class="row">
          <button type="button" class="link" onclick={() => open({ path: hit.path })}>{hit.title}</button>
          <span class="spacer"></span>
          <Button kind="subtle" icon="copy" label="Copy this memory" title="Copy this memory" onclick={() => void brain.copy(hit.snippet)} />
        </div>
        <span class="t-caption secondary clamp">{hit.snippet}</span>
      </div>
    {/each}
    {#if brain.error || brain.status}
      <p class="t-caption secondary selectable status">{brain.error || brain.status}</p>
    {/if}
  {:else}
    <p class="secondary">Choose a memory folder in the main window to get started.</p>
  {/if}

  <hr />
  <div class="row">
    <Button icon="window" onclick={() => open()}>Open EditR</Button>
    <Button
      icon="copy"
      disabled={!brain.vault}
      title="Copy a short briefing of your memories to paste into any AI chat"
      onclick={() => void brain.copyBrief()}>Copy Summary for an AI</Button
    >
    <span class="spacer"></span>
    <Button kind="subtle" icon="power" label="Quit EditR" title="Quit EditR" onclick={() => void quit()} />
  </div>
  </div>
</div>

<style>
  .panel {
    height: 100%;
    border: 1px solid var(--hairline);
    border-radius: 8px;
  }
  .content {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px;
  }
  :global(html:has(.panel)) {
    background: transparent;
  }
  :global(body:has(.panel)) {
    background: var(--canvas);
  }
  :global([data-style="native"] body:has(.panel)) {
    background: transparent;
  }
  h1,
  h2,
  p {
    margin: 0;
  }
  .bold {
    font-weight: 700;
  }
  .proposal {
    gap: 4px;
  }
  .preview {
    margin: 0;
    white-space: pre-wrap;
  }
  .link {
    padding: 0;
    border: none;
    background: none;
    color: var(--primary);
    text-align: left;
  }
  .link:not(:disabled):hover {
    text-decoration: underline;
  }
  .link:disabled {
    opacity: 0.5;
  }
  .hit {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .clamp {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  hr {
    margin: 0;
  }
</style>
