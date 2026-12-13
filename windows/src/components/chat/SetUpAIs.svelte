<script lang="ts">
  import { studio } from "../../lib/studio.svelte";
  import Activity from "../Activity.svelte";
  // Set Up AIs, as the Mac's MixRMembers sheet: the AIs new chats start with, in order (the first
  // that's on leads the council), each with its model, effort, web search and seats. DreamR and
  // Reorganize use the same list.
  import { localModelLabel } from "../../lib/chat";
  import { chats, type RosterRow } from "../../lib/chats.svelte";
  import Button from "../Button.svelte";
  import ContextMenu from "../ContextMenu.svelte";
  import Dialog from "../Dialog.svelte";
  import Icon from "../Icon.svelte";
  import Menu, { type MenuItem } from "../Menu.svelte";
  import Avatar from "./Avatar.svelte";
  import CountControl from "./CountControl.svelte";
  import SeatControls from "./SeatControls.svelte";
  import PermissionBadge from "../permissions/PermissionBadge.svelte";

  let { onclose }: { onclose: () => void } = $props();
  const MAX_SEATS = 6;

  $effect(() => {
    void chats.loadSetup(true);
    void studio.refresh();
  });
  const setup = $derived(chats.setup);
  const leader = $derived(setup?.roster.find((r) => r.member.enabled)?.id);
  const missing = $derived(
    setup ? setup.lmModels.filter((m) => !setup.roster.some((r) => r.member.engine === "lmStudio" && r.member.model === m)) : [],
  );
  const addItems: MenuItem[] = $derived(
    missing.map((model) => ({
      label: [localModelLabel(model), studio.status(model)].filter(Boolean).join(" · "),
      action: () => {
        if (!setup) return;
        const roster = [...setup.roster.map((r) => r.member), { engine: "lmStudio" as const, model, effort: "", enabled: true }];
        void chats.changeSetup("roster", { roster });
      },
    })),
  );
  let dragging = $state<number | null>(null);
  let over = $state<number | null>(null);
  let menu = $state<{ x: number; y: number; row: RosterRow; index: number } | null>(null);

  function remove(index: number) {
    if (!setup) return;
    const roster = setup.roster.map((r) => r.member).filter((_, i) => i !== index);
    void chats.changeSetup("roster", { roster });
  }
  function seats(row: RosterRow, count: number) {
    void chats.changeSetup("seats", { id: row.id, count });
  }
  /** The seat count belongs to an AI's first seat; a copy adds one to it. */
  function another(row: RosterRow) {
    const first = setup?.roster.find((r) => r.member.copy == null && r.baseName === row.baseName && r.member.engine === row.member.engine);
    if (first) seats(first, Math.min(MAX_SEATS, first.seats + 1));
  }
  function drop(index: number) {
    if (dragging !== null) void chats.moveMember(dragging, index);
    dragging = null;
    over = null;
  }
  const local = (row: RosterRow) => row.member.engine === "lmStudio";
</script>

<Dialog label="Set Up AIs" {onclose} width={460}>
  <h2 class="t-title3">Your AIs</h2>
  {#if !setup}
    <div class="loading" role="status" aria-label="Looking for AIs"><Activity size={20} /></div>
  {:else}
    <ul class="roster" aria-label="Your AIs">
      {#each setup.roster as row, i (row.id)}
        <li
          class="ai"
          class:off={!row.member.enabled}
          class:over={over === i && dragging !== i}
          draggable="true"
          ondragstart={(e) => {
            dragging = i;
            e.dataTransfer?.setData("text/plain", row.id);
          }}
          ondragover={(e) => {
            e.preventDefault();
            over = i;
          }}
          ondragleave={() => over === i && (over = null)}
          ondrop={(e) => {
            e.preventDefault();
            drop(i);
          }}
          ondragend={() => {
            dragging = null;
            over = null;
          }}
          oncontextmenu={(e) => {
            e.preventDefault();
            menu = { x: e.clientX, y: e.clientY, row, index: i };
          }}
        >
          <div class="head">
            <span class="grip" title="Drag to reorder, strongest first"><Icon name="reorder" size={14} /></span>
            <label class="toggle" title={row.member.enabled ? `Take ${row.name} out of the council` : `Add ${row.name} to the council`}>
              <input
                type="checkbox"
                role="switch"
                aria-label="{row.name} takes part"
                disabled={local(row) && !row.member.enabled && !setup.lmModels.includes(row.member.model)}
                checked={row.member.enabled}
                onchange={(e) => void chats.changeMember(i, { enabled: e.currentTarget.checked })}
              />
              <span class="track" aria-hidden="true"><span class="thumb"></span></span>
            </label>
            <Avatar name={row.baseName} onDevice={local(row)} size={22} />
            <span class="name t-headline">{row.name}</span>
            {#if local(row)}<small class="secondary">{studio.status(row.member.model)}</small>{/if}
            {#if !local(row)}
              <PermissionBadge name={row.member.engine === "codex" ? "Codex" : row.member.engine === "gemini" ? "Gemini" : row.baseName} />
            {/if}
            {#if row.id === leader}<span class="crown" title="Leads first"><Icon name="crown" size={14} /></span>{/if}
            <span class="spacer"></span>
            <span class="order">
              <button type="button" aria-label="Move {row.name} up" title="Move up" disabled={i === 0} onclick={() => void chats.moveMember(i, i - 1)}
                ><Icon name="arrowUp" size={14} /></button
              >
              <button
                type="button"
                aria-label="Move {row.name} down"
                title="Move down"
                disabled={i === setup.roster.length - 1}
                onclick={() => void chats.moveMember(i, i + 1)}><Icon name="arrowDown" size={14} /></button
              >
            </span>
            {#if row.member.copy != null}
              <button type="button" class="remove" aria-label="Remove {row.name}" title="Remove {row.name} from the council" onclick={() => remove(i)}
                ><Icon name="subtractCircle" /></button
              >
            {/if}
          </div>
          <div class="controls">
            <SeatControls
              name={row.name}
              model={row.member.model}
              models={row.models}
              onmodel={(model) => void chats.changeMember(i, { model })}
              effort={row.member.effort}
              efforts={row.efforts}
              oneffort={(effort) => void chats.changeMember(i, { effort })}
              search={row.canSearch ? row.searches : undefined}
              onsearch={(search) => void chats.changeMember(i, { search })}
            />
            {#if row.member.copy == null}
              <span class="seats t-caption" title="How many copies of {row.baseName} take part. Each copy has its own model and effort.">
                <span class="secondary">Seats</span>
                <CountControl title={row.baseName} value={row.seats} min={1} max={MAX_SEATS} onchange={(n) => seats(row, n)} />
              </span>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
    {#if missing.length}
      <Menu items={addItems} label="Add a local model" triggerClass="add">
        {#snippet trigger()}<Icon name="addCircle" /> Add a Model on This PC{/snippet}
      </Menu>
    {/if}
    <p class="t-caption secondary">
      New chats start with the AIs that are on, in this order: in Council mode the first leads. DreamR and Reorganize's council use this
      list too. Drag to reorder, strongest first; EditR starts from a general ranking. Seats sets how many copies of an AI take part, each
      with its own model and effort. EditR runs each AI itself, with no access to your files{setup.tools.length
        ? "."
        : ". Install Claude Code, Codex or Antigravity to add them."}
    </p>
  {/if}
  {#snippet footer()}
    <Button kind="primary" onclick={onclose}>Done</Button>
  {/snippet}
</Dialog>

{#if menu}
  {@const m = menu}
  <ContextMenu
    label={m.row.name}
    x={m.x}
    y={m.y}
    onclose={() => (menu = null)}
    items={[
      { label: "Add Another", icon: "add", disabled: m.row.seats >= MAX_SEATS, action: () => another(m.row) },
      ...(m.row.member.copy != null ? [{ label: "Remove", icon: "trash" as const, danger: true, action: () => remove(m.index) }] : []),
    ]}
  />
{/if}

<style>
  h2,
  p {
    margin: 0 0 10px;
  }
  .roster {
    list-style: none;
    margin: 0 0 8px;
    padding: 0;
    max-height: 380px;
    overflow-y: auto;
  }
  .ai {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px 4px;
    border-radius: var(--r-control);
    border-top: 2px solid transparent;
  }
  .ai.off {
    opacity: 0.55;
  }
  .ai.over {
    border-top-color: var(--primary);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .grip {
    display: inline-flex;
    color: var(--text-2);
    cursor: grab;
  }
  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .crown {
    display: inline-flex;
    color: #e6b800;
  }
  .order {
    display: inline-flex;
  }
  .order button,
  .remove {
    display: inline-flex;
    padding: 3px;
    border: none;
    background: none;
    border-radius: var(--r-control);
    color: var(--text-2);
  }
  .remove {
    color: var(--danger);
  }
  .order button:disabled {
    opacity: 0.3;
  }
  .order button:not(:disabled):hover,
  .remove:hover {
    background: var(--secondary-container);
  }
  .controls {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-left: 78px;
  }
  .seats {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  /* A mini switch, as the Mac's .mini toggle. */
  .toggle {
    position: relative;
    display: inline-flex;
  }
  .toggle input {
    position: absolute;
    inset: 0;
    opacity: 0;
    margin: 0;
    cursor: pointer;
  }
  .track {
    width: 28px;
    height: 16px;
    border-radius: 999px;
    border: 1px solid var(--control-stroke, var(--hairline));
    background: var(--surface);
    position: relative;
    transition: background var(--ease);
  }
  .thumb {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: var(--text-2);
    transition: left var(--ease);
  }
  .toggle input:checked + .track {
    background: var(--primary);
    border-color: var(--primary);
  }
  .toggle input:checked + .track .thumb {
    left: 15px;
    background: var(--on-primary);
  }
  .toggle input:focus-visible + .track {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
  :global(.trigger.add) {
    color: var(--primary);
    margin-bottom: 8px;
  }
  .loading {
    display: flex;
    justify-content: center;
    padding: 24px;
  }
</style>
