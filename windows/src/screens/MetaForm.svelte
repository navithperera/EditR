<script lang="ts">
  // The note's front matter as a form, as on the Mac's details panel.
  import { list } from "../lib/format";
  import type { Meta } from "../lib/types";
  import Button from "../components/Button.svelte";

  let { initial, apply }: { initial: Meta; apply: (fields: Record<string, unknown>) => void } = $props();

  // Filled once from the note; the form then holds what you type until you save.
  const start = (() => ({ ...initial }))();
  let title = $state(start.title ?? "");
  let status = $state(start.status ?? "");
  let confidence = $state(start.confidence ?? "");
  let tags = $state((start.tags ?? []).join(", "));
  let sources = $state((start.sources ?? []).join(", "));

  function save(event: SubmitEvent) {
    event.preventDefault();
    apply({ title, status, confidence, tags: list(tags), sources: list(sources) });
  }
</script>

<form class="stack meta" onsubmit={save}>
  <label class="stack"><span class="t-caption secondary">Title</span><input class="field" bind:value={title} /></label>
  <label class="stack"><span class="t-caption secondary">Status</span><input class="field" placeholder="active, completed or archived" bind:value={status} /></label>
  <label class="stack"><span class="t-caption secondary">How sure</span><input class="field" placeholder="verified or inferred" bind:value={confidence} /></label>
  <label class="stack"><span class="t-caption secondary">Tags</span><input class="field" placeholder="Separate with commas" bind:value={tags} /></label>
  <label class="stack"><span class="t-caption secondary">Came from</span><input class="field" placeholder="user, chatgpt, claude…" bind:value={sources} /></label>
  <div><Button type="submit" icon="check">Save Details</Button></div>
</form>

<style>
  .meta {
    align-self: stretch;
  }
  label {
    gap: 2px;
  }
</style>
