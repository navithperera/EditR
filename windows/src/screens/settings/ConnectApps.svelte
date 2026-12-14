<script lang="ts">
  // Settings › Connected AIs › Connect an AI app: every app EditR can connect by itself, with the
  // same buttons as the setup sheet, as the Mac's AIConnectionsSection (0.6.8).
  import { apps, connections } from "../../lib/connections.svelte";
  import Button from "../../components/Button.svelte";
  import ConnectionRow from "../../components/connect/ConnectionRow.svelte";
  import Section from "./Section.svelte";

  $effect(() => void connections.refresh());
</script>

<Section
  header="Connect an AI app"
  footer="Connect adds EditR to the app's own settings and keeps a copy of the file as it was, ending in .before-editr. Disconnect removes only EditR. If EditR moves, come back here and press Reconnect. For other apps, copy a setup code below."
>
  {#each apps as app (app.key)}<ConnectionRow {app} />{/each}
  <div class="again"><Button kind="subtle" icon="reload" onclick={() => void connections.refresh()}>Check Again</Button></div>
</Section>

<style>
  .again {
    padding: 4px 12px 8px;
  }
</style>
