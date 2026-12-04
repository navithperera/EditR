<script lang="ts">
  // The tray panel's chat status, as the Mac's menu bar panel shows it: the chat on air and who is
  // in it, talking or listening, or that WavR is off.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import Avatar from "./Avatar.svelte";
  import Icon from "../Icon.svelte";

  type Person = { name: string; onDevice: boolean; typing: boolean; listening: boolean; posted: number | null };
  type Status = { onAir: boolean; people?: Person[]; stayTuned?: boolean };

  let status = $state<Status>({ onAir: false });

  async function refresh() {
    try {
      status = await invoke<Status>("chat_status");
    } catch {
      status = { onAir: false };
    }
  }

  $effect(() => {
    void refresh();
    const off = listen("chat-changed", () => void refresh());
    // A connected AI counts as talking just after it posts, so look again now and then.
    const timer = setInterval(() => void refresh(), 2000);
    return () => {
      clearInterval(timer);
      void off.then((stop) => stop());
    };
  });

  /** On-device members say they're writing; a connected AI is talking just after it posts. */
  const talking = (p: Person) => p.typing || (p.posted !== null && p.posted < 15);
</script>

{#if status.onAir}
  <span class="row status">
    <span class="on" title="WavR is on air"><Icon name="onAir" size={16} /></span>
    {#each status.people ?? [] as p (p.name)}
      {@const busy = talking(p)}
      <span class="who" title={busy ? `${p.name} is talking` : p.listening ? `${p.name} is listening` : `${p.name} is in the room`}>
        <Avatar name={p.name} onDevice={p.onDevice} size={20} />
        {#if busy}
          <span class="badge talking"><Icon name="talking" size={10} /></span>
        {:else if p.listening}
          <span class="badge dot"></span>
        {/if}
      </span>
    {/each}
    {#if status.stayTuned}
      <span class="secondary" title="Stay Tuned is on: AIs keep listening for new messages"><Icon name="listening" size={14} /></span>
    {/if}
  </span>
{:else}
  <span class="row t-caption secondary" title="Start a chat from the Chat tab. Chats stay on air while EditR is open or in the tray.">
    <Icon name="offAir" size={14} />WavR off
  </span>
{/if}

<style>
  .status {
    gap: 6px;
  }
  .on {
    color: var(--positive);
    display: inline-flex;
  }
  .who {
    position: relative;
    display: inline-flex;
  }
  .badge {
    position: absolute;
    right: -3px;
    bottom: -3px;
    display: inline-flex;
  }
  .talking {
    color: var(--primary);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 999px;
    background: var(--positive);
  }
</style>
