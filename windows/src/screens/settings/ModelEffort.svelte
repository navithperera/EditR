<script lang="ts">
  import { prefs } from "../../lib/prefs.svelte";
  import { effortFor } from "../../lib/models";
  let { engine, model, levels }: { engine: string; model: string; levels: string[] } = $props();
  function save(level: string) {
    prefs.set("usrEfforts", { ...prefs.values.usrEfforts, [engine + "/" + model]: level });
  }
</script>

{#if levels.length}
  <label>Effort
    <select class="field" value={effortFor(prefs.values.usrEfforts, engine, model, levels)} onchange={(e) => save(e.currentTarget.value)}>
      <option value="">Default</option>
      {#each levels as level}<option value={level}>{level === "xhigh" ? "Extra high" : level[0].toUpperCase() + level.slice(1)}</option>{/each}
    </select>
  </label>
{/if}
