<script lang="ts">
  // The window's title bar, drawn by EditR so the place switch can sit at its centre: the app
  // icon and name on the left, the toolbar and Windows' caption buttons on the right. Drag it to
  // move the window; double-click it to maximize.
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { Snippet } from "svelte";
  import logo from "../../src-tauri/icons/32x32.png";

  let { title, centre, tools }: { title: string; centre?: Snippet; tools?: Snippet } = $props();

  const win = getCurrentWindow();
  let maximized = $state(false);
  $effect(() => {
    const update = () => void win.isMaximized().then((value) => (maximized = value));
    update();
    const off = win.onResized(update);
    return () => void off.then((f) => f());
  });
</script>

<header class="titlebar" data-tauri-drag-region>
  <div class="identity" data-tauri-drag-region>
    <img src={logo} alt="" width="16" height="16" />
    <span class="title" data-tauri-drag-region>{title}</span>
  </div>
  <div class="centre" data-tauri-drag-region>{@render centre?.()}</div>
  <div class="tools" data-tauri-drag-region>{@render tools?.()}</div>
  <div class="caption" role="group" aria-label="Window" data-tauri-drag-region>
    <button type="button" aria-label="Minimize" title="Minimize" onclick={() => win.minimize()}>&#xE921;</button>
    <button type="button" aria-label={maximized ? "Restore" : "Maximize"} title={maximized ? "Restore" : "Maximize"} onclick={() => win.toggleMaximize()}
      >{@html maximized ? "&#xE923;" : "&#xE922;"}</button
    >
    <button type="button" class="close" aria-label="Close" title="Close" onclick={() => win.close()}>&#xE8BB;</button>
  </div>
</header>

<style>
  .titlebar {
    display: grid;
    grid-template-columns: 1fr auto 1fr auto;
    align-items: center;
    height: 48px;
    flex: none;
    padding-left: 16px;
  }
  .identity {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .identity img {
    border-radius: 3px;
  }
  .title {
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .centre {
    display: flex;
    justify-content: center;
  }
  .tools {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 2px;
    padding-right: 8px;
  }
  .caption {
    display: flex;
    align-self: start;
  }
  .caption button {
    width: 46px;
    height: 32px;
    border: none;
    background: transparent;
    font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets";
    font-size: 10px;
    color: var(--text);
    transition: background 83ms linear;
  }
  .caption button:hover {
    background: var(--secondary-container);
  }
  .caption button:active {
    background: color-mix(in srgb, var(--text) 5%, transparent);
    color: var(--text-2);
  }
  .caption .close:hover {
    background: #c42b1c;
    color: #fff;
  }
  .caption .close:active {
    background: #c42b1ce6;
    color: #ffffffb3;
  }
</style>
