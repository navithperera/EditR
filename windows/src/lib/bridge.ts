// The window's way to the app's Rust side (windows/src-tauri/src/lib.rs).
import { invoke } from "@tauri-apps/api/core";

/** Run one engine command and return its data. Rejects with the engine's message. */
export function engine<T>(args: string[], input?: string): Promise<T> {
  return invoke<T>("engine", { args, input: input ?? null });
}

export const enginePath = () => invoke<string>("engine_path");
export const loadSettings = () => invoke<Record<string, unknown>>("settings_load");
export const saveSettings = (settings: Record<string, unknown>) => invoke<void>("settings_save", { settings });
export const googleDrive = () => invoke<string | null>("google_drive");
export const system = () => invoke<{ accent: number | null; mica: boolean }>("system");
/** `dark` is null for the System appearance, so the window follows Windows' own light or dark mode. */
export const windowStyle = (native: boolean, dark: boolean | null) => invoke<void>("window_style", { native, dark });
export const watch = (path: string | null) => invoke<void>("watch", { path });
export const tray = (shown: boolean, tooltip: string) => invoke<void>("tray", { shown, tooltip });
export const openMain = () => invoke<void>("open_main");
export const panelFit = (height: number) => invoke<void>("panel_fit", { height });
export const quitCancel = () => invoke<void>("quit_cancel");
export const quit = () => invoke<void>("quit");

/** An engine or bridge error as one readable line. */
export function message(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return String(error);
}
