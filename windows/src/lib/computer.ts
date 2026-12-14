export interface Permissions {
  supported: boolean;
  automation: boolean;
  notepad: Record<string, unknown> | null;
  /** The monitor EditR is on, as a whole-screen target. */
  screen?: Record<string, unknown> | null;
}

export type Scope = "screen" | "notepad";

/** The target a task approves: the whole screen or the one Notepad window. */
export function targetFor(info: Permissions | undefined, scope: Scope) {
  return (scope === "notepad" ? info?.notepad : info?.screen) ?? null;
}

export interface Approval {
  id: string;
  image: string;
  app?: string;
  full: boolean;
  confirm: boolean;
  grant: boolean;
  open?: boolean;
  point?: [number, number];
}

/** The bubble's heading and detail for an approval, in the Mac's words. */
export function approvalText(a: Approval): { title: string; detail: string } {
  const app = a.app || "Notepad";
  if (a.open) return { title: `Allow AIs to open ${app}?`, detail: "Click and scroll in it, for this action or this chat." };
  if (a.confirm) return { title: `Review this action in ${app}`, detail: "This kind of action asks every time." };
  return {
    title: `Allow AIs to use ${app}?`,
    detail: a.full ? "Click, scroll and type in it." : "Click and scroll in it.",
  };
}

export interface Preview {
  picture: string;
  text: string;
}

export function stillCurrent(before: Permissions, after: Permissions): boolean {
  return !!before.notepad && after.supported && JSON.stringify(before.notepad) === JSON.stringify(after.notepad);
}

export const stopStyles = {
  both: "Stop button and shortcut",
  clickableHint: "Shortcut you can click",
  button: "Stop button only",
  hint: "Shortcut only",
};

export function stopControls(style: string) {
  return {
    button: style !== "hint" && style !== "clickableHint",
    hint: style !== "button",
    clickable: style === "clickableHint",
  };
}

export function phoneAccess(level: string | undefined, chat: string) {
  if (level === "watch") return "watch";
  return level === "control" && chat === "post" ? "control" : "off";
}

export interface DirectInfo {
  phoneMode?: "direct" | "hybrid" | "tandem" | "crew" | "off" | null;
  room: string;
  title: string;
  drivers: { name: string; kind: string; model: string; efforts?: string[] }[];
  log: string | null;
}

export function chooseDriver(info: DirectInfo, selected: string) {
  return info.drivers.find((d) => d.name === selected) ?? info.drivers[0];
}
