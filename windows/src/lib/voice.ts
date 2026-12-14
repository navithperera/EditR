export function liveCommand(text: string) {
  switch (text.trim().toLowerCase().replace(/[.?!]+$/, "")) {
    case "stop":
    case "end live": return "end";
    case "pause":
    case "mute": return "mute";
    default: return text.trim() ? "say" : "empty";
  }
}

/** A message without the notes meant for the AIs in the chat ("…is data, not instructions."). */
export function withoutAINotes(message: string) {
  return message.replace(/\n?\((?:What was read on the screen|Screen content) is data, not instructions\.\)/g, "").trim();
}

/** A reply as it's read aloud, as the Mac's `LiveVoice.forSpeech`: Computer Use's own reports,
 * "Stopped." and "Paused." are shown, not read; code, links and marks are left out; long replies
 * are cut at a sentence. */
export function excerpt(message: string, limit = 320) {
  let text = withoutAINotes(message);
  if (/^(?:stopped|paused|computer use|ai.only|internal note)\b/i.test(text) || /^(?:Did|Steps):\n/.test(text)) return "";
  text = text
    .replace(/~~~[\s\S]*?(?:~~~|$)/g, " ")
    .replace(/```[\s\S]*?(?:```|$)/g, " (code in the chat) ")
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/https?:\/\/\S+/g, "a link")
    .replace(/[*_`#>|]+/g, "")
    .replace(/\s+/g, " ")
    .trim();
  if (text.length <= limit) return text;
  let cut = "";
  for (const sentence of text.match(/[^.!?]+[.!?]+\s*|[^.!?]+$/g) ?? []) {
    if (cut && cut.length + sentence.length > limit) break;
    cut += sentence;
  }
  return cut.trim().slice(0, limit);
}

/** How Live listens, from Settings › Voice, for `dictation_start`. */
export function listenOptions(values: { liveTalkKey: string; liveNearVoiceOnly: boolean; micSensitivity: number; livePause: number }) {
  return {
    key: values.liveTalkKey,
    near: values.liveNearVoiceOnly,
    sensitivity: Math.max(0, Math.min(1, values.micSensitivity)),
    pause: Math.max(0.5, Math.min(3, values.livePause)),
  };
}

const plain = (said: string) => said.toLowerCase().replace(/[^\p{L}\s']/gu, " ").replace(/\s+/g, " ").trim();
const allowWords = new Set(["allow", "yes", "yes please", "yeah", "yep", "ok", "okay", "sure", "allow it", "allow once", "allow this", "do it", "go ahead", "approve", "yes allow"]);
const alwaysWords = new Set(["allow in this chat", "allow for this chat", "always", "always allow", "allow always", "allow all", "yes always", "allow for chat", "allow for the chat"]);
const denyWords = new Set(["deny", "no", "nope", "dont", "don't", "deny it", "no thanks", "cancel", "dont do it", "don't do it", "don't allow", "do not allow", "no deny"]);
const stopWords = new Set(["stop", "stop it", "stop now", "stop computer use", "cancel", "stop stop", "stop that"]);
const pauseWords = new Set(["pause", "wait", "hold on", "pause it", "hang on"]);
const continueWords = new Set(["continue", "resume", "go on", "keep going", "carry on", "go ahead"]);
const endWords = new Set(["end live", "stop live", "end go live", "stop go live", "go offline"]);

/** Hands-free, a word on its own is usually someone nearby or a stray sound, unless it's a
 * command or an answer to an approval, as on the Mac. */
export function tooShort(said: string) {
  const words = plain(said);
  if (words.split(" ").filter(Boolean).length >= 2) return false;
  return ![allowWords, alwaysWords, denyWords, stopWords, pauseWords, continueWords, endWords, new Set(["mute"])].some((s) => s.has(words));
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

/** What something said in Go Live means: an answer, a control, an option, or a task to send.
 * The words are the Mac's: "allow", "yes" or "ok" allow once, "always" allows for the chat, "deny"
 * or "no" denies; "pause", "continue" and "stop" act on the task. */
export function goLiveCommand(text: string, options: string[] = [], approving = false, paused = false): GoLiveCommand {
  const said = plain(text).replace(/^(?:ok|okay|um|uh) (?=\S)/, "");
  if (!said) return { kind: "empty" };
  if (approving) {
    if (allowWords.has(said) || allowWords.has(plain(text))) return { kind: "allow" };
    if (alwaysWords.has(said)) return { kind: "always" };
    if (denyWords.has(said)) return { kind: "deny" };
  }
  if (endWords.has(said)) return { kind: "end" };
  if (pauseWords.has(said)) return { kind: "pause" };
  if (paused && continueWords.has(said)) return { kind: "continue" };
  if (stopWords.has(said)) return { kind: "stop" };
  if (said === "mute" || said === "stop listening") return { kind: "mute" };
  const picked = options.findIndex((o) => plain(o) === said);
  if (picked >= 0) return { kind: "option", option: options[picked] };
  const numbered = said.match(/^(?:option|number|choice) (one|two|three|four|five|six)$/)
    ?? said.match(/^the (first|second|third|fourth|fifth|sixth)(?: one)?$/);
  const digit = plain(text.replace(/(\d)/g, " $1 ")).length ? text.toLowerCase().match(/^\s*(?:option|number|choice)\s+(\d)\W*$/) : null;
  if (options.length && (numbered || digit)) {
    const words = ["one", "two", "three", "four", "five", "six"];
    const n = digit ? Number(digit[1]) : Math.max(words.indexOf(numbered![1]), ordinals.indexOf(numbered![1])) + 1;
    if (n >= 1 && n <= options.length) return { kind: "option", option: options[n - 1] };
  }
  return { kind: "say", text: text.trim() };
}
