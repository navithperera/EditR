<script lang="ts">
  // Settings › Search. Search by meaning needs the small model on this PC that comes in phase 6,
  // so until then the switch shows, off, with that explanation.
  import { brain } from "../../lib/brain.svelte";
  import Switch from "../../components/Switch.svelte";
  import Section from "./Section.svelte";
</script>

<Section footer="Without it, search matches the words you type. Both kinds of search are used by connected AIs too.">
  <Switch
    title="Search by meaning"
    detail="Also finds memories that use other words: searching “laptop” finds “Uses a Surface Laptop”. Uses a small language model on this PC, downloaded once (about 120 MB). Comes in a later update of EditR for Windows."
    disabled
    checked={false}
    onchange={(value) => void brain.setting("semantic_search", String(value))}
  />
</Section>
