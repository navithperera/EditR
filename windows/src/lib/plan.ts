export type Step =
  | { kind: "open" | "type" | "waitFor"; value: string }
  | { kind: "keys"; value: string[] }
  | { kind: "click"; value: [string, string, number] }
  | { kind: "scroll" | "until"; value: [number, string] }
  | { kind: "wait"; value: number };
export interface Plan { steps: Step[]; done: string }
export function describe(step: Step) {
  switch (step.kind) {
    case "open": return "Activate " + step.value;
    case "type": return "Type " + JSON.stringify(step.value);
    case "waitFor": return "Wait for " + step.value;
    case "keys": return "Press " + step.value.join(" + ");
    case "wait": return "Wait " + step.value / 1000 + " s";
    case "click": return (step.value[2] === 2 ? "Double-click " : step.value[1] === "right" ? "Right-click " : "Click ") + step.value[0];
    case "scroll":
    case "until": return "Scroll " + (step.value[0] < 0 ? "up" : "down") +
      (step.value[1] ? (step.kind === "until" ? " until " : " in ") + step.value[1] : "");
  }
}

export function needsFocus(steps: Step[]) {
  return steps.some((s) => s.kind === "scroll" ? !!s.value[1] : !["wait", "waitFor", "until"].includes(s.kind));
}
