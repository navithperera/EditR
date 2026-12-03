<script lang="ts">
  // Asks for a title and project, then saves the chat, as the Mac's SaveChatSheet.
  import { untrack } from "svelte";
  import { chats, type ChatView } from "../../lib/chats.svelte";
  import Button from "../Button.svelte";
  import Dialog from "../Dialog.svelte";

  let { view, onclose }: { view: ChatView; onclose: () => void } = $props();

  const NEW = "\u0000new";
  /** The first words of the owner's first message, or the date. */
  function suggested(): string {
    const first = view.posts.find((p) => p.kind === "owner")?.message;
    if (first) return first.split(/\s+/).slice(0, 7).join(" ").replace(/^[\p{P}]+|[\p{P}]+$/gu, "");
    return `Chat on ${new Date().toLocaleString([], { dateStyle: "medium", timeStyle: "short" })}`;
  }
  // Filled in once, from the chat as it was when the dialog opened.
  let title = $state(untrack(() => view.chatTitle || suggested()));
  let project = $state(untrack(() => view.chatProject));
  let newProject = $state("");
  let saving = $state(false);
  const ready = $derived(!saving && title.trim() !== "" && (project !== NEW || newProject.trim() !== ""));

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!ready) return;
    saving = true;
    const name = project === NEW ? newProject.trim() : project;
    const done = await chats.act("save", { title: title.trim(), project: name });
    saving = false;
    if (done !== undefined) onclose();
  }
</script>

<Dialog label="Save this chat" {onclose} width={460}>
  <form id="save-chat" onsubmit={save}>
    <h2 class="t-title3">Save this chat</h2>
    <label class="field-row">
      <span>Title</span>
      <input class="field" placeholder="What was this chat about?" bind:value={title} />
    </label>
    <label class="field-row">
      <span>Project</span>
      <select class="field" bind:value={project}>
        <option value="">No project</option>
        {#each chats.projects as name (name)}<option value={name}>{name}</option>{/each}
        <option value={NEW}>New project…</option>
      </select>
    </label>
    {#if project === NEW}
      <label class="field-row">
        <span>New project</span>
        <input class="field" placeholder="Name the project" bind:value={newProject} />
      </label>
    {/if}
    <p class="t-caption secondary">
      {view.chatId ? "This updates the chat you continued. " : ""}Saved chats go in the _chats folder of your memory folder. AIs can't read them
      through EditR. You can continue a saved chat later from the chat list.
    </p>
  </form>
  {#snippet footer()}
    <Button kind="primary" type="submit" form="save-chat" disabled={!ready}>Save</Button>
    <Button onclick={onclose}>Cancel</Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  h2,
  p {
    margin: 0;
  }
  .field-row {
    display: grid;
    grid-template-columns: 100px 1fr;
    align-items: center;
    gap: 12px;
  }
</style>
