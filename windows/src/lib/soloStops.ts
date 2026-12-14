// Solo's stops for Settings › Chats, as the Mac's ChatLevels: the owner's, or until set, the
// same defaults the app uses (Claude Haiku, Sonnet and Opus, else Codex at three efforts, else
// Gemini). Kept in step with `ai/levels.rs`.
export interface Stop {
  kind: string;
  model: string;
  effort: string;
}
export const MAX_STOPS = 5;

export function defaultStops(kinds: string[], codexModel = ""): Stop[] {
  if (kinds.includes("claude"))
    return [
      { kind: "claude", model: "haiku", effort: "" },
      { kind: "claude", model: "sonnet", effort: "medium" },
      { kind: "claude", model: "opus", effort: "high" },
    ];
  if (kinds.includes("codex")) return ["low", "medium", "high"].map((effort) => ({ kind: "codex", model: codexModel, effort }));
  if (kinds.includes("gemini")) return [{ kind: "gemini", model: "", effort: "high" }];
  return [];
}

export function stopsFor(saved: Stop[], kinds: string[], codexModel = ""): Stop[] {
  const mine = saved.filter((s) => kinds.includes(s.kind)).slice(0, MAX_STOPS);
  return mine.length ? mine : defaultStops(kinds, codexModel);
}

/** What the slider calls each stop, by how many there are. */
export function stopWord(level: number, count: number): string {
  const words = count <= 1 ? ["Only"] : count === 2 ? ["Low", "Max"] : count === 3 ? ["Low", "Med", "Max"] : count === 4 ? ["Low", "Med", "High", "Max"] : ["Min", "Low", "Med", "High", "Max"];
  return words[Math.min(level, words.length - 1)];
}

/** Move a stop, keeping the start stop on the same stop. */
export function moveStop(stops: Stop[], start: number, from: number, to: number): { stops: Stop[]; start: number } {
  if (to < 0 || to >= stops.length || from === to) return { stops, start };
  const next = [...stops];
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved);
  const at = start === from ? to : start === to ? from : start;
  return { stops: next, start: at };
}

/** Remove a stop; the start stop stays where it was, or moves down to stay in range. */
export function removeStop(stops: Stop[], start: number, index: number): { stops: Stop[]; start: number } {
  const next = stops.filter((_, i) => i !== index);
  const at = index < start ? start - 1 : start;
  return { stops: next, start: Math.max(0, Math.min(at, next.length - 1)) };
}
