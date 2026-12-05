// Small pure helpers for chats, as the Mac's WavRColor, WavRAvatar.look, CouncilWork.summary and
// EffortSlider have them. Tested in chat.test.ts.

/** Apple's system colours, which the Mac's chat uses for each participant. */
const palette = ["#ff9500", "#007aff", "#af52de", "#34c759", "#ff2d55", "#30b0c7", "#5856d6", "#a2845e", "#00c7be", "#ff3b30", "#32ade6", "#ffcc00"];
const known: [string, string][] = [
  ["claude", "#ff9500"],
  ["chatgpt", "#34c759"],
  ["codex", "#5856d6"],
  ["gemini", "#007aff"],
  ["antigravity", "#30b0c7"],
];

/** A participant's colour: the AI's own for the known ones, else one picked from the name. */
export function colourOf(name: string): string {
  const key = name.toLowerCase();
  const match = known.find(([prefix]) => key.startsWith(prefix));
  if (match) return match[1];
  let hash = 5381;
  for (const ch of key) hash = ((hash << 5) + hash + ch.codePointAt(0)!) >>> 0;
  return palette[hash % palette.length];
}

export type Look = "owner" | "claude" | "chatgpt" | "codex" | "gemini" | "antigravity" | "local" | "other";

/** Which avatar a participant gets, from its name. */
export function lookOf(name: string, onDevice = false): Look {
  if (name === "You") return "owner";
  const key = name.toLowerCase();
  const prefixes: [string, Look][] = [
    ["claude", "claude"],
    ["chatgpt", "chatgpt"],
    ["gpt", "chatgpt"],
    ["openai", "chatgpt"],
    ["codex", "codex"],
    ["gemini", "gemini"],
    ["antigravity", "antigravity"],
    ["agy", "antigravity"],
  ];
  return prefixes.find(([p]) => key.startsWith(p))?.[1] ?? (onDevice ? "local" : "other");
}

export interface Outcome {
  answer: string;
  events: CouncilEvent[];
  rounds: number;
  leaders: string[];
  tokens: number;
  stoppedBy: string;
  seconds: number;
}
export interface CouncilEvent {
  round: number;
  speaker: string;
  role: "leader" | "member" | "system";
  text: string;
}

/** "Led by Claude · 2 rounds · finished: everyone agreed · about 12k tokens". */
export function councilSummary(o: Outcome): string {
  const leads = o.leaders.length > 1 ? `Led by ${o.leaders.join(" → ")}` : `Led by ${o.leaders[0] ?? "MixR"}`;
  const reasons: Record<string, string> = {
    consensus: "everyone agreed",
    rounds: "round limit",
    time: "time limit",
    usage: "usage limit",
    "one member": "one member",
  };
  const why = reasons[o.stoppedBy] ?? o.stoppedBy;
  return `${leads} · ${o.rounds} ${o.rounds === 1 ? "round" : "rounds"} · finished: ${why} · about ${Math.max(1, Math.floor(o.tokens / 1000))}k tokens`;
}

export interface Budget {
  mode: "simple" | "rounds" | "time" | "usage";
  level: number;
  rounds: number;
  minutes: number;
  tokens: number;
}

/** The effort slider's detents, as on the Mac. */
export const detents = [0.2, 0.45, 0.7, 0.9];
export const band = (level: number) => detents.filter((d) => level >= d).length;

export function levelName(level: number): string {
  if (level < 0.2) return "Quick";
  if (level < 0.45) return "Light";
  if (level < 0.7) return "Balanced";
  if (level < 0.9) return "Deep";
  return "Thorough";
}

/** The budget in words, as the council's own `Budget::summary` gives it. */
export function budgetSummary(b: Budget): string {
  const rounds = (n: number) => `${n} ${n === 1 ? "round" : "rounds"}`;
  switch (b.mode) {
    case "simple": {
      const max = 1 + Math.round(b.level * 5);
      const minutes = Math.floor((60 + b.level * 840) / 60);
      const tokens = Math.floor((30_000 + b.level * 370_000) / 1000);
      return `Up to ${rounds(max)} · ${minutes} min · about ${tokens}k tokens`;
    }
    case "rounds":
      return rounds(Math.max(1, b.rounds));
    case "time":
      return `Up to ${Math.floor(b.minutes)} min`;
    case "usage":
      return `About ${Math.floor(b.tokens / 1000)}k tokens`;
  }
}

/** UTF-8 bytes in a message, which the chat limits. */
export const bytes = (text: string) => new TextEncoder().encode(text).length;

/** "posted 2 min ago" from seconds since. */
export function ago(seconds: number): string {
  if (seconds < 10) return "just now";
  if (seconds < 60) return `${seconds} s ago`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  return `${hours} h ago`;
}

/** Whether a change's source names this AI, ignoring case, spaces and punctuation (the Mac's MemoryAsk.same). */
export function sameAI(a: string, b: string): boolean {
  const key = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
  return key(a) !== "" && key(a) === key(b);
}

/** EditR's own model, as the Rust side lists it among the local models. */
export const phiModel = "editr:phi-4-mini";

/** Where a local model runs, and its name there, for menus: "Ollama: llama3.2". */
export function localModelLabel(model: string): string {
  if (model === phiModel) return "Phi-4-mini (EditR's AI on this PC)";
  if (model.startsWith("ollama:")) return `Ollama: ${model.slice(7).replace(/:latest$/, "")}`;
  return `LM Studio: ${model}`;
}

/** What runs a local model, for a footnote. */
export function localModelPlace(model: string): string {
  if (model === phiModel) return "Runs on this PC with EditR's own AI, Phi-4-mini. Nothing leaves this PC.";
  return `Runs in ${model.startsWith("ollama:") ? "Ollama" : "LM Studio"} on this PC.`;
}
