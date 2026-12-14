<script lang="ts">
  // An AI's model, effort and web search, shared by Set Up AIs and the AIs EditR runs in a chat,
  // as the Mac's SeatControls: small menus that wrap to a second line when they don't fit.
  import { modelLabel, modelMenu, type ModelChoice } from "../../lib/chats.svelte";
  import Icon from "../Icon.svelte";
  import Menu, { type MenuItem } from "../Menu.svelte";

  let {
    name,
    model,
    models,
    onmodel,
    effort,
    efforts,
    oneffort,
    search,
    onsearch,
  }: {
    name: string;
    /** The model's slug; models empty or onmodel unset hides the menu. */
    model?: string;
    models?: ModelChoice[];
    onmodel?: (slug: string) => void;
    effort?: string;
    /** The AI's effort levels, lowest first; empty when it has none to choose. */
    efforts?: string[];
    oneffort?: (effort: string) => void;
    /** Unset when the AI can't search the web. */
    search?: boolean;
    onsearch?: (on: boolean) => void;
  } = $props();

  const modelName = $derived(models?.find((m) => m.slug === model)?.name ?? (model ? model : "Default"));
  const modelItems: MenuItem[] = $derived(
    modelMenu<ModelChoice, MenuItem>(
      models ?? [],
      (m) => ({ label: modelLabel(m), checked: m.slug === model, action: () => onmodel?.(m.slug) }),
      (label) => ({ label, disabled: true, action: () => {} }),
      "separator",
    ),
  );
  const effortItems: MenuItem[] = $derived([
    { label: "Default", checked: !effort, action: () => oneffort?.("") },
    ...(efforts ?? []).map((e) => ({ label: e, checked: e === effort, action: () => oneffort?.(e) })),
  ]);
</script>

<div class="seat t-caption">
  {#if onmodel && models && (models.length > 1 || (models.length === 1 && models[0].slug !== model))}
    <Menu items={modelItems} label="Model" title="Which model {name} uses. Changing it starts a new conversation." triggerClass="small">
      {#snippet trigger()}Model: {modelName}<Icon name="chevronDown" size={10} />{/snippet}
    </Menu>
  {/if}
  {#if oneffort && efforts && efforts.length}
    <Menu items={effortItems} label="Effort" title="How hard {name} thinks. Higher is slower and uses more of your plan." triggerClass="small">
      {#snippet trigger()}Effort: {effort || "default"}<Icon name="chevronDown" size={10} />{/snippet}
    </Menu>
  {/if}
  {#if search !== undefined && onsearch}
    <button
      type="button"
      class="toggle"
      class:on={search}
      aria-pressed={search}
      title={search ? `${name} can search the web and link its sources. Your searches go to its provider.` : `Let ${name} search the web and link its sources`}
      onclick={() => onsearch(!search)}><Icon name="globe" size={12} />Web search</button
    >
  {/if}
</div>

<style>
  .seat {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 8px;
  }
  .seat :global(.trigger.small) {
    padding: 2px 4px;
    margin-left: -4px;
    gap: 4px;
    font-size: 12px;
    color: var(--text);
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 6px;
    border: none;
    border-radius: var(--r-control);
    background: none;
    color: var(--text-2);
    font-size: 12px;
  }
  .toggle:hover {
    background: var(--secondary-container);
  }
  .toggle.on {
    color: var(--primary);
    background: color-mix(in srgb, var(--primary) 12%, transparent);
  }
</style>
