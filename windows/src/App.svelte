<script lang="ts">
  // The main window, laid out as the Mac's VaultHome: the title bar with Home, Atlas and Chat at
  // its centre, the sidebar, and the wide pane for where you are. Settings open over it.
  import { tick } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { areaNames, brain, placeOf, places } from "./lib/brain.svelte";
  import { quit, quitCancel, tray } from "./lib/bridge";
  import { chats } from "./lib/chats.svelte";
  import { local } from "./lib/local.svelte";
  import { permissions } from "./lib/permissions.svelte";
  import { dreamer, followMemoryAI, reorganizer } from "./lib/memoryAI.svelte";
  import PermissionCards from "./components/permissions/PermissionCards.svelte";
  import { count } from "./lib/format";
  import type { IconName } from "./lib/icons";
  import { look } from "./lib/look.svelte";
  import { studio } from "./lib/studio.svelte";
  import { prefs } from "./lib/prefs.svelte";
  import type { Area } from "./lib/types";
  import Activity from "./components/Activity.svelte";
  import Button from "./components/Button.svelte";
  import Dialog from "./components/Dialog.svelte";
  import Icon from "./components/Icon.svelte";
  import Menu, { type MenuItem } from "./components/Menu.svelte";
  import PlaceSwitch from "./components/PlaceSwitch.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import TitleBar from "./components/TitleBar.svelte";
  import Atlas from "./screens/Atlas.svelte";
  import ConflictDetail from "./screens/ConflictDetail.svelte";
  import NoteEditor from "./screens/NoteEditor.svelte";
  import Overview from "./screens/Overview.svelte";
  import PixelReader from "./components/PixelReader.svelte";
  import Settings from "./screens/Settings.svelte";
  import TimelineDetail from "./screens/TimelineDetail.svelte";
  import ReviewDetail from "./screens/ReviewDetail.svelte";
  import ChatMembers from "./screens/chat/ChatMembers.svelte";
  import ChatView from "./screens/chat/ChatView.svelte";
  import SavedChatView from "./screens/chat/SavedChatView.svelte";
  import SavedChatPrompts from "./components/chat/SavedChatPrompts.svelte";
  import AuditView from "./sheets/AuditView.svelte";
  import BridgeView from "./sheets/BridgeView.svelte";
  import NameSheet from "./sheets/NameSheet.svelte";
  import RecoverDraft from "./sheets/RecoverDraft.svelte";
  import SearchPalette from "./sheets/SearchPalette.svelte";
  import DreamReview from "./sheets/DreamReview.svelte";
  import ReorganizeSheet from "./sheets/ReorganizeSheet.svelte";
  import ConnectSetup from "./components/connect/ConnectSetup.svelte";
  import { snapshots } from "./lib/snapshots.svelte";
  import { connections } from "./lib/connections.svelte";

  look.apply(true);

  // Hiding the workspace blurs the textarea. Return to its selection after Ctrl+, and Esc.
  $effect.pre(() => {
    if (!brain.settingsOpen) return;
    const field = document.activeElement;
    if (!(field instanceof HTMLTextAreaElement || field instanceof HTMLInputElement)) return;
    return () => {
      void tick().then(() => {
        if (field.isConnected && document.activeElement === document.body) field.focus({ preventScroll: true });
      });
    };
  });

  /** The change, conflict or revision picked in the sidebar; notes use brain.selection. */
  let selected = $state<string | null>(null);
  let confirmApproveAll = $state(false);
  let approvedSummary = $state<string | null>(null);
  let sidebarWidth = $state(250);
  let started = $state(false);

  const vault = $derived(brain.vault);
  // Connect your AI apps, offered once a memory folder is open, as on the Mac 0.6.8.
  let connecting = $state(false);
  let offeredFor = "";
  $effect(() => {
    const path = vault?.path;
    if (!path || offeredFor === path) return;
    offeredFor = path;
    void connections.shouldOffer().then((offer) => (connecting = offer));
  });
  const note = $derived(
    ["chat", "atlas", "review", "conflicts", "timeline"].includes(brain.area)
      ? undefined
      : brain.notes.find((n) => n.path === brain.selection),
  );
  const proposal = $derived(brain.area === "review" ? brain.proposals.find((p) => p.proposal_id === selected) : undefined);
  const conflict = $derived(brain.area === "conflicts" ? brain.conflicts.find((c) => c.id === selected) : undefined);
  const revision = $derived(brain.area === "timeline" ? brain.revisions.find((r) => r.commit === selected) : undefined);
  const title = $derived(vault ? (brain.area === "home" ? vault.name : `${areaNames[brain.area]} · ${vault.name}`) : "EditR");

  // A new area starts with nothing picked, as on the Mac.
  $effect(() => {
    void brain.area;
    selected = null;
  });
  // The lists that hold changes are wider, as the Mac's ideal column widths are.
  $effect(() => {
    sidebarWidth = ["timeline", "review", "conflicts"].includes(brain.area) ? 320 : 250;
  });
  $effect(() => {
    document.title = title;
  });
  // How long AI apps wait for an answer, and what explains their requests (Settings › Connected
  // AIs), for the request centre.
  $effect(() => {
    const c = brain.config;
    if (c) permissions.configure(c.permission_wait ?? 60, c.explainer ?? "apple");
  });
  // The Chat tab reads its chat when shown, and the saved chats of the memory folder in use.
  $effect(() => {
    if (started && brain.area === "chat") void chats.refresh();
  });
  $effect(() => {
    void vault?.id;
    if (started) void chats.reloadSaved();
  });
  // Changes get readable titles from Phi-4-mini in the background while the window is shown, as
  // the Mac does with Apple Intelligence.
  $effect(() => {
    void brain.proposals;
    void brain.revisions;
    void local.status;
    if (started && brain.visible) local.titleChanges();
  });
  // The day's snapshot, when it's turned on: looked at once EditR opens and each hour after, also
  // while it runs in the tray.
  $effect(() => {
    if (!started || !vault?.id) return;
    void snapshots.runIfDue();
    const timer = setInterval(() => void snapshots.runIfDue(), 3_600_000);
    return () => clearInterval(timer);
  });
  // The tray icon follows the engine's setting, as the Mac's menu bar extra does.
  $effect(() => {
    const c = brain.config;
    if (!c) return;
    const waiting = brain.proposals.length;
    void tray(c.enable_menu_bar_utility, waiting ? `EditR · ${count(waiting, "change")} to review` : "EditR").catch(() => {});
  });

  // The Mac's Memory menu. Windows apps have no menu bar, so it lives in the title bar.
  const memoryMenu: MenuItem[] = $derived([
    { label: "New Note", shortcut: "Ctrl+N", icon: "compose", action: () => (brain.sheet = "newNote") },
    { label: "Save Note", shortcut: "Ctrl+S", icon: "save", action: () => void brain.flushDrafts() },
    ...[...brain.drafts]
      .sort((a, b) => a.path.localeCompare(b.path))
      .map((doc) => ({ label: `Recover Unsaved Draft: ${doc.path}`, icon: "warning" as const, action: () => (brain.recovering = doc) })),
    { label: "Quick Search", shortcut: "Ctrl+K", icon: "search", action: () => (brain.sheet = "search") },
    { label: "Share with Other AIs", shortcut: "Ctrl+Shift+B", icon: "share", action: () => (brain.sheet = "bridge") },
    { label: "Tidy Up Notes", icon: "sparkle", action: () => void brain.tidyUp() },
    { label: "Dream Now", icon: "moon", disabled: dreamer.running, action: () => dreamer.start() },
    { label: "Review Dream…", icon: "moonFill", disabled: !dreamer.view?.dream, action: () => (dreamer.reviewing = true) },
    { label: "Reorganize with AI…", shortcut: "Ctrl+Shift+R", icon: "wand", action: () => reorganizeSelection() },
    "separator",
    { label: "Sync Now", icon: "timeline", action: () => void brain.refresh() },
  ]);

  /** Reorganize, with the open note chosen. */
  function reorganizeSelection() {
    void reorganizer.open(note ? [note.path] : []);
  }

  function go(area: Area) {
    brain.go(area);
  }

  $effect(() => {
    (async () => {
      await prefs.load();
      if (prefs.values.studioStartup) void studio.change("load", prefs.values.studioStartup);
      await look.start();
      await listen<boolean>("main-visible", (e) => brain.setVisible(e.payload));
      // The tray panel opens a note or an area here.
      await listen<{ area?: Area; path?: string }>("open-in-main", ({ payload }) => {
        brain.settingsOpen = false;
        if (payload.path) brain.openNote(payload.path);
        else if (payload.area) brain.go(payload.area);
      });
      // Save drafts before quitting; a draft that can't be saved stops the quit and is offered
      // for recovery, as on the Mac.
      await listen("quit-requested", async () => {
        if (await brain.flushDrafts()) await quit();
        else await quitCancel();
      });
      brain.setVisible(true);
      await brain.start();
      await chats.follow();
      await permissions.follow();
      await followMemoryAI();
      await local.start();
      started = true;
      // Shown once the first frame is drawn in the right look, so the window doesn't flash.
      requestAnimationFrame(() => void getCurrentWindow().show());
    })();
  });

  function shortcut(event: KeyboardEvent) {
    if (!event.ctrlKey || event.altKey) return;
    const key = event.key.toLowerCase();
    if (key === ",") {
      event.preventDefault();
      brain.openSettings(prefs.values.settingsPane);
      return;
    }
    if (key === "s" && !event.shiftKey) {
      event.preventDefault();
      void brain.flushDrafts();
      return;
    }
    if (!vault || brain.sheet || brain.settingsOpen) return;
    if (!event.shiftKey && /^[123]$/.test(key)) go(places[Number(key) - 1]);
    else if (key === "n" && !event.shiftKey) brain.sheet = "newNote";
    else if (key === "k" && !event.shiftKey) brain.sheet = "search";
    else if (key === "b" && event.shiftKey) brain.sheet = "bridge";
    else if (key === "r" && event.shiftKey && !reorganizer.shown && !dreamer.reviewing) reorganizeSelection();
    else return;
    event.preventDefault();
  }

  function resize(event: PointerEvent) {
    const handle = event.currentTarget as HTMLElement;
    handle.setPointerCapture(event.pointerId);
    const start = event.clientX - sidebarWidth;
    const move = (e: PointerEvent) => (sidebarWidth = Math.min(420, Math.max(210, e.clientX - start)));
    const up = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
  }

  async function approveAll() {
    confirmApproveAll = false;
    approvedSummary = await brain.approveAll();
  }

  const empties: Partial<Record<Area, { title: string; detail: string; icon: IconName }>> = {
    review: { title: "Select a change to review", detail: "See exactly what an AI wants to change before you approve it.", icon: "review" },
    conflicts: { title: "Select a conflict", detail: "Keep the existing memory, use the new one, or write your own.", icon: "conflicts" },
    timeline: { title: "Select a change", detail: "See what changed and restore an earlier version.", icon: "timeline" },
  };
</script>

<svelte:window onkeydown={shortcut} />

<div class="window" class:busy={brain.changingVault}>
  <TitleBar {title}>
    {#snippet centre()}
      {#if vault && !brain.settingsOpen}<PlaceSwitch selection={placeOf(brain.area)} choose={go} />{/if}
    {/snippet}
    {#snippet tools()}
      {#if vault && !brain.settingsOpen}
        <Button
          kind="subtle"
          icon="panelLeft"
          label={prefs.values.showSidebar ? "Hide Sidebar" : "Show Sidebar"}
          title={prefs.values.showSidebar ? "Hide the sidebar" : "Show the sidebar"}
          onclick={() => prefs.set("showSidebar", !prefs.values.showSidebar)}
        />
        <Button kind="subtle" icon="compose" label="New Note" title="New note (Ctrl+N)" onclick={() => (brain.sheet = "newNote")} />
        <Button kind="subtle" icon="search" label="Search" title="Search your memories (Ctrl+K)" onclick={() => (brain.sheet = "search")} />
        <Button
          kind="subtle"
          icon="share"
          label="Share with Other AIs"
          title="Share with other AIs: copy a summary of your memories, or bring in what another AI knows about you (Ctrl+Shift+B)"
          onclick={() => (brain.sheet = "bridge")}
        />
        {#if brain.area === "chat"}
          <Button
            kind="subtle"
            icon="panel"
            label={prefs.values.chatShowsAIs ? "Hide AIs" : "Show AIs"}
            title={prefs.values.chatShowsAIs ? "Hide the chat's AIs" : "Show the chat's AIs: who's here, models, effort and the invite"}
            onclick={() => prefs.set("chatShowsAIs", !prefs.values.chatShowsAIs)}
          />
        {:else if note}
          <Button
            kind="subtle"
            icon="panel"
            label="Note Details"
            title={prefs.values.showInspector
                ? "Hide this note's details"
                : "Show this note's details: tags, links and earlier versions"}
            onclick={() => prefs.set("showInspector", !prefs.values.showInspector)}
          />
        {/if}
        <Menu items={memoryMenu} label="Memory" title="Memory: notes, search, sharing and tidying up" align="right" triggerClass="toolbar-more">
          {#snippet trigger()}<Icon name="more" />{/snippet}
        </Menu>
      {/if}
    {/snippet}
  </TitleBar>

  <div class="requests"><PermissionCards /></div>

  {#if brain.settingsOpen}
    <Settings />
  {/if}
  {#if vault}
    <div class="split" hidden={brain.settingsOpen}>
      {#if prefs.values.showSidebar}
        <aside style:width="{sidebarWidth}px">
          <Sidebar bind:selected onapproveall={() => (confirmApproveAll = true)} />
        </aside>
        <div class="handle" role="separator" aria-orientation="vertical" aria-label="Resize the sidebar" onpointerdown={resize}></div>
      {/if}
      <main class="detail">
        {#if brain.area === "chat"}
          <div class="chat-area">
            {#if chats.opened}
              {#key chats.opened.id}<SavedChatView chat={chats.opened} />{/key}
            {:else if chats.view}
              <ChatView view={chats.view} />
            {/if}
            {#if prefs.values.chatShowsAIs && !chats.opened && chats.view}
              <aside class="inspector">{#key chats.view.chat.id}<ChatMembers view={chats.view} />{/key}</aside>
            {/if}
          </div>
        {:else if brain.area === "atlas"}
          {#key vault.id}<Atlas />{/key}
        {:else if proposal}
          {#key proposal.proposal_id}<ReviewDetail {proposal} />{/key}
        {:else if conflict}
          {#key conflict.id}<ConflictDetail {conflict} />{/key}
        {:else if revision}
          {#key revision.commit}<TimelineDetail {revision} />{/key}
        {:else if note}
          {#key vault.id + note.path}<NoteEditor {note} />{/key}
        {:else if brain.area === "home"}
          <Overview />
        {:else}
          {@const empty = empties[brain.area] ?? {
            title: "Select a memory",
            detail: "Choose a memory in the list to read and edit it.",
            icon: brain.area as IconName,
          }}
          <div class="empty">
            <Icon name={empty.icon} size={40} />
            <strong>{brain.area === "review" && !brain.proposals.length ? "Nothing to review" : empty.title}</strong>
            <span>{empty.detail}</span>
          </div>
        {/if}
      </main>
    </div>
  {:else if brain.settingsOpen}
    <!-- Settings can open before a folder is chosen. -->
  {:else if !started || !brain.loaded}
    <div class="empty" aria-label="Loading your memories" role="status"><Activity size={20} /></div>
  {:else}
    <div class="first-run">
      {#if prefs.values.style === "retro"}
        <PixelReader unit={5} />
      {:else}
        <span class="books"><Icon name="journal" size={40} /></span>
      {/if}
      <h1 class="t-largeTitle">Your second brain</h1>
      <p>Choose a folder for your Markdown notes.</p>
      <div class="stack">
        <Button kind="primary" icon="brain" onclick={() => void brain.choose("init")}>Create New Second Brain</Button>
        <Button icon="folderOpen" onclick={() => void brain.choose("open")}>Open Existing Folder / Obsidian Vault</Button>
        <Button icon="cloud" onclick={() => void brain.choose("open", true)}>Open Folder in Google Drive</Button>
      </div>
    </div>
  {/if}
</div>

{#if brain.sheet === "newNote" || brain.sheet === "rename"}
  <NameSheet rename={brain.sheet === "rename"} />
{:else if brain.sheet === "search"}
  <SearchPalette />
{:else if brain.sheet === "bridge"}
  <BridgeView />
{:else if brain.sheet === "audit"}
  <AuditView />
{/if}

{#if reorganizer.shown}
  <ReorganizeSheet />
{:else if dreamer.reviewing}
  <DreamReview />
{/if}

{#if connecting && !brain.sheet}
  <ConnectSetup onclose={() => (connecting = false)} />
{/if}

{#if brain.recovering}
  <RecoverDraft doc={brain.recovering} />
{/if}

{#if confirmApproveAll}
  <Dialog label="Approve all changes" onclose={() => (confirmApproveAll = false)} width={440}>
    <h2 class="t-title3">Approve all {brain.proposals.length} changes?</h2>
    <p>
      Each change is applied to its note, oldest first. A change whose note was edited after it was proposed stays in the
      queue. You can restore earlier versions from History.
    </p>
    {#snippet footer()}
      <Button kind="primary" onclick={approveAll}>Approve All</Button>
      <Button onclick={() => (confirmApproveAll = false)}>Cancel</Button>
    {/snippet}
  </Dialog>
{/if}

{#if approvedSummary}
  <Dialog label="Approved" onclose={() => (approvedSummary = null)} width={440}>
    <p class="selectable">{approvedSummary}</p>
    {#snippet footer()}
      <Button kind="primary" onclick={() => (approvedSummary = null)}>OK</Button>
    {/snippet}
  </Dialog>
{/if}

<SavedChatPrompts />

{#if chats.error}
  <Dialog label="EditR" onclose={() => (chats.error = "")} width={460}>
    <h2 class="t-title3">EditR</h2>
    <p class="selectable error">{chats.error}</p>
    {#snippet footer()}
      <Button kind="primary" onclick={() => (chats.error = "")}>OK</Button>
    {/snippet}
  </Dialog>
{/if}

{#if brain.error}
  <Dialog label="EditR" onclose={() => (brain.error = "")} width={460}>
    <h2 class="t-title3">EditR</h2>
    <p class="selectable error">{brain.error}</p>
    {#snippet footer()}
      <Button kind="primary" onclick={() => (brain.error = "")}>OK</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  /* The window paints its style's canvas itself (transparent under Native's Mica) rather than
     leaving it to the page behind, which WebView2 sometimes skips on a transparent window and
     the title bar then shows the desktop through. */
  .window {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--canvas);
  }
  .busy {
    pointer-events: none;
    opacity: 0.7;
  }
  .split {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .split[hidden] {
    display: none;
  }
  aside {
    flex: none;
    min-height: 0;
  }
  :global([data-style="retro"]) aside,
  :global([data-style="folio"]) aside,
  :global([data-style="bloom"]) aside {
    background: var(--surface);
  }
  .handle {
    flex: none;
    width: 5px;
    margin: 0 -2px;
    z-index: 1;
    cursor: col-resize;
  }
  :global([data-style="retro"]) .handle,
  :global([data-style="folio"]) .handle {
    border-left: 1px solid var(--hairline);
  }
  .detail {
    flex: 1;
    min-width: 0;
    min-height: 0;
    background: var(--paper);
    overflow: hidden;
  }
  /* Native: the content sits on a lighter layer over Mica, rounded at its top-left corner, as in
     Windows 11's own apps. */
  :global([data-style="native"]) .detail {
    background: var(--surface);
    border-top: 1px solid var(--hairline);
    border-left: 1px solid var(--hairline);
    border-top-left-radius: 8px;
  }
  :global([data-style="retro"]) .detail,
  :global([data-style="folio"]) .detail,
  :global([data-style="bloom"]) .detail {
    background: var(--canvas);
  }
  .requests {
    flex: none;
    width: 100%;
    max-width: 820px;
    align-self: center;
  }
  .chat-area {
    display: flex;
    height: 100%;
    container-type: inline-size;
  }
  .inspector {
    flex: none;
    width: 290px;
    min-width: 0;
    overflow-y: auto;
    border-left: 1px solid var(--hairline);
  }
  /* A narrow window, such as one snapped to half the screen, leaves the chat room to write. */
  @container (max-width: 760px) {
    .inspector {
      width: 232px;
    }
  }
  .first-run {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 18px;
    padding: 40px;
  }
  .first-run p {
    margin: 0;
  }
  .books {
    color: var(--text);
  }
  .error {
    white-space: pre-wrap;
  }
</style>
