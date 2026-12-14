export function liveCommand(text: string) {
  switch (text.trim().toLowerCase().replace(/[.?!]+$/, "")) {
    case "stop":
    case "end live": return "end";
    case "pause":
    case "mute": return "mute";
    default: return text.trim() ? "say" : "empty";
  }
}

export function excerpt(message: string) {
  const text = message.trim();
  if (/^(?:stopped|paused|computer use|ai.only|internal note)\b/i.test(text)) return "";
  return text.replace(/~~~[\s\S]*?~~~/g, "").replace(/\s+/g, " ").slice(0, 320);
}
export function currentTurn(active: string, target: string, room: string, shown: string | null) {
  return !!active && active === target && room === shown;
}
export function readAloud(text: string, name: string, speed: number, done: () => void) {
  const voice = window.speechSynthesis?.getVoices().find((v) => v.localService && v.voiceURI === name);
  if (!voice || !text || !name) { done(); return; }
  const speech = new SpeechSynthesisUtterance(text);
  speech.voice = voice;
  speech.rate = Math.max(0.6, Math.min(1.6, speed));
  speech.onend = speech.onerror = done;
  window.speechSynthesis.speak(speech);
}
