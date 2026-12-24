<script lang="ts">
  // Questions from connected apps, on top of every screen until the owner answers, as the Mac's
  // AskCards: which app, which AI, and the whole message before anything is sent.
  import { asks } from "../../lib/asks.svelte";
  import Button from "../Button.svelte";
  import Icon from "../Icon.svelte";

  let { compact = false }: { compact?: boolean } = $props();
</script>

{#if asks.waiting.length}
  <div class="cards" class:compact role="region" aria-label="Questions from apps">
    {#each asks.waiting as q (q.id)}
      <section class="card question" aria-label="{q.app} wants to ask {q.model}">
        <div class="head">
          <Icon name="connected" size={20} />
          <div>
            <div><strong>{q.app}</strong> wants to ask <strong>{q.model}</strong></div>
            <div class="t-caption secondary">
              {q.local
                ? "The message below stays on this PC."
                : "The message below goes to that AI's provider and uses your plan."} Apps name themselves, so allow this only if you just asked for it.
            </div>
          </div>
        </div>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <pre class="field selectable" tabindex="0" aria-label="The whole message">{q.message}</pre>
        <div class="actions">
          <Button kind="plain" title="{q.app} is told you declined" onclick={() => asks.decide(q.id, "decline")}>Decline</Button>
          <Button title="Don't ask again for {q.app}. Change this in Settings › Connected AIs." onclick={() => asks.decide(q.id, "always")}
            >Always Allow</Button
          >
          <Button kind="primary" title="Send this question once" onclick={() => asks.decide(q.id, "once")}>Allow Once</Button>
        </div>
      </section>
    {/each}
  </div>
{/if}

<style>
  .cards {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 10px 16px;
    max-height: 60vh;
    overflow-y: auto;
  }
  .cards.compact {
    padding: 0;
    max-height: none;
  }
  .question {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px;
  }
  .head {
    display: flex;
    gap: 10px;
  }
  .head :global(svg) {
    flex: none;
    margin-top: 2px;
  }
  pre {
    margin: 0;
    padding: 8px 10px;
    max-height: 180px;
    min-height: 0;
    overflow-y: auto;
    font-size: 13px;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
