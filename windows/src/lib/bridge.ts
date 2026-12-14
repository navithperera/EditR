// The window's way to the app's Rust side (windows/src-tauri/src/lib.rs).
import { invoke } from "@tauri-apps/api/core";

/** Run one engine command and return its data. Rejects with the engine's message. */
export function engine<T>(args: string[], input?: string): Promise<T> {
  return invoke<T>("engine", { args, input: input ?? null });
}

export const enginePath = () => invoke<string>("engine_path");
export interface InterfaceFont {
  key: string;
  name: string;
}
export const interfaceFonts = () => invoke<InterfaceFont[]>("interface_fonts");
export const addFont = () => invoke<InterfaceFont | null>("add_font");
export const fontData = (key: string) => invoke<ArrayBuffer>("font_data", { key });
export const loadSettings = () => invoke<Record<string, unknown>>("settings_load");
export const saveSettings = (settings: Record<string, unknown>) => invoke<void>("settings_save", { settings });
export const googleDrive = () => invoke<string | null>("google_drive");
export const system = () => invoke<{ accent: number | null; mica: boolean }>("system");
/** `dark` is null for the System appearance, so the window follows Windows' own light or dark mode. */
export const windowStyle = (native: boolean, dark: boolean | null) => invoke<void>("window_style", { native, dark });
export const watch = (path: string | null) => invoke<void>("watch", { path });
export const tray = (shown: boolean, tooltip: string) => invoke<void>("tray", { shown, tooltip });
export const openMain = () => invoke<void>("open_main");
export const openOtherComputer = (id: string, name: string) => invoke<void>("open_other_computer", { id, name });
export const panelFit = (height: number) => invoke<void>("panel_fit", { height });
export const quitCancel = () => invoke<void>("quit_cancel");
export const quit = () => invoke<void>("quit");

// Devices: the companion server for phones and other computers (src-tauri/src/companion).
export interface DeviceRow {
  id: string;
  name: string;
  model: string;
  fingerprint: string;
  paired: string;
  lastSeen?: string;
  /** read, suggest or full. */
  changes: string;
  approve: boolean;
  chat: string;
  requests: string;
  computer?: string;
  /** "mac" for another computer. */
  kind?: string;
  connected: boolean;
  level: string;
}
export interface PairingState {
  code: string;
  expiresAt: number;
  link: string;
  /** The QR code, as SVG drawn by the Rust side. */
  qr: string;
  waiting: { name: string; model: string; number: string; computer: boolean } | null;
}
export interface LinkedComputer {
  id: string;
  name: string;
  fingerprint: string;
  hosts: string[];
  port: number;
  paired: string;
  online: boolean;
}
export interface NearbyComputer {
  name: string;
  host: string;
  port: number;
  fingerprint: string;
}
export interface CompanionStatus {
  enabled: boolean;
  listening: boolean;
  issue: string;
  name: string;
  port: number;
  fingerprint: string | null;
  devices: DeviceRow[];
  pairing: PairingState | null;
  network: {
    addresses: string[];
    remote: { address: string; tailscale: boolean }[];
    tailscale: string | null;
    /** A connected network Windows treats as public, when its firewall keeps phones out of EditR there. */
    public: string | null;
  };
  links: { links: LinkedComputer[]; sharing: string | null; nearby: NearbyComputer[]; number: string | null };
}
export interface CompanionContext {
  vaultId: string | null;
  vaultName: string | null;
  proposals: number;
  conflicts: number;
  levels: Record<string, string>;
  notesChanged: boolean;
  proposalsChanged: boolean;
}
export const companion = {
  status: () => invoke<CompanionStatus>("companion_status"),
  enable: (on: boolean) => invoke<void>("companion_enable", { on }),
  refresh: () => invoke<void>("companion_refresh"),
  sync: (context: CompanionContext) => invoke<void>("companion_sync", { context }),
  pair: () => invoke<string>("companion_pair"),
  pairEnd: () => invoke<void>("companion_pair_end"),
  pairConfirm: () => invoke<void>("companion_pair_confirm"),
  device: (id: string, changes: string | null, approve: boolean | null) => invoke<void>("companion_device", { id, changes, approve }),
  computer: (id: string, access: string) => invoke<void>("companion_computer", { id, access }),
  modes: (id: string, chat: string | null, requests: string | null) => invoke<void>("companion_modes", { id, chat, requests }),
  level: (id: string, level: string) => invoke<void>("companion_level", { id, level }),
  remove: (id: string) => invoke<void>("companion_remove", { id }),
  linkPair: (host: string, name: string | null, code: string) => invoke<LinkedComputer>("link_pair", { host, name, code }),
  linkForget: (id: string) => invoke<void>("link_forget", { id }),
  linkBrowse: (on: boolean) => invoke<void>("link_browse", { on }),
  linkCall: <T>(id: string, method: string, params: Record<string, unknown> = {}) => invoke<T>("link_call", { id, method, params }),
  linkNotes: (id: string, cap: string | null) => invoke<{ path: string; raw: string }[]>("link_notes", { id, cap }),
  linkShare: (id: string | null, closing: string | null = null) => invoke<void>("link_share", { id, closing }),
};

/** An engine or bridge error as one readable line. */
export function message(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return String(error);
}
