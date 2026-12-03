<script lang="ts">
  // Waiting permission requests, on top of every screen until answered or dismissed.
  import { permissions } from "../../lib/permissions.svelte";
  import PermissionCard from "./PermissionCard.svelte";

  let { compact = false }: { compact?: boolean } = $props();
</script>

{#if permissions.visible.length}
  <div class="cards" class:compact role="region" aria-label="Permission requests">
    {#each permissions.visible as request (request.id)}
      <PermissionCard {request} {compact} />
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
</style>
