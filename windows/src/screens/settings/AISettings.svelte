<script lang="ts">
  // Settings › Connected AIs: setup code for each AI app, what each AI may see, chats, and the
  // prompt for AIs on the web.
  import { brain } from "../../lib/brain.svelte";
  import { engine as runEngine, enginePath, message } from "../../lib/bridge";
  import { chats } from "../../lib/chats.svelte";
  import { local } from "../../lib/local.svelte";
  import { permissions } from "../../lib/permissions.svelte";
  import PermissionCards from "../../components/permissions/PermissionCards.svelte";
  import { setupInstructions, setupSnippet, setupClients } from "../../lib/setup";
  import { prefs } from "../../lib/prefs.svelte";
  import Button from "../../components/Button.svelte";
  import Switch from "../../components/Switch.svelte";
  import ChatStops from "./ChatStops.svelte";
  import ConnectApps from "./ConnectApps.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  let { notice = $bindable() }: { notice: string } = $props();
  $effect(() => void local.start());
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

  // Permission requests: which apps hand theirs to EditR, how long they wait, and what explains them.
  const hookApps = [
    { key: "claude", name: "Claude Code", detail: "Every permission prompt, in the terminal, desktop app and VS Code." },
    { key: "codex", name: "Codex (ChatGPT)", detail: "Approval requests. The first time, approve EditR's hook in Codex with /hooks." },
    { key: "antigravity", name: "Antigravity", detail: "Terminal commands only. Antigravity's hooks can't tell which other actions would ask." },
  ];
  const appNames: Record<string, string> = { claude: "Claude Code", codex: "Codex", antigravity: "Antigravity" };
  let hooks = $state<Record<string, boolean>>({});
  $effect(() => {
    runEngine<Record<string, boolean>>(["hooks", "status"])
      .then((h) => (hooks = h))
      .catch((e) => (notice = message(e)));
  });
  async function setHook(key: string, on: boolean) {
    try {
      hooks = await runEngine<Record<string, boolean>>(["hooks", on ? "install" : "remove", "--app", key]);
      notice = on ? `${appNames[key]} will ask in EditR from its next session.` : `${appNames[key]} asks you itself again from its next session.`;
    } catch (e) {
      notice = message(e);
    }
  }
  const installed = $derived(
    (chats.setup?.tools ?? []).map((t) => ({ claude: "Claude Code", codex: "Codex", gemini: "Antigravity" })[t] ?? t),
  );

  async function copy(text: string, status: string) {
    await brain.copy(text);
    notice = status;
  }
</script>

<ConnectApps />

<Section header="Setup codes" footer="For any other AI app, copy its setup code. Connected AIs read and suggest changes to your memories through EditR, following the rules you set here and in AI Changes.">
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

<ChatStops />

<Section
  header="Questions from apps"
  footer="Apps connected to EditR, such as Spectralyzer, can list Claude, Codex and the models on this PC, and ask one a question. Gemini isn't offered, because nothing can keep it away from your files. You see each app's first question before it is sent. The AI answers once, with no tools, files, memories or web search, and EditR keeps the question and answer only in memory, for ten minutes."
>
  <Switch
    title="Let connected apps ask your AIs"
    detail="Answers use your plan with that AI, and the question goes to its provider unless the AI runs on this PC."
    checked={prefs.values.asksFromApps}
    onchange={(value) => prefs.set("asksFromApps", value)}
  />
  {#each prefs.values.askAllowedApps as app (app)}
    <Labeled title={app} detail="Always allowed">
      <Button
        title="Ask me again before {app} asks an AI"
        onclick={() => prefs.set("askAllowedApps", prefs.values.askAllowedApps.filter((a) => a !== app))}>Remove</Button
      >
    </Labeled>
  {/each}
</Section>

<Section
  header="Permission requests"
  footer="When an AI app wants to run a command or change a file and would normally ask you, it asks in EditR instead: Allow, Deny or Dismiss. Dismiss puts a request aside as a red badge beside that AI in chats and Set Up AIs, where you can still answer it. If EditR is closed or you don't answer in time, the app asks you itself. Turning an app on adds EditR to that app's hooks settings and keeps a copy of the file as it was; turning it off removes only EditR's entry. Start a new session in the app for the change to take effect."
>
  <PermissionCards compact />
  {#if permissions.issue}<p class="t-callout issue">{permissions.issue}</p>{/if}
  {#each hookApps as app (app.key)}
    <Switch title={app.name} detail={app.detail} checked={hooks[app.key] ?? false} onchange={(on) => void setHook(app.key, on)} />
  {/each}
  <Labeled title="Wait for my answer">
    <select
      class="field"
      aria-label="Wait for my answer"
      value={String(brain.config?.permission_wait ?? 60)}
      onchange={(e) => void brain.setting("permission_wait", e.currentTarget.value)}
    >
      <option value="30">30 seconds</option>
      <option value="60">1 minute</option>
      <option value="120">2 minutes</option>
      <option value="300">5 minutes</option>
    </select>
  </Labeled>
  <Labeled
    title="Explain requests with"
    detail={(brain.config?.explainer ?? "apple") === "apple" && !local.ready
      ? `Download ${local.name} in Settings › On-Device AI. Until then your AI apps explain requests.`
      : undefined}
  >
    <select
      class="field"
      aria-label="Explain requests with"
      value={brain.config?.explainer ?? "apple"}
      onchange={(e) => void brain.setting("explainer", e.currentTarget.value)}
    >
      <option value="apple">EditR's AI on this PC ({local.name})</option>
      <option value="apps">{installed.length ? `Your AI apps: ${installed.join(", ")}` : "Your AI apps (none found)"}</option>
      <option value="wavr">An AI in the chat</option>
    </select>
  </Labeled>
  <Switch
    title="Explain every request automatically"
    detail="Each request arrives with a plain-words explanation, so you don't need to press Explain. With an AI app or an AI in the chat as the explainer, each explanation uses a little of that AI's usage."
    checked={prefs.values.explainAutomatically}
    onchange={(value) => prefs.set("explainAutomatically", value)}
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
  .issue {
    margin: 0;
    color: var(--danger);
  }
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
