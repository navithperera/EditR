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

export type GoLiveCommand =
  | { kind: "allow" | "always" | "deny" | "pause" | "continue" | "stop" | "end" | "mute" | "empty" }
  | { kind: "option"; option: string }
  | { kind: "say"; text: string };

const ordinals = ["first", "second", "third", "fourth", "fifth", "sixth"];

/** What something said in Go Live means: an answer, a control, an option, or a task to send. */
export function goLiveCommand(text: string, options: string[] = [], approving = false): GoLiveCommand {
  const said = text.trim().toLowerCase().replace(/[.?!,]+$/g, "").replace(/^(?:ok|okay|um|uh),?\s+/, "").trim();
  if (!said) return { kind: "empty" };
  if (approving) {
    if (/^(?:allow|allow (?:it|once|this)|yes,? allow(?: it)?|approve)$/.test(said)) return { kind: "allow" };
    if (/^(?:always|allow always|always allow|allow for (?:the |this )?chat)$/.test(said)) return { kind: "always" };
    if (/^(?:deny|don'?t allow|do not allow|no,? deny)$/.test(said)) return { kind: "deny" };
  }
  if (/^(?:pause|hold on|wait)$/.test(said)) return { kind: "pause" };
  if (/^(?:continue|resume|go on|carry on)$/.test(said)) return { kind: "continue" };
  if (/^(?:stop|cancel|stop that|stop it)$/.test(said)) return { kind: "stop" };
  if (/^(?:end live|stop live|end go live|stop go live|go offline)$/.test(said)) return { kind: "end" };
  if (/^(?:mute|stop listening)$/.test(said)) return { kind: "mute" };
  const picked = options.findIndex((o) => o.toLowerCase().replace(/[.?!]+$/, "") === said);
  if (picked >= 0) return { kind: "option", option: options[picked] };
  const numbered = said.match(/^(?:option|number|choice)\s+(\d|one|two|three|four|five|six)$/)
    ?? said.match(/^the\s+(first|second|third|fourth|fifth|sixth)(?:\s+one)?$/);
  if (numbered && options.length) {
    const word = numbered[1];
    const words = ["one", "two", "three", "four", "five", "six"];
    const n = /^\d$/.test(word) ? Number(word) : Math.max(words.indexOf(word), ordinals.indexOf(word)) + 1;
    if (n >= 1 && n <= options.length) return { kind: "option", option: options[n - 1] };
  }
  return { kind: "say", text: text.trim() };
}
