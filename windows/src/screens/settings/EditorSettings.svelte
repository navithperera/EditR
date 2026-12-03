<script lang="ts">
  // Settings › Editor: how notes open, and the editor's font and size.
  import { prefs } from "../../lib/prefs.svelte";
  import Labeled from "./Labeled.svelte";
  import Section from "./Section.svelte";

  const size = $derived(prefs.values.editorSize);
  const step = (by: number) => prefs.set("editorSize", Math.min(30, Math.max(10, size + by)));
</script>

<Section footer="Notes are plain Markdown files, so any text editor can open them too.">
  <Labeled title="Open notes in" detail="Preview shows the note as formatted text; Edit shows the Markdown you type.">
    <select class="field" aria-label="Open notes in" value={prefs.values.editorMode} onchange={(e) => prefs.set("editorMode", e.currentTarget.value as "Edit")}>
      <option value="Edit">Edit</option>
      <option value="Split">Edit and preview side by side</option>
      <option value="Preview">Preview</option>
    </select>
  </Labeled>
  <Labeled title="Font">
    <select class="field" aria-label="Font" value={prefs.values.editorFont} onchange={(e) => prefs.set("editorFont", e.currentTarget.value as "System")}>
      <option value="Monospaced">Fixed width</option>
      <option value="System">System</option>
    </select>
  </Labeled>
  <Labeled title="Text size: {size} pt">
    <div class="stepper" role="group" aria-label="Text size">
      <button type="button" aria-label="Smaller" disabled={size <= 10} onclick={() => step(-1)}>−</button>
      <button type="button" aria-label="Larger" disabled={size >= 30} onclick={() => step(1)}>+</button>
    </div>
  </Labeled>
</Section>

<style>
  select {
    width: 260px;
  }
  .stepper {
    display: flex;
    border: 1px solid var(--control-stroke);
    border-radius: var(--r-control);
    overflow: hidden;
  }
  .stepper button {
    width: 36px;
    height: 30px;
    border: none;
    background: var(--surface-high);
    font-size: 16px;
  }
  .stepper button + button {
    border-left: 1px solid var(--control-stroke);
  }
  .stepper button:not(:disabled):hover {
    background: var(--secondary-container);
  }
  .stepper button:disabled {
    opacity: 0.4;
  }
</style>
