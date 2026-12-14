export interface Permissions {
  supported: boolean;
  automation: boolean;
  notepad: Record<string, unknown> | null;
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
