<script module lang="ts">
  /** The last request, as the Mac's `brain.memoryAsk`: who was asked, and the post that asked. */
  let asked = $state<{ post: number; names: string[] } | null>(null);
</script>

<script lang="ts">
  // Share Memories › Ask connected AIs, as the Mac's AskForMemories: AIs invited into a chat
  // compare what they know about you with the whole Memory Atlas and send what's new or changed.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { brain } from "../lib/brain.svelte";
  import { message } from "../lib/bridge";
  import { ago, sameAI } from "../lib/chat";
  import Avatar from "../components/chat/Avatar.svelte";
  import Button from "../components/Button.svelte";
  import Icon from "../components/Icon.svelte";

  type Person = { name: string; listening: boolean; read: number | null; posted: number | null; lastPost: number };
  type View = { chat: string; live: boolean; onAir: boolean; stayTuned: boolean; people: Person[] };

  let view = $state<View | null>(null);
  let unchosen = $state(new Set<string>());
  let focus = $state("");

  async function refresh() {
    try {
      view = await invoke<View>("memory_ask_view");
    } catch (error) {
      brain.error = message(error);
    }
  }
  $effect(() => {
    void refresh();
    const off = listen("chat-changed", () => void refresh());
    return () => void off.then((stop) => stop());
  });

  const selected = $derived((view?.people ?? []).map((p) => p.name).filter((n) => !unchosen.has(n)));

  function choose(name: string, on: boolean) {
    const next = new Set(unchosen);
    if (on) next.delete(name);
    else next.add(name);
    unchosen = next;
  }
  function seen(p: Person) {
    if (p.listening) return "listening";
    const times = [p.read, p.posted].filter((t): t is number => t !== null);
    return times.length ? `last seen ${ago(Math.min(...times))}` : "";
  }
  async function act(action: string, params: Record<string, unknown> = {}) {
    if (!view) return;
    try {
      return await invoke<unknown>("chat_action", { id: view.chat, action, params });
    } catch (error) {
      brain.error = message(error);
    } finally {
      void refresh();
    }
  }
  async function copyInvitation() {
    const invite = await act("invite");
    if (typeof invite !== "string") return;
    await brain.copy(invite);
    brain.status = "Invitation copied. Paste it into an AI app connected to EditR.";
  }
  async function ask() {
    const names = selected;
    try {
      const post = await invoke<number>("memory_ask", { names, focus });
      asked = { post, names };
      const list = new Intl.ListFormat(undefined, { type: "conjunction" }).format(names);
      brain.status =
        `Asked ${list} in WavR. ` +
        (view?.stayTuned ? "AIs that are listening start right away." : "Each AI sees it the next time it reads the room.");
    } catch (error) {
      brain.error = message(error);
    }
  }
  function waiting(name: string) {
    return brain.proposals.filter((p) => sameAI(p.source_ai, name)).length;
  }
</script>

<p class="t-callout">
  Ask the AIs connected to EditR to compare what they know about you with your whole Memory Atlas. They add what's missing and correct
  what's out of date, using EditR's tools.
</p>
{#if view && !view.onAir}
  <div class="stack gap">
    <span class="row"><Icon name="offAir" />WavR is off. AIs join a WavR room to receive the request.</span>
    <div><Button icon="onAir" onclick={() => void act("onair", { on: true })}>Go on Air</Button></div>
  </div>
{:else if view && !view.people.length}
  <div class="stack gap">
    <span class="row"
      ><Icon name="person" />No AIs are in the room yet. Paste the invitation into Claude, ChatGPT or another AI app connected to EditR, then
      come back here.</span
    >
    <div><Button icon="copy" onclick={() => void copyInvitation()}>Copy Invitation</Button></div>
  </div>
{:else if view}
  <div class="card list scroll">
    {#each view.people as p (p.name)}
      {@const n = waiting(p.name)}
      {@const replied = !!asked && p.lastPost > asked.post}
      <div class="row person">
        <input type="checkbox" aria-label="Ask {p.name}" checked={!unchosen.has(p.name)} onchange={(e) => choose(p.name, e.currentTarget.checked)} />
        <Avatar name={p.name} size={22} />
        <strong>{p.name}</strong>
        <span class="t-caption secondary">{seen(p)}</span>
        <span class="spacer"></span>
        {#if asked?.names.includes(p.name)}
          {#if n > 0}
            <Button
              kind="link"
              title="Open the Review Queue"
              onclick={() => {
                brain.sheet = null;
                brain.go("review");
              }}>{n} to review</Button
            >
          {/if}
          <span class="row t-caption" class:replied class:secondary={!replied}>
            <Icon name={replied ? "doneFill" : "clock"} size={14} />{replied ? "Replied" : "Asked"}
          </span>
        {/if}
      </div>
    {/each}
  </div>
  <input class="field" placeholder="Focus on (optional), for example: my work and current projects" aria-label="Focus on" bind:value={focus} />
  <div class="row">
    <span class="t-caption secondary">
      {brain.mode === "direct"
        ? "Changes are saved as they arrive, and History keeps earlier versions."
        : "Changes wait in the Review Queue for you to approve."}
    </span>
    <span class="spacer"></span>
    <Button kind="primary" icon="send" disabled={!selected.length} title="Post the request in the WavR room for the AIs you ticked" onclick={() => void ask()}
      >Ask {selected.length} {selected.length === 1 ? "AI" : "AIs"}</Button
    >
  </div>
{/if}

<style>
  p {
    margin: 0;
  }
  .gap {
    gap: 8px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px;
    max-height: 200px;
  }
  .person {
    gap: 8px;
  }
  .person input {
    accent-color: var(--primary);
  }
  .replied {
    color: var(--positive);
  }
</style>
