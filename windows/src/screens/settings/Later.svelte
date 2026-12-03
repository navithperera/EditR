<script lang="ts">
  // A pane or setting that arrives in a later phase of EditR for Windows.
  let { title, detail }: { title: string; detail: string } = $props();
</script>

<div class="card later">
  <strong>{title}</strong>
  <span class="secondary">{detail}</span>
</div>

<style>
  .later {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
</style>
