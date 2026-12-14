<script lang="ts">
  // Another computer's window, the counterpart of the Mac's Other Mac window: its title bar and
  // that computer's memories, read live and never written here. One per linked computer.
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { brain } from "./lib/brain.svelte";
  import { companion } from "./lib/bridge";
  import { devices } from "./lib/devices.svelte";
  import { look } from "./lib/look.svelte";
  import { prefs } from "./lib/prefs.svelte";
  import TitleBar from "./components/TitleBar.svelte";
  import OtherComputer from "./screens/OtherComputer.svelte";

  let { id }: { id: string } = $props();
  let ready = $state(false);

  look.apply(true);

  $effect(() => {
    (async () => {
      await prefs.load();
      await look.start();
      // This window reads the vault only for Add and Replace; the main window keeps the phones
      // in step and watches the folder.
      brain.menuAtlas = true;
      await brain.start();
      ready = true;
    })();
    // Closing the window stops sharing this computer's memories with AIs, as leaving the screen
    // did when it filled the main window.
    const off = getCurrentWindow().onCloseRequested(() => companion.linkShare(null, id).catch(() => {}));
    return () => void off.then((f) => f());
  });

  const name = $derived(devices.status?.links.links.find((l) => l.id === id)?.name ?? "Other computer");
</script>

<div class="window">
  <TitleBar title="{name}'s memories" />
  {#if ready}<OtherComputer {id} />{/if}
</div>

<style>
  .window {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--canvas);
  }
</style>
