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
