export const paces = ["Careful", "Steady", "Balanced", "Quick", "Fast"];
export const workers = { haiku: "Claude Haiku", sonnet: "Claude Sonnet", codex: "Codex", gemini: "Gemini" };
export type Mode = "direct" | "hybrid" | "tandem" | "crew";
export const engines = { local: "This PC", ...workers };
export type Worker = { name: string; kind: keyof typeof engines; effort: string };
export const colors = ["#ffac55", "#80dfcf", "#b5b3ff", "#ffbaca", "#bfdc87", "#88ccff"];
export function validCrew(crew: Worker[]) {
  const names = crew.map((w) => w.name.trim().toLowerCase());
  return crew.length > 0 && crew.length <= 6 && names.every((name) => !!name && /^[\p{L}\p{N} _-]+$/u.test(name) && new TextEncoder().encode(name).length <= 32)
    && new Set(names).size === names.length;
}
export function paceIndex(value: number) {
  return Number.isInteger(value) && value >= 0 && value < paces.length ? value : 2;
}
export function delegation(mode: Mode, pace: number, worker: keyof typeof workers, finder: { key: string; fast: boolean; effort: string }, crew: Worker[] = []) {
  if (mode === "crew") return { mode, pace: paceIndex(pace), finder, workers: crew.map((w) => ({ ...w, name: w.name.trim() })) };
  if (mode === "direct") return { mode };
  if (mode === "hybrid") return { mode, pace: paceIndex(pace), finder };
  return { mode, pace: paceIndex(pace), worker };
}
export function sharing(mode: Mode, worker: keyof typeof workers, screen = false) {
  const shots = screen ? "screenshots of the screen" : "Notepad screenshots, including tab names";
  if (mode === "crew") return `The planner receives the task and reports. Cloud workers receive their steps and ${shots}. Workers take turns.`;
  if (mode === "hybrid") return "The planner receives the task, step reports and label checks. Screenshots stay on this PC.";
  if (mode === "tandem") return `${workers[worker]} receives delegated steps and ${shots}. The planner gets the task and executor reports. Both AIs may use your plan.`;
  return `The driver receives the task and ${shots}.`;
}

/** The Mac's second question: what looks at the screen and clicks. The driver itself (Direct),
 * this PC (Hybrid), a small cloud model (Tandem) or a crew; the old modes are combinations. */
export type Executor = "driver" | "local" | keyof typeof workers | "crew";
export function executorOf(mode: Mode, worker: keyof typeof workers): Executor {
  return mode === "direct" ? "driver" : mode === "hybrid" ? "local" : mode === "crew" ? "crew" : worker;
}
export function fromExecutor(executor: Executor): { mode: Mode; worker?: keyof typeof workers } {
  if (executor === "driver") return { mode: "direct" };
  if (executor === "local") return { mode: "hybrid" };
  if (executor === "crew") return { mode: "crew" };
  return { mode: "tandem", worker: executor };
}
/** The executor's name in a menu; `local` names what finds targets on this PC. */
export function executorName(executor: Executor, local = "Windows controls and text") {
  if (executor === "driver") return "The driver itself";
  if (executor === "local") return "This PC · " + local;
  if (executor === "crew") return "A crew of workers";
  return workers[executor];
}
