<script lang="ts">
  // The one sidebar, as on the Mac: the memory folder at the top, the list for where you are, and
  // how AI changes apply, when it was last updated and Settings at the bottom.
  import { openPath } from "@tauri-apps/plugin-opener";
  import { areaKind, areaNames, brain, placeOf } from "../lib/brain.svelte";
  import { clock, when } from "../lib/format";
  import { kindColour } from "../lib/theme";
  import { chats, type ChatSummary, type SavedChat } from "../lib/chats.svelte";
  import { savedChatItems, savedPrompts } from "../lib/savedChats.svelte";
  import { savedWhen } from "../screens/chat/SavedChatView.svelte";
  import Button from "./Button.svelte";
  import ContextMenu from "./ContextMenu.svelte";
  import Icon from "./Icon.svelte";
  import Menu, { type MenuItem } from "./Menu.svelte";

  let { selected = $bindable(), onapproveall }: { selected: string | null; onapproveall: () => void } = $props();

  let filter = $state("");
  const vault = $derived(brain.vault!);

  const vaultItems: MenuItem[] = $derived([
    ...(brain.config?.vaults ?? []).map((v) => ({
      label: v.name,
      checked: v.id === brain.config?.active_vault_id,
      action: () => void brain.change(["vault", "switch", "--id", v.id]),
    })),
    "separator",
    { label: "Show Memory Folder in File Explorer", icon: "folderOpen", action: () => void openPath(vault.path) },
    { label: "Choose Folder…", icon: "folderAdd", action: () => void brain.choose("open") },
  ]);

  type Row = { id: string; title: string; subtitle: string; kind?: string };
  const rows: Row[] = $derived.by(() => {
    switch (brain.area) {
      case "atlas": {
        const f = filter.toLowerCase();
        return brain.notes
          .filter((n) => !f || n.title.toLowerCase().includes(f) || n.path.toLowerCase().includes(f))
          .map((n) => ({ id: n.path, title: n.title, subtitle: n.path, kind: n.type }));
      }
      case "home":
        return brain.notes.slice(0, 30).map((n) => ({ id: n.path, title: n.title, subtitle: n.path, kind: n.type }));
      case "review":
        return brain.proposals.map((p) => ({
          id: p.proposal_id,
          title: p.title ?? p.target_path,
          subtitle: p.title ? p.target_path : p.reason,
        }));
      case "conflicts":
        return brain.conflicts.map((c) => ({ id: c.id, title: c.target_path, subtitle: c.incoming }));
      case "timeline":
        return brain.revisions.map((r) => ({ id: r.commit, title: r.title ?? r.message, subtitle: when(r.timestamp) }));
      case "chat":
        return [];
      default:
        return brain.notes
          .filter((n) => n.type === areaKind(brain.area))
          .map((n) => ({ id: n.path, title: n.title, subtitle: n.summary }));
    }
  });
  /** Lists of notes select a note; the others select a change, a conflict or a revision. */
  const listsNotes = $derived(!["review", "conflicts", "timeline", "chat"].includes(brain.area));
  const current = $derived(listsNotes ? brain.selection : selected);
  function noteIcon(kind: string) {
    if (kind === "project") return "projects";
    return kind === "profile" || kind === "knowledge" || kind === "journal" ? kind : "brain";
  }
  const heading = $derived(brain.area === "home" ? "Recently updated" : brain.area === "atlas" ? "" : areaNames[brain.area]);

  // The Chat tab's list, as the Mac's ChatList: the open chats, then saved chats by project.
  const shownChat = $derived(chats.opened ? null : chats.shown);
  const showsNewChat = $derived(chats.opened !== null || !chats.list.find((c) => c.id === chats.shown)?.unused);
  const groups = $derived.by(() => {
    const by = new Map<string, SavedChat[]>();
    for (const chat of chats.saved) by.set(chat.project, [...(by.get(chat.project) ?? []), chat]);
    return [...by.entries()].sort(([a], [b]) => (a === "" ? 1 : b === "" ? -1 : a.localeCompare(b)));
  });
  let chatMenu = $state<{ x: number; y: number; items: MenuItem[]; label: string } | null>(null);
  function chatStatus(chat: ChatSummary): string {
    if (chat.running) return "Council working…";
    if (chat.unused) return "New";
    return `${chat.members.length + 1} in the chat` + (chat.onAir ? " · on air" : "") + (chat.autosave ? " · saving" : "");
  }
  function savedMenu(event: MouseEvent, chat: SavedChat) {
    event.preventDefault();
    chatMenu = {
      x: event.clientX,
      y: event.clientY,
      label: chat.title,
      items: [{ label: "Continue This Chat", icon: "onAir", action: () => void chats.continueSaved(chat.id) }, "separator", ...savedChatItems(chat)],
    };
  }
  function projectMenu(event: MouseEvent, project: string) {
    event.preventDefault();
    if (!project) return;
    chatMenu = {
      x: event.clientX,
      y: event.clientY,
      label: project,
      items: [{ label: "Rename Project…", icon: "rename", action: () => { savedPrompts.current = { kind: "renameProject", project }; } }],
    };
  }

  function pick(id: string) {
    if (listsNotes) brain.selection = id;
    else selected = id;
  }
  function key(event: KeyboardEvent) {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (!step || !rows.length) return;
    event.preventDefault();
    const at = rows.findIndex((r) => r.id === current);
    const next = rows[Math.min(Math.max(at + step, 0), rows.length - 1)];
    pick(next.id);
    (event.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-id="${CSS.escape(next.id)}"]`)?.scrollIntoView({ block: "nearest" });
  }
</script>

<nav class="sidebar" aria-label="Sidebar">
  <div class="vault">
    <Menu items={vaultItems} label="Memory folder" title="Switch memory folders">
      {#snippet trigger()}
        <Icon name="drive" />
        <span class="t-headline">{vault.name}</span>
        <Icon name="chevronDown" size={12} />
      {/snippet}
    </Menu>
    <span class="t-caption secondary">{vault.is_cloud_synced ? "Cloud folder" : "Local folder"}</span>
  </div>

  {#if placeOf(brain.area) === "home" && (brain.area !== "home" || brain.selection)}
    <div class="action">
      <Button kind="subtle" icon="back" title="Back to Home" onclick={() => brain.go("home")}>Home</Button>
    </div>
  {/if}
  {#if brain.area === "review" && brain.proposals.length > 1}
    <div class="action">
      <Button kind="subtle" icon="approve" title="Approve every change in the Review Queue" onclick={onapproveall}>Approve All</Button>
    </div>
  {/if}

  {#if brain.area === "atlas"}
    <input class="field filter" type="search" placeholder="Find a memory" aria-label="Filter memories" bind:value={filter} />
  {/if}

  {#if brain.area === "review" && !brain.proposals.length}
    <div class="empty">
      <Icon name="approve" size={28} />
      <span class="t-headline">All caught up</span>
      <span class="t-caption secondary">Changes that AIs propose appear here for your approval.</span>
    </div>
  {:else if brain.area === "conflicts" && !brain.conflicts.length}
    <div class="empty">
      <Icon name="approve" size={28} />
      <span class="t-headline">No conflicts</span>
      <span class="t-caption secondary">Contradictions EditR cannot settle on its own appear here.</span>
    </div>
  {:else if brain.area === "chat"}
    <div class="list scroll" aria-label="Chats">
      <div class="eyebrow section">Open chats</div>
      {#each chats.list as chat (chat.id)}
        <div
          class="row-item chat-row"
          class:selected={chat.id === shownChat}
          role="button"
          tabindex="0"
          onclick={() => void chats.select(chat.id)}
          onkeydown={(e) => e.key === "Enter" && void chats.select(chat.id)}
        >
          <span class="mode" class:on-air={chat.onAir} class:busy={chat.busy} title={chat.council ? "Council mode" : "Group mode"}>
            <Icon name={chat.council ? "council" : "chat"} />
          </span>
          <span class="text">
            <span class="title">{chat.title}</span>
            <span class="t-caption secondary">{chatStatus(chat)}</span>
          </span>
          <button
            type="button"
            class="close"
            aria-label="Close {chat.title}"
            title={chat.autosave ? "Close this chat. Its history is saved." : "Close this chat"}
            onclick={(e) => {
              e.stopPropagation();
              void chats.close(chat.id);
            }}><Icon name="dismissCircle" /></button
          >
        </div>
      {/each}
      {#if showsNewChat}
        <Button kind="subtle" icon="add" title="Open another chat. Several can run at once, each with its own AIs." onclick={() => void chats.open()}
          >New Chat</Button
        >
      {/if}
      {#if !chats.saved.length}
        <div class="eyebrow section">Saved chats</div>
        <p class="t-caption secondary hint">New chats, and chats you save, appear here.</p>
      {/if}
      {#each groups as [project, list] (project)}
        <div class="eyebrow section" role="heading" aria-level="3" oncontextmenu={(e) => projectMenu(e, project)}>{project || "Saved chats"}</div>
        {#each list as chat (chat.id)}
          <div
            class="row-item"
            class:selected={chats.opened?.id === chat.id}
            role="button"
            tabindex="0"
            title="Open this chat"
            onclick={() => void chats.openSaved(chat.id)}
            onkeydown={(e) => e.key === "Enter" && void chats.openSaved(chat.id)}
            oncontextmenu={(e) => savedMenu(e, chat)}
          >
            <span class="text">
              <span class="title saved-title">{chat.title}</span>
              <span class="t-caption secondary title">{[chat.participants.join(", "), savedWhen(chat.updated)].filter(Boolean).join(" · ")}</span>
            </span>
          </div>
        {/each}
      {/each}
    </div>
  {:else}
    <div class="list scroll" role="listbox" aria-label={heading || "Memories"} tabindex="0" onkeydown={key}>
      {#if heading}<div class="eyebrow section">{heading}</div>{/if}
      {#each rows as row (row.id)}
        <div
          class="row-item"
          class:selected={row.id === current}
          role="option"
          tabindex="-1"
          aria-selected={row.id === current}
          data-id={row.id}
          onclick={() => pick(row.id)}
          onkeydown={(e) => e.key === "Enter" && pick(row.id)}
        >
          {#if brain.area === "home"}
            <span style:color={kindColour(row.kind ?? "")} title={row.subtitle}><Icon name={noteIcon(row.kind ?? "")} /></span>
          {:else if row.kind}
            <span class="dot" style:background={kindColour(row.kind)}></span>
          {/if}
          <span class="text">
            <span class="title">{row.title}</span>
            {#if row.subtitle && brain.area !== "home"}<span class="t-caption secondary subtitle">{row.subtitle}</span>{/if}
          </span>
        </div>
      {/each}
    </div>
  {/if}

  <footer>
    <button
      type="button"
      class="mode t-caption secondary"
      title="Choose how AI changes reach your memories"
      onclick={() => brain.openSettings("changes")}
    >
      <Icon name={brain.mode === "direct" ? "bolt" : "shield"} size={14} />
      {brain.mode === "direct" ? "AI changes apply at once" : "AI changes need your approval"}
    </button>
    <div class="row">
      {#if brain.synced}<span class="t-caption2 secondary">Up to date as of {clock(brain.synced)}</span>{/if}
      <span class="spacer"></span>
      <Button kind="subtle" icon="settings" label="Settings" title="Settings (Ctrl+,)" onclick={() => brain.openSettings("general")} />
    </div>
  </footer>
</nav>

{#if chatMenu}
  <ContextMenu items={chatMenu.items} label={chatMenu.label} x={chatMenu.x} y={chatMenu.y} onclose={() => (chatMenu = null)} />
{/if}

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
  }
  .vault {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 8px 12px;
  }
  .vault :global(.trigger) {
    margin-left: -6px;
  }
  .action {
    padding: 0 8px 4px;
  }
  .filter {
    width: calc(100% - 20px);
    margin: 0 10px 8px;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 6px 6px;
    outline: none;
  }
  .section {
    padding: 10px 10px 6px;
  }
  .row-item {
    position: relative;
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 6px 10px;
    margin: 1px 0;
    border-radius: var(--r-control);
  }
  .row-item:hover {
    background: var(--secondary-container);
  }
  .row-item.selected {
    background: var(--secondary-container);
  }
  :global([data-style="native"]) .row-item.selected::before {
    content: "";
    position: absolute;
    left: 0;
    top: 50%;
    width: 3px;
    height: 16px;
    margin-top: -8px;
    border-radius: 2px;
    background: var(--primary);
  }
  :global([data-style="bloom"]) .row-item {
    border-radius: 999px;
    padding: 8px 14px;
  }
  :global([data-style="bloom"]) .row-item.selected {
    background: var(--primary-container);
    color: var(--on-primary-container);
  }
  :global([data-style="folio"]) .row-item.selected {
    background: var(--surface-high);
  }
  .list:focus-visible .row-item.selected {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    margin-top: 6px;
    border-radius: 999px;
  }
  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .subtitle {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .chat-row {
    align-items: center;
  }
  .mode {
    display: inline-flex;
    color: var(--text-2);
  }
  .mode.on-air {
    color: #30b0c7;
  }
  .mode.busy {
    animation: pulse 1.2s ease-in-out infinite;
  }
  .close {
    display: inline-flex;
    margin-left: auto;
    padding: 2px;
    border: none;
    background: none;
    border-radius: 999px;
    color: var(--text-2);
    opacity: 0.6;
  }
  .close:hover {
    opacity: 1;
  }
  .chat-row .text {
    flex: 1;
  }
  .saved-title {
    white-space: normal;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .hint {
    margin: 0;
    padding: 0 10px;
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .mode.busy {
      animation: none;
    }
  }
  .empty {
    flex: 1;
    padding: 24px 16px;
    text-align: center;
  }
  footer {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 10px;
  }
  .mode {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 2px 0;
    border: none;
    background: none;
    text-align: left;
  }
  .mode:hover {
    color: var(--text);
  }
  :global([data-style="retro"]) .row-item.selected {
    background: var(--primary-container);
    color: var(--on-primary-container);
    box-shadow: inset 0 0 0 1px var(--primary);
  }
</style>
