<script lang="ts">
  // Settings › AI Changes: how AI changes reach your memories, safety, and maintenance.
  import { brain } from "../../lib/brain.svelte";
  import Button from "../../components/Button.svelte";
  import Switch from "../../components/Switch.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  let { notice = $bindable() }: { notice: string } = $props();
  const cloud = $derived(brain.vault?.is_cloud_synced === true);
  const modes = [
    { value: "approval", title: "Ask me first", detail: "Changes wait in the Review Queue until you approve them." },
    { value: "direct", title: "Apply at once", detail: "Changes are saved straight away. You can still undo them from History." },
  ];
</script>

<Section header="When an AI wants to change a memory">
  <div class="stack" role="radiogroup" aria-label="AI changes">
    {#each modes as mode (mode.value)}
      <label class="radio">
        <input
          type="radio"
          name="write-mode"
          value={mode.value}
          checked={brain.mode === mode.value}
          onchange={() => void brain.setting("write_mode", mode.value)}
        />
        <span class="stack tight">
          <span>{mode.title}</span>
          <span class="t-caption secondary">{mode.detail}</span>
        </span>
      </label>
    {/each}
  </div>
</Section>

<Section header="Safety">
  <Switch
    title="Keep a history of every change"
    detail="See what changed and undo it from History. Kept in EditR's own data folder, not with your notes."
    checked={brain.config?.shadow_git_enabled ?? true}
    onchange={(value) => void brain.setting("shadow_git_enabled", String(value))}
  />
  <Switch
    title="Protect note files from other apps"
    detail={cloud
      ? "Not available for cloud folders, because the cloud service manages their files."
      : "Makes note files read-only, so other apps can't change them by accident. EditR can still edit them."}
    disabled={cloud}
    checked={brain.config?.lock_memory_files ?? false}
    onchange={(value) => void brain.setting("lock_memory_files", String(value))}
  />
</Section>

<Section header="Maintenance">
  <Labeled
    title="Tidy up older notes"
    detail="Puts loose profile facts under their categories, marks finished projects as completed, and re-files anything filed under a date (such as a journal day) into real categories, keeping each memory's date. Every change waits in the Review Queue for you."
  >
    <Button disabled={!brain.vault} onclick={async () => (notice = await brain.tidyUp())}>Tidy Up…</Button>
  </Labeled>
  <Labeled title="Check for changes made outside EditR" detail="EditR notices changes to your notes by itself while its window is open.">
    <Button onclick={() => void brain.refresh()}>Check Now</Button>
  </Labeled>
</Section>

<style>
  .radio {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .radio input {
    margin-top: 4px;
    accent-color: var(--primary);
  }
  .tight {
    gap: 2px;
  }
</style>
