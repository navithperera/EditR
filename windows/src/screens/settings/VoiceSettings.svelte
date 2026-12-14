<script lang="ts">
  import { onMount } from "svelte";
  import { prefs } from "../../lib/prefs.svelte";
  import { readAloud } from "../../lib/voice";
  import Button from "../../components/Button.svelte";
  import Section from "./Section.svelte";
  let voices = $state<SpeechSynthesisVoice[]>([]);
  const sensitivityName = (v: number) => (v < 0.3 ? "Low" : v > 0.7 ? "High" : v === 0.5 ? "Usual" : v < 0.5 ? "Lower" : "Higher");
  onMount(() => {
    const synth = window.speechSynthesis;
    if (!synth) return;
    const update = () => (voices = synth.getVoices().filter((v) => v.localService));
    update();
    synth.addEventListener("voiceschanged", update);
    return () => { synth.removeEventListener("voiceschanged", update); synth.cancel(); };
  });
</script>
<Section header="Speech to text" footer={prefs.values.windowsSpeech
  ? "Windows speech recognition is quick, but Windows sends what you say to Microsoft to read it. It needs Online speech recognition on, in Windows Settings › Privacy & security › Speech."
  : "Parakeet reads English on this PC, so what you say never leaves it. Download it once in Settings › On-Device AI."}>
  <label>Read speech with
    <select class="field" value={prefs.values.windowsSpeech ? "windows" : "parakeet"} onchange={(e) => prefs.set("windowsSpeech", e.currentTarget.value === "windows")}>
      <option value="parakeet">Parakeet, on this PC</option>
      <option value="windows">Windows speech recognition, sent to Microsoft</option>
    </select>
  </label>
</Section>

<Section header="Listen" footer={prefs.values.liveTalkKey === "rightAlt"
  ? "Live hears you only while the key is down, and sends what you said when you let go. Pressing it stops a reply being read. In some apps a tap of Alt opens the menu bar, and on keyboards with AltGr it types letters: Right Ctrl avoids both."
  : prefs.values.liveTalkKey
    ? "Live hears you only while the key is down, in any app, and sends what you said when you let go. Pressing it stops a reply being read."
    : "Hands-free, Live listens all the time and sends what you said when you pause. Listening pauses while a reply is read, so it doesn't hear its own voice."}>
  <label>Listen
    <select class="field" value={prefs.values.liveTalkKey} onchange={(e) => prefs.set("liveTalkKey", e.currentTarget.value as "" | "rightCtrl" | "rightAlt")}>
      <option value="">Hands-free</option>
      <option value="rightCtrl">Hold Right Ctrl</option>
      <option value="rightAlt">Hold Right Alt</option>
    </select>
  </label>
  {#if !prefs.values.liveTalkKey}
    <label><input type="checkbox" checked={prefs.values.liveNearVoiceOnly} onchange={(e) => prefs.set("liveNearVoiceOnly", e.currentTarget.checked)} /> Listen only to the voice nearest the PC</label>
    <p class="t-caption secondary">Only a voice clearly louder than the room starts Live, held a moment, and a word on its own is dropped unless it's a command such as “stop” or “allow”, so people talking nearby don't set it off.</p>
  {/if}
  <label>Microphone sensitivity · {sensitivityName(prefs.values.micSensitivity)}
    <input type="range" min="0" max="1" step="0.05" value={prefs.values.micSensitivity} aria-valuetext={sensitivityName(prefs.values.micSensitivity)} oninput={(e) => prefs.set("micSensitivity", e.currentTarget.valueAsNumber)} />
  </label>
  <p class="t-caption secondary">Lower hears only clear, close speech; higher hears quieter speech too. It applies from the next thing you say.</p>
  {#if !prefs.values.liveTalkKey}
    <label>Pause before sending · {prefs.values.livePause.toFixed(1)} s
      <input type="range" min="0.5" max="3" step="0.1" value={prefs.values.livePause} oninput={(e) => prefs.set("livePause", e.currentTarget.valueAsNumber)} />
    </label>
  {/if}
</Section>

<Section header="Live replies" footer="Computer Use reports, “Stopped.” and “Paused.” are shown, not read aloud.">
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
