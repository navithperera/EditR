<script lang="ts" module>
  export type AtlasAction = "Add Memory" | "Add Branch" | "Edit Memory" | "Edit Connections" | "Remove Memory";
</script>

<script lang="ts">
  // Add, branch, edit, connect or remove a memory from the atlas: a port of AtlasEditor in
  // macos/EditR/Views/MemoryAtlas.swift, with the same engine commands. In approval mode every
  // change waits in the Review Queue.
  import { brain } from "../lib/brain.svelte";
  import { engine, message } from "../lib/bridge";
  import { notePath, sha256 } from "../lib/format";
  import { kindName, kinds } from "../lib/atlas/geometry";
  import type { IconName } from "../lib/icons";
  import { kindColour } from "../lib/theme";
  import type { NoteRow, ReadNote } from "../lib/types";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Icon from "../components/Icon.svelte";

  let {
    operation,
    note,
    onclose,
    onsaved,
  }: {
    operation: AtlasAction;
    note: NoteRow | null;
    onclose: () => void;
    /** Whether the change was staged for review, and the new memory's path if any. */
    onsaved: (staged: boolean, path: string | null) => void;
  } = $props();

  const icons: Record<AtlasAction, IconName> = {
    "Add Memory": "add",
    "Add Branch": "branch",
    "Edit Memory": "edit",
    "Edit Connections": "link",
    "Remove Memory": "trash",
  };
  const folderOf = (kind: string) => (kind === "project" ? "projects" : kind);

  let folder = $state("knowledge");
  let title = $state("");
  let path = $state("");
  let body = $state("");
  let base = $state("");
  let edited = $state("");
  let old = $state("");
  /** The chosen destination. Empty removes the connection; null means nothing chosen yet. */
  let target = $state<string | null>(null);
  let query = $state("");
  let error = $state("");
  let busy = $state(false);
  let loaded = $state(false);

  const creating = $derived(operation === "Add Memory" || operation === "Add Branch");
  const approval = $derived(brain.mode !== "direct");
  const suggested = $derived.by(() => {
    const dir = operation === "Add Branch" && note ? note.path.split("/").slice(0, -1).join("/") : folder;
    return notePath(title, dir || ".").replace(/^\.\//, "") || (dir ? `${dir}/memory.md` : "memory.md");
  });
  const outgoing = $derived(brain.atlasLinks.filter((l) => l.length === 2 && l[0] === note?.path).map((l) => l[1]));
  const candidates = $derived.by(() => {
    const connected = new Set(outgoing);
    const q = query.toLowerCase();
    return brain.notes.filter(
      (n) => n.path !== note?.path && !connected.has(n.path) && (!q || n.title.toLowerCase().includes(q) || n.path.toLowerCase().includes(q)),
    );
  });
  // A hash of the edited text, so Save waits for a real change.
  $effect(() => {
    const text = body;
    void sha256(text).then((h) => text === body && (edited = h));
  });
  const valid = $derived.by(() => {
    if (creating) return title.trim() !== "";
    if (operation === "Edit Connections") {
      if (target === null) return false;
      return old === "" ? target !== "" : target !== old;
    }
    return loaded && (operation !== "Edit Memory" || edited !== base);
  });
  const destructive = $derived(operation === "Remove Memory" || (operation === "Edit Connections" && target === ""));
  const confirmTitle = $derived.by(() => {
    if (busy) return "Saving…";
    if (approval) return "Send for Review";
    switch (operation) {
      case "Remove Memory":
        return "Move to Recycle Bin";
      case "Edit Connections":
        return target === "" ? "Remove Link" : "Save Link";
      case "Add Memory":
      case "Add Branch":
        return "Create";
      default:
        return "Save";
    }
  });

  $effect(() => {
    if ((operation !== "Edit Memory" && operation !== "Remove Memory") || !note) return;
    engine<ReadNote>(["notes", "read", "--path", note.path, ...brain.guardArgs]).then(
      async (result) => {
        body = result.raw;
        base = await sha256(result.raw);
        loaded = true;
      },
      (e) => (error = message(e)),
    );
  });

  async function save() {
    if (!valid || busy) return;
    busy = true;
    let args: string[];
    let input: string | undefined;
    let created: string | null = null;
    if (creating) {
      created = path.trim() || suggested;
      args = ["atlas", "create", "--path", created, "--title", title, "--content-stdin"];
      if (operation === "Add Branch" && note) args.push("--parent", note.path);
      input = body;
    } else if (!note) {
      busy = false;
      return;
    } else if (operation === "Edit Connections") {
      args = ["atlas", "link", "--path", note.path];
      if (old) args.push("--old", old);
      if (target) args.push("--new", target);
    } else {
      args = [
        operation === "Edit Memory" ? "upsert" : "delete_memory",
        "--path",
        note.path,
        "--source-ai",
        "user",
        "--reason",
        `${operation} in Atlas`,
        "--base-sha256",
        base,
      ];
      if (operation === "Edit Memory") {
        args.push("--content-stdin");
        input = body;
      }
    }
    try {
      const result = await engine<{ proposal_id?: string | null }>([...args, ...brain.guardArgs], input);
      await brain.refresh();
      onsaved(!!result?.proposal_id, created);
      onclose();
    } catch (e) {
      error = message(e);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog label={operation} width={560} persistent={busy} {onclose}>
  <div class="head">
    <span class="symbol"><Icon name={icons[operation]} size={24} /></span>
    <div class="stack tight">
      <h2 class="t-title2">{operation}</h2>
      {#if operation !== "Add Memory" && note}<span class="t-subheadline secondary one-line">{note.title}</span>{/if}
    </div>
  </div>

  <form id="atlas-editor" class="stack" onsubmit={(e) => (e.preventDefault(), void save())}>
    {#if creating}
      <div class="grid">
        <label for="atlas-title">Title</label>
        <!-- svelte-ignore a11y_autofocus -->
        <input id="atlas-title" class="field" autofocus placeholder="What should this memory be called?" bind:value={title} />
        {#if operation === "Add Memory"}
          <span>Folder</span>
          <div class="kinds" role="radiogroup" aria-label="Folder">
            {#each kinds as kind (kind)}
              <button
                type="button"
                class="chip kind"
                class:on={folder === folderOf(kind)}
                role="radio"
                aria-checked={folder === folderOf(kind)}
                onclick={() => ((folder = folderOf(kind)), (path = ""))}
              >
                <span class="dot" style:background={kindColour(kind)}></span>{kindName(kind)}
              </button>
            {/each}
          </div>
        {:else if note}
          <span>Branch of</span>
          <span class="one-line">{note.title}</span>
        {/if}
        <label for="atlas-file">File</label>
        <input id="atlas-file" class="field mono" placeholder={suggested} bind:value={path} />
      </div>
    {/if}

    {#if creating || operation === "Edit Memory"}
      <label class="t-subheadline secondary" for="atlas-body">{creating ? "Memory" : "Markdown and metadata"}</label>
      <textarea id="atlas-body" class="field body" class:mono={!creating} disabled={!creating && !loaded} bind:value={body}></textarea>
    {:else if operation === "Edit Connections"}
      <select class="field" aria-label="Link" bind:value={old} onchange={() => (target = null)}>
        <option value="">Add a new link</option>
        {#each outgoing as p (p)}
          <option value={p}>Change link to {brain.notes.find((n) => n.path === p)?.title ?? p}</option>
        {/each}
      </select>
      <input class="field" type="search" placeholder="Find destination memory" aria-label="Find destination memory" bind:value={query} />
      <div class="targets scroll" role="listbox" aria-label="Destination">
        {#if old}
          <button type="button" class="target danger" class:selected={target === ""} role="option" aria-selected={target === ""} onclick={() => (target = "")}>
            <Icon name="linkRemove" size={16} />Remove this link
          </button>
        {/if}
        {#each candidates as n (n.path)}
          <button type="button" class="target" class:selected={target === n.path} role="option" aria-selected={target === n.path} onclick={() => (target = n.path)}>
            <span class="dot" style:background={kindColour(n.type)}></span>
            <span class="stack tight">
              <span>{n.title}</span>
              <span class="t-caption secondary">{n.path}</span>
            </span>
          </button>
        {/each}
      </div>
    {:else}
      <p class="warning">
        <span class="caution"><Icon name="warning" size={16} /></span>
        {approval
          ? "Propose removing this memory. Once approved, its file moves to the Recycle Bin. Other notes keep their text and links."
          : "Move this memory's file to the Recycle Bin? You can recover it from there. Other notes keep their text and links."}
      </p>
    {/if}

    {#if error}
      <p class="error selectable"><Icon name="dismissCircle" size={16} />{error}</p>
    {/if}
  </form>

  {#snippet footer()}
    <span
      class="mode t-caption secondary"
      title={approval ? "Changes wait in the Review Queue until you approve them." : "Changes are written to your vault immediately."}
    >
      <Icon name={approval ? "inbox" : "compose"} size={14} />{approval ? "Approval Queue" : "Direct Edits"}
    </span>
    <Button disabled={busy} onclick={onclose}>Cancel</Button>
    <span class:destructive>
      <Button kind="primary" type="submit" form="atlas-editor" disabled={busy || !valid}>{confirmTitle}</Button>
    </span>
  {/snippet}
</Dialog>

<style>
  h2,
  p {
    margin: 0;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 14px;
  }
  .symbol {
    color: var(--primary);
    display: inline-flex;
  }
  .tight {
    gap: 1px;
    min-width: 0;
  }
  .one-line {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .grid {
    display: grid;
    grid-template-columns: 80px 1fr;
    align-items: center;
    gap: 10px 12px;
  }
  .kinds {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .kind {
    border: 1px solid transparent;
    font: inherit;
    font-size: 13px;
    color: inherit;
    padding: 3px 10px;
  }
  .kind.on {
    border-color: var(--primary);
    background: var(--primary-container);
    color: var(--on-primary-container);
  }
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 999px;
  }
  .body {
    min-height: 160px;
    height: 200px;
  }
  .targets {
    display: flex;
    flex-direction: column;
    gap: 2px;
    height: 200px;
    padding: 4px;
    border: 1px solid var(--hairline);
    border-radius: var(--r-field);
  }
  .target {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border: none;
    border-radius: var(--r-control);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
  }
  .target:hover,
  .target.selected {
    background: var(--secondary-container);
  }
  .target.danger {
    color: var(--danger);
  }
  .warning,
  .error {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .caution {
    color: var(--caution);
    display: inline-flex;
  }
  .error {
    color: var(--danger);
  }
  .mode {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-right: auto;
  }
  .destructive :global(.button.primary) {
    background: var(--danger);
    border-color: var(--danger);
  }
</style>
