export interface StudioModel {
  key: string;
  type: string;
  size_bytes: number | null;
  loaded_instances: { id: string }[];
  capabilities?: { vision?: boolean } | null;
}
export interface Inventory {
  models: StudioModel[];
  available: number;
  /** Where LM Studio stands: its server answers, the app is open without it, or neither. */
  status: "running" | "serverOff" | "closed" | "notInstalled";
  error: string;
  ollama: string[];
  phi: boolean;
}
/** What to tell the owner when LM Studio's models can't be listed. */
export function studioExplanation(status: Inventory["status"]): string {
  if (status === "notInstalled") return "LM Studio isn't installed. Install it from lmstudio.ai to use its models on this PC.";
  if (status === "closed") return "LM Studio isn't running. Start its server to use its models.";
  if (status === "serverOff") return "LM Studio is open but its server is off, so its models can't be used.";
  return "";
}
export const slots = [
  { id: "fast", title: "Fast", name: "Holo 3.1 0.8B" },
  { id: "medium", title: "Medium", name: "Holo 3.1 4B" },
] as const;
export type Slot = (typeof slots)[number]["id"];
export const reasoningLevels = ["low", "medium", "high"];

export function holo(key: string) {
  return /(?:^|[^a-z0-9])holo[-_ ]?3/i.test(key);
}
export function matches(slot: Slot, key: string) {
  if (!holo(key)) return false;
  // The B in 4bit is not a parameter count. Neither is the 4 in 14B.
  return slot === "fast" ? /(?:^|[^a-z0-9.])0[._]8b(?![a-z0-9])/i.test(key) : /(?:^|[^a-z0-9.])4b(?![a-z0-9])/i.test(key);
}
export function pickModel(models: StudioModel[], slot: Slot, choice: string) {
  return models.find((m) => m.type === "llm" && m.capabilities?.vision && (choice ? m.key === choice : matches(slot, m.key)));
}
export function executor(slot: Slot, key: string, reasons: boolean) {
  return slot === "medium" && !!key && !holo(key) && reasons ? "computer_use" : "finder";
}
// Only legacy reasoning models receive a fixed canvas. Finders keep the window's proportions.
export function canvas(mode: ReturnType<typeof executor>, width: number, height: number) {
  if (mode === "computer_use") return [1920, 1080];
  const scale = Math.min(1, 1920 / width, 1080 / height);
  return [Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale))];
}
export function effortFor(saved: Record<string, string>, engine: string, model: string, levels: string[]) {
  const level = saved[engine + "/" + model];
  return levels.includes(level) ? level : "";
}
export function migrate(saved: Record<string, unknown>) {
  const text = (...names: string[]) => names.map((n) => saved[n]).find((v): v is string => typeof v === "string") ?? "";
  const legacy = text("usrModel.mage");
  const medium = text("usrModel.medium", "usrModel.thorough", "usrModel.mage");
  return {
    "usrModel.holo": text("usrModel.holo", "usrModel.quick"),
    "usrModel.medium": medium,
    "usrReasons.medium": typeof saved["usrReasons.medium"] === "boolean" ? saved["usrReasons.medium"] : !!legacy && medium === legacy,
    usrEfforts: Object.fromEntries(Object.entries(saved.usrEfforts ?? {}).filter(([, v]) => typeof v === "string")) as Record<string, string>,
  };
}
