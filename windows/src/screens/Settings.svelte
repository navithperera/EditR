<script lang="ts">
  // Every setting in one place, each with a plain explanation, as the Mac's Settings window. On
  // Windows it opens inside the main window, over the current place.
  import { brain } from "../lib/brain.svelte";
  import type { IconName } from "../lib/icons";
  import { prefs } from "../lib/prefs.svelte";
  import Button from "../components/Button.svelte";
  import Icon from "../components/Icon.svelte";
  import AISettings from "./settings/AISettings.svelte";
  import AtlasSettings from "./settings/AtlasSettings.svelte";
  import ChangeSettings from "./settings/ChangeSettings.svelte";
  import CheckUpSettings from "./settings/CheckUpSettings.svelte";
  import DevicesSettings from "./settings/DevicesSettings.svelte";
  import EditorSettings from "./settings/EditorSettings.svelte";
  import FolderSettings from "./settings/FolderSettings.svelte";
  import GeneralSettings from "./settings/GeneralSettings.svelte";
  import HistorySettings from "./settings/HistorySettings.svelte";
  import UsageSettings from "./settings/UsageSettings.svelte";
  import DreamSettings from "./settings/DreamSettings.svelte";
  import LocalAISettings from "./settings/LocalAISettings.svelte";
  import SearchSettings from "./settings/SearchSettings.svelte";

  const panes: { id: string; title: string; icon: IconName }[] = [
    { id: "general", title: "General", icon: "settings" },
    { id: "editor", title: "Editor", icon: "pen" },
    { id: "folder", title: "Memory Folder", icon: "folderOpen" },
    { id: "changes", title: "AI Changes", icon: "shield" },
    { id: "search", title: "Search", icon: "search" },
    { id: "atlas", title: "Atlas", icon: "globe" },
    { id: "checkUp", title: "Check Up", icon: "stethoscope" },
    { id: "ais", title: "Connected AIs", icon: "connected" },
    { id: "history", title: "History", icon: "clock" },
    { id: "usage", title: "Usage", icon: "gauge" },
    { id: "local", title: "On-Device AI", icon: "cpu" },
    { id: "models", title: "Models", icon: "brain" },
    { id: "computer", title: "Computer Use", icon: "laptop" },
    { id: "voice", title: "Voice", icon: "mic" },
    { id: "phones", title: "Devices", icon: "devices" },
    { id: "dreamr", title: "DreamR", icon: "moon" },
  ];
  const pane = $derived(panes.find((p) => p.id === prefs.values.settingsPane) ?? panes[0]);
  let notice = $state("");

  $effect(() => {
    void pane.id;
    notice = "";
  });
  $effect(() => void brain.refresh());

  function key(event: KeyboardEvent) {
    if (event.key === "Escape" && !brain.sheet && !document.querySelector("[role=dialog], [role=menu]")) brain.settingsOpen = false;
  }
</script>

<svelte:window onkeydown={key} />

<div class="settings">
  <nav class="scroll" aria-label="Settings">
    <div class="back">
      <Button kind="subtle" icon="back" title="Back to EditR (Esc)" onclick={() => (brain.settingsOpen = false)}>Settings</Button>
    </div>
    {#each panes as p (p.id)}
      {#if p.id === "general" || p.id === "ais"}
        <div class="eyebrow group">{p.id === "general" ? "Workspace" : "AIs and devices"}</div>
      {/if}
      <button
        type="button"
        class="pane"
        class:selected={p.id === pane.id}
        aria-current={p.id === pane.id ? "page" : undefined}
        onclick={() => prefs.set("settingsPane", p.id)}
      >
        <Icon name={p.icon} />
        {p.title}
      </button>
    {/each}
  </nav>
  <main class="scroll">
    <div class="content">
      <h1 class="t-title">{pane.title}</h1>
      {#if pane.id === "general"}
        <GeneralSettings />
      {:else if pane.id === "editor"}
        <EditorSettings />
      {:else if pane.id === "folder"}
        <FolderSettings bind:notice />
      {:else if pane.id === "changes"}
        <ChangeSettings bind:notice />
      {:else if pane.id === "search"}
        <SearchSettings />
      {:else if pane.id === "checkUp"}
        <CheckUpSettings />
      {:else if pane.id === "ais"}
        <AISettings bind:notice />
      {:else if pane.id === "usage"}
        <UsageSettings />
      {:else if pane.id === "history"}
        <HistorySettings />
      {:else if pane.id === "local"}
        <LocalAISettings />
      {:else if pane.id === "models"}
        {#await import("./settings/ModelsSettings.svelte")}
          <p role="status">Opening Models…</p>
        {:then models}
          <models.default />
        {:catch}
          <p role="alert">Couldn’t open Models. Reopen Settings to try again.</p>
        {/await}
      {:else if pane.id === "computer"}
        {#await import("./settings/ComputerSettings.svelte")}
          <p role="status">Opening Computer Use…</p>
        {:then computer}
          <computer.default />
        {:catch}
          <p role="alert">Couldn’t open Computer Use. Reopen Settings to try again.</p>
        {/await}
      {:else if pane.id === "voice"}
        {#await import("./settings/VoiceSettings.svelte") then voice}
          <voice.default />
        {/await}
      {:else if pane.id === "phones"}
        <DevicesSettings />
      {:else if pane.id === "dreamr"}
        <DreamSettings />
      {:else}
        <AtlasSettings />
      {/if}
    </div>
    {#if notice}
      <p class="notice row t-callout secondary selectable"><Icon name="info" size={14} />{notice}</p>
    {/if}
  </main>
</div>

<style>
  .settings {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  nav {
    flex: none;
    width: 190px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 0 6px 8px;
  }
  :global([data-style="retro"]) nav,
  :global([data-style="folio"]) nav,
  :global([data-style="bloom"]) nav {
    background: var(--surface);
  }
  .group {
    padding: 12px 10px 4px;
  }
  .back {
    padding: 0 2px 8px;
  }
  .pane {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 36px;
    padding: 0 10px;
    border: none;
    background: none;
    border-radius: var(--r-control);
    text-align: left;
  }
  .pane:hover,
  .pane.selected {
    background: var(--secondary-container);
  }
  :global([data-style="native"]) .pane.selected::before {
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
  :global([data-style="bloom"]) .pane {
    border-radius: 999px;
  }
  :global([data-style="bloom"]) .pane.selected {
    background: var(--primary-container);
    color: var(--on-primary-container);
  }
  main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--canvas);
  }
  :global([data-style="native"]) main {
    background: var(--surface);
    border-top: 1px solid var(--hairline);
    border-left: 1px solid var(--hairline);
    border-top-left-radius: 8px;
  }
  .content {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 720px;
    padding: 24px 28px;
  }
  .notice {
    margin: 0;
    padding: 0 28px 14px;
  }
  :global([data-style="retro"]) .pane.selected {
    background: var(--primary-container);
    color: var(--on-primary-container);
    box-shadow: inset 0 0 0 1px var(--primary);
  }
</style>
