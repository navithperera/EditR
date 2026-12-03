<script lang="ts">
  // Settings › Connected AIs: setup code for each AI app, what each AI may see, chats, and the
  // prompt for AIs on the web.
  import { brain } from "../../lib/brain.svelte";
  import { enginePath } from "../../lib/bridge";
  import { setupInstructions, setupSnippet, setupClients } from "../../lib/setup";
  import { prefs } from "../../lib/prefs.svelte";
  import Button from "../../components/Button.svelte";
  import Switch from "../../components/Switch.svelte";
  import Labeled from "./Labeled.svelte";
  import Later from "./Later.svelte";
  import Section from "./Section.svelte";

  let { notice = $bindable() }: { notice: string } = $props();
  let client = $state(setupClients[0]);
  let engine = $state("");
  $effect(() => {
    enginePath().then((path) => (engine = path));
  });
  const snippet = $derived(setupSnippet(client, engine));

  const levels = [
    { value: "normal", label: "Everyday memories" },
    { value: "personal", label: "Everyday and personal" },
    { value: "private", label: "Everything, including private" },
  ];
  const details = [
    { value: "brief", label: "Brief: statements only" },
    { value: "standard", label: "Standard: notes as saved" },
    { value: "full", label: "Full: notes and their sources" },
  ];
  const clients = $derived(
    [...new Set([...Object.keys(brain.config?.clients ?? {}), ...Object.keys(brain.config?.detail ?? {})])].sort(),
  );
  const rows = $derived([
    { title: "New AIs", key: "default", access: brain.config?.default_access, detail: brain.config?.default_detail },
    ...clients.map((c) => ({ title: c, key: c, access: brain.config?.clients?.[c], detail: brain.config?.detail?.[c] })),
  ]);

  async function copy(text: string, status: string) {
    await brain.copy(text);
    notice = status;
  }
</script>

<Section header="Connect an AI app" footer="Connected AIs read and suggest changes to your memories through EditR, following the rules you set here and in AI Changes.">
  <Labeled title="AI app">
    <select class="field" aria-label="AI app" bind:value={client}>
      {#each setupClients as c (c)}<option value={c}>{c}</option>{/each}
    </select>
  </Labeled>
  <p class="t-callout">{setupInstructions(client)}</p>
  <pre class="field snippet mono selectable">{snippet}</pre>
  <div>
    <Button icon="copy" disabled={!engine} onclick={() => copy(snippet, `Setup code copied. Paste it into ${client}'s settings, then restart ${client}.`)}
      >Copy Setup Code</Button
    >
  </div>
</Section>

<Section
  header="Each AI"
  footer={"Can see: mark a memory personal or private by adding the word to its source, as in (chatgpt · personal), or set Sensitivity on a whole note. AIs name themselves, so this keeps well-behaved AIs away from private memories; it does not lock out other apps on your PC.\n\nDetail: how much an AI is given when it reads a note. Brief uses the fewest tokens; Full adds the passage each memory came from and uses the most. Notes are always saved in full, so nothing is lost whichever you choose."}
>
  {#each rows as row (row.key)}
    <div class="client">
      <strong class="name">{row.title}</strong>
      <Labeled title="Can see">
        <select
          class="field"
          aria-label="What {row.title} can see"
          value={row.access ?? "normal"}
          onchange={(e) => void brain.change(["access", "set", "--client", row.key, "--level", e.currentTarget.value])}
        >
          {#each levels as l (l.value)}<option value={l.value}>{l.label}</option>{/each}
        </select>
      </Labeled>
      <Labeled title="Detail">
        <select
          class="field"
          aria-label="How much detail {row.title} gets"
          value={row.detail ?? "standard"}
          onchange={(e) => void brain.change(["detail", "set", "--client", row.key, "--level", e.currentTarget.value])}
        >
          {#each details as d (d.value)}<option value={d.value}>{d.label}</option>{/each}
        </select>
      </Labeled>
    </div>
  {/each}
</Section>

<Section header="Chats">
  <Switch
    title="Web search on for new AIs"
    detail="Claude Code, Codex and Gemini that EditR runs can search the web and link their sources, unless you turn it off for one of them. Your searches go to that AI's provider."
    checked={prefs.values.aiWebSearchDefault}
    onchange={(value) => prefs.set("aiWebSearchDefault", value)}
  />
  <Switch
    title="Start new chats on air"
    detail="On air, AI chats you already have can join a chat with its invite. Off, a new chat has only you and the AIs EditR runs until you turn On Air on beside it."
    checked={prefs.values.chatsStartOnAir}
    onchange={(value) => prefs.set("chatsStartOnAir", value)}
  />
</Section>

<Section header="Permission requests">
  <Later
    title="Comes in phase 5"
    detail="Answering Claude Code, Codex and Antigravity's permission requests from EditR arrives with the AIs EditR runs, in phase 5."
  />
</Section>

<Section>
  <Labeled
    title="AIs on the web"
    detail="For chat websites that can't connect: copy a prompt that asks the AI to share what it knows about you, then paste its reply into Add Memories."
  >
    <Button onclick={() => copy(brain.prompt, "Prompt copied. Paste it into a chat with the AI.")}>Copy Prompt</Button>
  </Labeled>
</Section>

<style>
  select {
    width: 260px;
  }
  .snippet {
    margin: 0;
    padding: 8px;
    font-size: 12px;
    white-space: pre-wrap;
    word-break: break-all;
  }
  .client {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .client + .client {
    padding-top: 10px;
    border-top: 1px solid var(--hairline);
  }
  .name {
    font-weight: 500;
  }
</style>
