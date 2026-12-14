<script lang="ts">
  // The chat's AIs beside it, as the Mac's ChatMembers: who's in the chat (with each AI EditR
  // runs' model, effort and web search), how many of each AI to run, the invite for AI chats the
  // owner already has, who was removed, and Set Up AIs.
  import Button from "../../components/Button.svelte";
  import { studio } from "../../lib/studio.svelte";
  import { onMount } from "svelte";
  import { ago } from "../../lib/chat";
  import { chats, modelLabel, modelMenu, type ChatView, type Members, type Person } from "../../lib/chats.svelte";
  import ContextMenu from "../../components/ContextMenu.svelte";
  import Icon from "../../components/Icon.svelte";
  import Menu, { type MenuItem } from "../../components/Menu.svelte";
  import Switch from "../../components/Switch.svelte";
  import Avatar from "../../components/chat/Avatar.svelte";
  import CountControl from "../../components/chat/CountControl.svelte";
  import SeatControls from "../../components/chat/SeatControls.svelte";
  import SetUpAIs from "../../components/chat/SetUpAIs.svelte";
  import PermissionBadge from "../../components/permissions/PermissionBadge.svelte";

  let { view }: { view: ChatView } = $props();
  const m = $derived(view.members);
  const id = $derived(view.chat.id);

  async function refreshModels() {
    await studio.refresh();
    await chats.refresh();
  }
  onMount(() => { void refreshModels(); });
  async function changeSeat(action: string, params: Record<string, unknown>) {
    await act(action, params);
    await studio.refresh();
  }
  const stateOf = (key: string) => key.startsWith("lmstudio:") ? studio.status(key.slice(9)) : "";
  let settingUp = $state(false);
  let copied = $state(false);
  let menu = $state<{ x: number; y: number; who: Person } | null>(null);
  // "posted 2 min ago" keeps counting between changes, as the Mac's 5-second timeline does.
  let fetched = $state(Date.now());
  let now = $state(Date.now());
  $effect(() => {
    void view;
    fetched = now = Date.now();
  });
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 5000);
    return () => clearInterval(timer);
  });
  // A new invite code needs copying again.
  $effect(() => {
    void view.code;
    copied = false;
  });

  const act = <T = unknown,>(action: string, params: Record<string, unknown> = {}) => chats.act<T>(action, params, id);
  const messages = (n: number) => (n > 0 ? ` · ${n} message${n === 1 ? "" : "s"}` : "");
  function status(who: Person): string {
    if (who.typing) return "writing…";
    if (who.onDevice) return (stateOf(who.member?.kind ?? "") || "On this PC") + messages(who.posts);
    if (who.hosted) return "Run by EditR" + messages(who.posts);
    if (who.listening) return "Invited · listening";
    const since = Math.floor((now - fetched) / 1000);
    const when = who.posted != null ? `posted ${ago(who.posted + since)}` : who.read != null ? `read ${ago(who.read + since)}` : "";
    return "Invited" + (when ? ` · ${when}` : "") + messages(who.posts);
  }

  // The model picked beside each AI; until the owner picks one, the one Set Up AIs starts it on.
  let picked = $state<Record<string, string>>({});
  type Kind = Members["kinds"][number];
  const pick = (kind: Kind) => {
    const slug = picked[kind.key];
    return kind.models?.find((model) => model.slug === slug) ?? kind.models?.find((model) => model.slug === kind.model) ?? kind.models?.[0];
  };
  const modelItems = (kind: Kind): MenuItem[] =>
    modelMenu<NonNullable<Kind["models"]>[number], MenuItem>(
      kind.models ?? [],
      (model) => ({
        label: model.count ? `${modelLabel(model)} (${model.count})` : modelLabel(model),
        checked: model.slug === pick(kind)?.slug,
        action: () => (picked[kind.key] = model.slug),
      }),
      (label) => ({ label, disabled: true, action: () => {} }),
      "separator",
    );

  async function copyInvite() {
    const invite = await act<string>("invite");
    if (!invite) return;
    await navigator.clipboard.writeText(invite);
    copied = true;
  }
</script>

{#snippet row(name: string, line: string, onDevice: boolean, removable: boolean, leads: boolean, invited = false)}
  <div class="person">
    <Avatar {name} {onDevice} size={28} />
    <span class="who">
      <span class="name-line">
        <span class="t-headline name">{name}</span>
        {#if leads}<span class="crown" title="{name} leads the council"><Icon name="crown" size={14} /></span>{/if}
        {#if invited}<PermissionBadge {name} />{/if}
      </span>
      <span class="t-caption secondary status">{line}</span>
    </span>
    {#if removable}
      <button type="button" class="icon-button" aria-label="Remove {name}" title="Remove {name} from the chat" onclick={() => void act("remove", { name })}
        ><Icon name="subtractCircle" /></button
      >
    {/if}
  </div>
{/snippet}

<div class="members scroll" aria-label="The chat's AIs">
  <section>
    <h2 class="eyebrow">In the chat</h2>
    {@render row("You", "Owner", false, false, false)}
    {#if !m.people.length}
      <p class="t-caption secondary">No AIs yet. Add some below, or invite AI chats you already have.</p>
    {/if}
    {#each m.people as who (who.name)}
      <div
        class="participant"
        role="group"
        aria-label={who.name}
        oncontextmenu={(e) => {
          e.preventDefault();
          menu = { x: e.clientX, y: e.clientY, who };
        }}
      >
        {@render row(who.name, status(who), who.onDevice, true, who.leads, !who.onDevice && !who.hosted)}
        {#if who.member}
          {@const member = who.member}
          <div class="controls">
            <SeatControls
              name={who.name}
              model={member.model}
              models={member.models}
              onmodel={(model) => void changeSeat("member", { name: who.name, model })}
              effort={member.effort}
              efforts={member.efforts}
              oneffort={member.efforts ? (effort) => void act("member", { name: who.name, effort }) : undefined}
              search={member.search}
              onsearch={member.search !== undefined ? (search) => void act("member", { name: who.name, search }) : undefined}
            />
          </div>
        {/if}
      </div>
    {/each}
  </section>

  <section>
    <h2 class="eyebrow">Add AIs EditR runs</h2>
    {#each m.kinds as kind (kind.key)}
      {@const model = pick(kind)}
      {#if model && (kind.models?.length ?? 0) > 1}
        <div class="kind" title="How many {kind.title} {model.name} AIs are in this chat. Choose a model, then add or remove AIs on it.">
          <Avatar name={kind.title} onDevice={kind.onDevice} size={22} />
          <span class="kind-title">{kind.title}</span>
          <Menu items={modelItems(kind)} label="{kind.title} model" title="Which {kind.title} model to add or remove" triggerClass="model">
            {#snippet trigger()}{model.name}<Icon name="chevronDown" size={10} />{/snippet}
          </Menu>
          <CountControl
            title="{kind.title} {model.name}"
            value={model.count}
            min={0}
            max={m.maxSeats - (kind.count - model.count)}
            onchange={(count) => void act("count", { kind: kind.key, model: model.slug, count })}
          />
        </div>
      {:else}
        <div class="kind" title="How many {kind.title} AIs are in this chat. New ones copy the newest one's model and settings.">
          <Avatar name={kind.title} onDevice={kind.onDevice} size={22} />
          <span class="kind-title">{kind.title}
            {#if stateOf(kind.key)}<small class="secondary">{stateOf(kind.key)}</small>{/if}
          </span>
          <CountControl title={kind.title} value={kind.count} min={0}
            max={["Offline", "Missing", "Checking…"].includes(stateOf(kind.key)) ? kind.count : m.maxSeats}
            onchange={(count) => void changeSeat("count", { kind: kind.key, count })} />
        </div>
      {/if}
    {/each}
    <Button kind="link" onclick={refreshModels}>Refresh Local Models</Button>
    {#if !m.lmStudio}
      <p class="t-caption secondary">Download Phi-4-mini in Settings › On-Device AI, or start LM Studio's local server or Ollama, to add models on this PC too.</p>
    {/if}
  </section>

  <section>
    <h2 class="eyebrow">Invite AI chats</h2>
    <Switch title="On Air" checked={m.onAir} onchange={(on) => void act("onair", { on })} />
    <button type="button" class="link" title="Copy the invite. The chat goes on air if it isn't." onclick={copyInvite}>
      <Icon name={copied ? "check" : "personAdd"} />
      {copied ? "Invite Copied" : "Copy Invite"}
    </button>
    <p class="t-caption secondary">
      {m.onAir
        ? "Paste the invite into an AI chat you already have, such as Claude, ChatGPT or Codex. It joins and works with the AIs here; remove it at any time."
        : "Off air: only you and the AIs EditR runs are here. Go on air to let AI chats you already have join."}
    </p>
  </section>

  {#if m.removed.length}
    <section>
      <h2 class="eyebrow">Removed</h2>
      {#each m.removed as name (name)}
        <div class="removed">
          <span class="secondary">{name}</span>
          <button type="button" class="link" onclick={() => void act("allow", { name })}><Icon name="approve" /> Allow</button>
        </div>
      {/each}
    </section>
  {/if}

  <section>
    <button type="button" class="link" onclick={() => (settingUp = true)}><Icon name="options" /> Set Up AIs…</button>
    <p class="t-caption secondary">
      {view.council.on
        ? "In Council mode the AIs EditR runs here answer as one. The first leads; right-click another to make it lead. "
        : ""}Set Up AIs sets the model and effort new AIs start with, and the AIs DreamR and Reorganize use.
    </p>
  </section>
</div>

{#if menu}
  {@const who = menu.who}
  <ContextMenu
    label={who.name}
    x={menu.x}
    y={menu.y}
    onclose={() => (menu = null)}
    items={[
      ...(who.member ? [{ label: "Lead the Council", icon: "crown" as const, disabled: who.leads, action: () => void act("lead", { name: who.name }) }] : []),
      { label: "Remove", icon: "subtractCircle", danger: true, action: () => void act("remove", { name: who.name }) },
    ]}
  />
{/if}

{#if settingUp}
  <SetUpAIs onclose={() => (settingUp = false)} />
{/if}

<style>
  .members {
    height: 100%;
    overflow-y: auto;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h2,
  p {
    margin: 0;
  }
  .person {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .who {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name-line {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .name,
  .status {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .crown {
    display: inline-flex;
    color: #e6b800;
  }
  .participant {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .controls {
    padding-left: 38px;
  }
  .kind {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .kind-title small { display: block; }
  .kind-title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .icon-button {
    display: inline-flex;
    padding: 3px;
    border: none;
    background: none;
    border-radius: var(--r-control);
    color: var(--text-2);
  }
  .icon-button:hover {
    background: var(--secondary-container);
    color: var(--danger);
  }
  .kind :global(.trigger.model) {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 6px;
    border: none;
    background: none;
    border-radius: var(--r-control);
    font-size: 12px;
    color: var(--text);
  }
  .kind :global(.trigger.model:hover) {
    background: var(--secondary-container);
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    align-self: flex-start;
    padding: 2px 4px;
    margin-left: -4px;
    border: none;
    background: none;
    border-radius: var(--r-control);
    color: var(--primary);
  }
  .link:hover {
    background: var(--secondary-container);
  }
  .removed {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
</style>
