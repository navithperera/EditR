<script lang="ts">
  // New Note, and Rename for the open note, as the Mac's NameSheet.
  import { areaKind, brain } from "../lib/brain.svelte";
  import { notePath } from "../lib/format";
  import Button from "../components/Button.svelte";
  import Dialog from "../components/Dialog.svelte";
  import Switch from "../components/Switch.svelte";

  let { rename }: { rename: boolean } = $props();

  const kinds = [
    { folder: "projects", name: "Project", detail: "Something you are working on or have finished." },
    { folder: "knowledge", name: "Topic", detail: "Something you know about or are learning." },
    { folder: "knowledge/people", name: "Person", detail: "Someone in your life." },
    { folder: "journal", name: "Journal entry", detail: "What happened on a particular day." },
  ];
  const folders: Record<string, string> = { project: "projects", journal: "journal", knowledge: "knowledge" };

  let title = $state("");
  let folder = $state(folders[areaKind(brain.area)] ?? "projects");
  let typed = $state(brain.selection ?? "");
  let links = $state(true);
  const path = $derived(rename ? typed : notePath(title, folder));
  const ready = $derived(path.endsWith(".md") && (rename || title.trim() !== ""));

  const close = () => (brain.sheet = null);
  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!ready) return;
    const p = path;
    const old = brain.selection;
    if (rename && old) {
      void brain.change(["notes", "rename", "--from", old, "--to", p, ...(links ? ["--update-wikilinks"] : [])], undefined, () =>
        brain.openNote(p),
      );
    } else {
      void brain.change(["notes", "create", "--path", p, "--title", title], undefined, () => brain.openNote(p));
    }
  }
</script>

<Dialog label={rename ? "Rename or move this note" : "New note"} onclose={close} width={460}>
  <form id="name-sheet" class="stack form" onsubmit={submit}>
    <h2 class="t-title3">{rename ? "Rename or move this note" : "New note"}</h2>
    {#if rename}
      <label class="stack">
        <span class="t-caption secondary">Location</span>
        <input class="field mono" placeholder="projects/garden-planner.md" bind:value={typed} />
      </label>
      <Switch title="Also update links to it in other notes" checked={links} onchange={(v) => (links = v)} />
    {:else}
      <label class="stack">
        <span class="t-caption secondary">Name</span>
        <input class="field" placeholder="What is this note about?" bind:value={title} />
      </label>
      <fieldset class="stack">
        <legend class="t-caption secondary">Kind</legend>
        {#each kinds as kind (kind.folder)}
          <label class="radio">
            <input type="radio" name="kind" value={kind.folder} bind:group={folder} />
            <span class="stack tight">
              <span>{kind.name}</span>
              <span class="t-caption secondary">{kind.detail}</span>
            </span>
          </label>
        {/each}
      </fieldset>
    {/if}
    <p class="t-caption secondary footnote">
      {rename
        ? "The note's file inside your memory folder. Change the folder part to move it, such as from projects/ to knowledge/."
        : !path || !title
          ? "Facts about you go in your profile instead; add them with Add Memory."
          : `Saved as ${path} in your memory folder.`}
    </p>
  </form>
  {#snippet footer()}
    <Button kind="primary" type="submit" form="name-sheet" disabled={!ready}>{rename ? "Rename" : "Create Note"}</Button>
    <Button onclick={close}>Cancel</Button>
  {/snippet}
</Dialog>

<style>
  .form {
    gap: 12px;
  }
  h2 {
    margin: 0;
  }
  label.stack,
  .tight {
    gap: 2px;
  }
  fieldset {
    border: none;
    margin: 0;
    padding: 0;
  }
  legend {
    padding: 0 0 4px;
  }
  .radio {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .radio input {
    margin-top: 4px;
    accent-color: var(--primary);
  }
  .footnote {
    margin: 0;
  }
</style>
