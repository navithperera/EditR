<script lang="ts">
  // Which AI does a job: one AI with its model and effort, or the MixR council, as the Mac's
  // AIChoiceRows. Shared by Reorganize's More and Settings › DreamR; `ai.recommended` is the
  // job's default.
  import { localModelPlace } from "../../lib/chat";
  import type { AIChoice, AIOptions } from "../../lib/reorganize";
  import { modelLabel } from "../../lib/chats.svelte";
  import Button from "../Button.svelte";

  let {
    ai,
    choice,
    job = "it sees only the memories you choose",
    onchange,
  }: { ai: AIOptions; choice: AIChoice | null; job?: string; onchange: (choice: AIChoice) => void } = $props();

  const selected = $derived(choice?.council ? "council" : (ai.options.find((o) => o.member.engine === choice?.member.engine && (o.member.engine !== "lmStudio" || o.member.model === choice?.member.model))?.id ?? ""));
  const member = $derived(choice && !choice.council ? choice.member : null);
  const footer = $derived(
    choice?.council
      ? "The AIs that are on in Set Up AIs work on it together, within the council's budget. It takes longer and uses more."
      : member?.engine === "lmStudio"
        ? localModelPlace(member.model)
        : `EditR runs it with no tools and no access to your files; ${job}.`,
  );
  const recommendedTitle = $derived(
    ai.recommended
      ? `Use ${ai.recommendedName}${ai.recommended.member.effort ? ` at ${ai.recommended.member.effort} effort` : ""}`
      : "No AI was found on this PC",
  );

  function pick(id: string) {
    if (id === "council") {
      onchange({ member: choice?.member ?? ai.options[0]?.member ?? { engine: "claude", model: "", effort: "" }, council: true });
      return;
    }
    const option = ai.options.find((o) => o.id === id);
    if (option) onchange({ member: { ...option.member }, council: false });
  }
  function change(key: "model" | "effort", value: string) {
    if (member) onchange({ member: { ...member, [key]: value }, council: false });
  }
</script>

<div class="rows">
  <label class="pick">
    <span>AI</span>
    <select class="field" value={selected} onchange={(e) => pick(e.currentTarget.value)}>
      {#if !selected}<option value="" disabled>Choose an AI</option>{/if}
      {#each ai.options as option (option.id)}
        <option value={option.id}>{option.label}</option>
      {/each}
      <option disabled>──────────</option>
      <option value="council">MixR council</option>
    </select>
  </label>
  {#if member && ai.models.length}
    <label class="pick">
      <span>Model</span>
      <select class="field" value={member.model} onchange={(e) => change("model", e.currentTarget.value)}>
        {#each ai.models.filter((m) => !m.older) as model (model.slug)}
          <option value={model.slug}>{modelLabel(model)}</option>
        {/each}
        {#if ai.models.some((m) => m.older)}
          <optgroup label="More Models">
            {#each ai.models.filter((m) => m.older) as model (model.slug)}<option value={model.slug}>{modelLabel(model)}</option>{/each}
          </optgroup>
        {/if}
      </select>
    </label>
  {/if}
  {#if member && ai.efforts.length}
    <label class="pick">
      <span>Effort</span>
      <select class="field" value={member.effort} onchange={(e) => change("effort", e.currentTarget.value)}>
        <option value="">Default</option>
        {#each ai.efforts as effort (effort)}
          <option value={effort}>{effort}</option>
        {/each}
      </select>
    </label>
  {/if}
  <p class="t-caption secondary">{footer}</p>
  <div>
    <Button disabled={!ai.recommended} title={recommendedTitle} onclick={() => ai.recommended && onchange(ai.recommended)}>Use the Recommended AI</Button>
  </div>
</div>

<style>
  .rows {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .pick {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .pick span {
    flex: none;
    width: 52px;
  }
  .pick select {
    flex: 1;
    width: auto;
  }
  p {
    margin: 0;
  }
</style>
