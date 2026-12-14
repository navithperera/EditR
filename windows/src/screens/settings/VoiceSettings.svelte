<script lang="ts">
  import { onMount } from "svelte";
  import { prefs } from "../../lib/prefs.svelte";
  import { readAloud } from "../../lib/voice";
  import Button from "../../components/Button.svelte";
  import Section from "./Section.svelte";
  let voices = $state<SpeechSynthesisVoice[]>([]);
  onMount(() => {
    const synth = window.speechSynthesis;
    if (!synth) return;
    const update = () => (voices = synth.getVoices().filter((v) => v.localService));
    update();
    synth.addEventListener("voiceschanged", update);
    return () => { synth.removeEventListener("voiceschanged", update); synth.cancel(); };
  });
</script>
<Section header="Live replies" footer="Download Dictation in On-Device AI for offline transcription. Live sends speech after about 1.1 seconds of silence. The microphone pauses during replies to avoid hearing its own voice.">
  <label>Voice
    <select class="field" value={prefs.values.liveVoice} onchange={(e) => prefs.set("liveVoice", e.currentTarget.value)}>
      <option value="">Silent</option>
      {#each voices as voice}<option value={voice.voiceURI}>{voice.name} · {voice.lang}</option>{/each}
    </select>
  </label>
  <label>Speed · {prefs.values.liveSpeed}×
    <input type="range" min="0.6" max="1.6" step="0.1" value={prefs.values.liveSpeed} oninput={(e) => prefs.set("liveSpeed", e.currentTarget.valueAsNumber)} />
  </label>
  <Button disabled={!voices.some((v) => v.voiceURI === prefs.values.liveVoice)} onclick={() => readAloud("This is how a reply will sound.", prefs.values.liveVoice, prefs.values.liveSpeed, () => {})}>Play Sample</Button>
</Section>
