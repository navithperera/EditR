<script lang="ts">
  // Another computer's memories, read live into memory and never written here, with Add and
  // Replace: a port of OtherMacView in macos/EditR/Views/OtherMac.swift. The Mac opens it in a
  // window of its own; on Windows it fills the main window until you go back.
  import { remoteRows } from "../lib/remoteRows";
  import { brain } from "../lib/brain.svelte";
  import { companion, message } from "../lib/bridge";
  import { devices } from "../lib/devices.svelte";
  import { prefs } from "../lib/prefs.svelte";
  import type { NoteRow } from "../lib/types";
  import Activity from "../components/Activity.svelte";
  import Button from "../components/Button.svelte";
  import Icon from "../components/Icon.svelte";
  import TransferSheet from "../sheets/TransferSheet.svelte";

  let { id }: { id: string } = $props();
  let notes = $state<NoteRow[]>([]);
  let level = $state("personal");
  let selection = $state<string | null>(null);
  let text = $state("");
  let query = $state("");
  let hits = $state<string[] | null>(null);
  let reading = $state(false);
  let searching = $state(false);
  let readError = $state("");
  let searchError = $state("");
  let reload = $state(0);
  let reread = $state(0);
  let retrySearch = $state(0);
  let problem = $state("");
  let loading = $state(true);
  let transfer = $state<"add" | "replace" | null>(null);

  const link = $derived(devices.status?.links.links.find((l) => l.id === id) ?? null);
  const shown = $derived(remoteRows(notes, hits, searching || !!searchError));
  const subtitle = $derived.by(() => {
    if (!link) return "";
    const sees = level === "private" ? "everything" : level === "personal" ? "normal and personal memories" : "normal memories";
    return `${link.online ? "Connected" : "Not connected"} · ${notes.length} memories · shares ${sees} with this PC · nothing is saved here`;
  });

  $effect(() => {
    void devices.follow();
  });

  const localName = $derived(devices.status?.name ?? "PC");
  const online = $derived(link?.online);
  $effect(() => {
    const peer = id;
    if (prefs.values.otherMacSharesWithAIs) void companion.linkShare(peer);
    return () => void companion.linkShare(null, peer);
  });

  $effect(() => {
    void reload;
    const peer = id;
    const name = localName;
    let current = true;
    selection = null;
    notes = [];
    problem = "";
    loading = online !== false;
    if (online === false) return;
    void load();
    return () => { current = false; };

    async function load() {
      try {
        const hello = await companion.linkCall<{ device?: { level?: string } }>(peer, "hello", { name });
        if (!current) return;
        level = hello.device?.level ?? "personal";
        const list = await companion.linkCall<Partial<NoteRow>[]>(peer, "notes.list");
        if (!current) return;
        notes = list
          .filter((o) => o.path)
          .map((o) => ({
            path: o.path!,
            title: o.title || o.path!,
            type: o.type ?? "",
            updated: o.updated ?? "",
            summary: o.summary ?? "",
            tags: o.tags ?? "",
          }));
      } catch (error) {
        if (current) problem = message(error);
      } finally {
        if (current) loading = false;
      }
    }
  });

  $effect(() => {
    void reread;
    const path = selection;
    text = readError = "";
    reading = !!path;
    if (!path) return;
    let current = true;
    companion.linkCall<{ raw?: string; text?: string }>(id, "notes.read", { path })
      .then((note) => { if (current) text = note.raw ?? note.text ?? ""; })
      .catch((error) => { if (current) readError = message(error); })
      .finally(() => { if (current) reading = false; });
    return () => { current = false; };
  });

  $effect(() => {
    void retrySearch;
    const q = query.trim();
    const peer = id;
    hits = null;
    searchError = "";
    searching = !!q && notes.length > 0;
    if (!q || !notes.length) return;
    let current = true;
    const timer = setTimeout(async () => {
      try {
        const found = await companion.linkCall<{ path?: string }[]>(peer, "search", { query: q });
        if (current) hits = found.map((f) => f.path ?? "").filter(Boolean);
      } catch (error) {
        if (current) searchError = message(error);
      } finally {
        if (current) searching = false;
      }
    }, 300);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  function share(on: boolean) {
    prefs.set("otherMacSharesWithAIs", on);
    void companion.linkShare(on ? id : null, on ? null : id);
  }

  function back() {
    brain.otherComputer = null;
    brain.openSettings("phones");
  }
</script>

<div class="other">
  <header>
    <Button kind="subtle" icon="back" title="Back to Settings › Devices" onclick={back}>Devices</Button>
    <div class="stack tight grow">
      <h1 class="t-title3">{link ? `${link.name}'s memories` : "Other computer"}</h1>
      <span class="t-caption secondary">{subtitle}</span>
    </div>
    <label
      class="toggle"
      class:on={prefs.values.otherMacSharesWithAIs}
      title="While this screen is open, AIs connected to this PC can search and read these memories, marked as {link?.name ??
        'the other computer'}'s, up to each AI's own access level."
    >
      <input type="checkbox" checked={prefs.values.otherMacSharesWithAIs} onchange={(e) => share(e.currentTarget.checked)} />
      <Icon name="sparkle" size={16} />Let AIs See These
    </label>
    <Button disabled={loading || !!problem || !online} icon="download" title="Bring over memories this PC doesn't have. You see what would change first." onclick={() => (transfer = "add")}
      >Add to This PC…</Button
    >
    <Button
      disabled={loading || !!problem || !online}
      icon="sync"
      title="Make this PC's memories exactly the other computer's, as when moving to a new PC. A backup is kept for 30 days."
      onclick={() => (transfer = "replace")}>Replace This PC's Memories…</Button
    >
  </header>

  <div class="split">
    <aside>
      <input class="field" type="search" placeholder="Search {link?.name ?? 'the other computer'}" aria-label="Search" bind:value={query} />
      <div class="list scroll" role="listbox" aria-label="Memories">
        {#if loading}
          <div class="empty" role="status"><Activity />Loading…</div>
        {:else if problem || searchError}
          <div class="empty">
            <span role="alert" class="selectable">{problem || searchError}</span>
            <Button onclick={() => problem ? reload++ : retrySearch++}>Try Again</Button>
          </div>
        {:else if searching}
          <div class="empty" role="status"><Activity />Searching…</div>
        {:else if notes.length && !shown.length}
          <div class="empty" role="status">No matches</div>
        {:else if !notes.length && link?.online === false}
          <div class="empty"><Icon name="wifi" size={32} /><strong>Not connected</strong></div>
        {:else if !notes.length}
          <div class="empty"><Icon name="inbox" size={32} /><strong>No memories shared</strong></div>
        {/if}
        {#each shown as n (n.path)}
          <button
            type="button"
            class="row-item"
            class:selected={selection === n.path}
            role="option"
            aria-selected={selection === n.path}
            onclick={() => (selection = n.path)}
          >
            <span class="one-line">{n.title}</span>
            <span class="t-caption secondary one-line">{n.path}</span>
          </button>
        {/each}
      </div>
    </aside>
    <main class="scroll">
      {#if reading}
        <div class="empty" role="status"><Activity />Loading…</div>
      {:else if readError}
        <div class="empty">
          <span role="alert" class="selectable">{readError}</span>
          <Button onclick={() => reread++}>Try Again</Button>
        </div>
      {:else if text}
        <pre class="mono selectable">{text}</pre>
      {:else}
        <div class="empty"><span class="secondary">{selection ? "This memory is empty" : "Choose a memory"}</span></div>
      {/if}
    </main>
  </div>

</div>

{#if transfer && link}
  <TransferSheet {link} replace={transfer === "replace"} {level} onclose={() => (transfer = null)} />
{/if}

<style>
  .other {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    position: relative;
  }
  header {
    flex-wrap: wrap;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 16px 12px 8px;
  }
  h1 {
    margin: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tight {
    gap: 1px;
    min-width: 0;
  }
  .grow {
    flex: 1;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 10px;
    border: 1px solid var(--hairline);
    border-radius: var(--r-control);
    cursor: pointer;
  }
  .toggle input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .toggle.on {
    border-color: var(--primary);
    background: var(--primary-container);
    color: var(--on-primary-container);
  }
  .toggle:focus-within {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  .split {
    flex: 1;
    display: flex;
    min-height: 0;
    border-top: 1px solid var(--hairline);
  }
  aside {
    flex: none;
    width: 290px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 8px;
    border-right: 1px solid var(--hairline);
  }
  aside input {
    margin: 0 2px;
  }
  .list {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .row-item {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 2px;
    padding: 6px 10px;
    border: none;
    border-radius: var(--r-control);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
  }
  .row-item:hover,
  .row-item.selected {
    background: var(--secondary-container);
  }
  .one-line {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  main {
    flex: 1;
    min-width: 0;
    background: var(--canvas);
  }
  pre {
    margin: 0;
    padding: 20px;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .empty {
    height: auto;
    padding: 40px 0;
  }

</style>
