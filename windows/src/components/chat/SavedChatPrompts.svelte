<script lang="ts">
  // The rename, new-project, rename-project and delete prompts for saved chats, as the Mac's
  // ChatPrompts.
  import { chats } from "../../lib/chats.svelte";
  import { savedPrompts } from "../../lib/savedChats.svelte";
  import Button from "../Button.svelte";
  import Dialog from "../Dialog.svelte";

  const prompt = $derived(savedPrompts.current);
  let text = $state("");
  $effect(() => {
    const p = savedPrompts.current;
    text = !p ? "" : p.kind === "rename" ? p.chat.title : p.kind === "renameProject" ? p.project : "";
  });
  const close = () => { savedPrompts.current = null; };

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const p = prompt;
    const value = text.trim();
    if (!p || (p.kind !== "delete" && !value)) return;
    close();
    if (p.kind === "rename") void chats.changeSaved(["rename", "--id", p.chat.id, "--title", value]);
    else if (p.kind === "newProject") void chats.changeSaved(["move", "--id", p.chat.id, "--project", value]);
    else if (p.kind === "renameProject") void chats.changeSaved(["rename-project", "--from", p.project, "--to", value]);
    else void chats.changeSaved(["delete", "--id", p.chat.id]);
  }
  const titles = { rename: "Rename chat", newProject: "Move to a new project", renameProject: "Rename project", delete: "Delete chat" };
</script>

{#if prompt}
  <Dialog label={titles[prompt.kind]} onclose={close} width={420}>
    <form id="saved-prompt" onsubmit={submit}>
      {#if prompt.kind === "delete"}
        <h2 class="t-title3">Delete “{prompt.chat.title}”?</h2>
        <p>The chat's file goes to the Recycle Bin, where you can still recover it.</p>
      {:else}
        <h2 class="t-title3">{titles[prompt.kind]}</h2>
        {#if prompt.kind === "renameProject"}<p class="t-caption secondary">Every chat in the project moves to the new name.</p>{/if}
        <!-- svelte-ignore a11y_autofocus -->
        <input
          class="field"
          aria-label={prompt.kind === "rename" ? "Title" : "Project name"}
          placeholder={prompt.kind === "rename" ? "Title" : "Project name"}
          autofocus
          bind:value={text}
        />
      {/if}
    </form>
    {#snippet footer()}
      {#if prompt.kind === "delete"}
        <Button kind="primary" type="submit" form="saved-prompt">Move to Recycle Bin</Button>
      {:else}
        <Button kind="primary" type="submit" form="saved-prompt" disabled={!text.trim()}
          >{prompt.kind === "newProject" ? "Move" : "Rename"}</Button
        >
      {/if}
      <Button onclick={close}>Cancel</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  h2,
  p {
    margin: 0;
  }
</style>
