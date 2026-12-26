// The app's own settings, the Windows counterpart of the Mac's @AppStorage values, with the same
// keys. They're saved in app-settings.json by the Rust side and shared by the window and the
// tray panel.
import { migrate } from "./models";
import { listen } from "@tauri-apps/api/event";
import { loadSettings, saveSettings } from "./bridge";
import { styles, type Style } from "./theme";

export const defaults = {
  style: "native" as Style,
  appearance: "System" as "System" | "Daylight" | "Midnight",
  accentRGB: -1,
  /** Bloom's seed colour, kept apart from Native's accent as on the Mac 0.6.8. */
  bloomRGB: -1,
  folioSansHeadings: false,
  nativeInterfaceFont: "",
  folioInterfaceFont: "",
  bloomInterfaceFont: "",
  retroInterfaceFont: "",
  homeTiles: false,
  usrStopStyle: "both",
  usrPointer: true,
  usrPace: 2,
  /** Windows: "screen" (the whole screen, as on the Mac) or "notepad" (one Notepad window). */
  usrScope: "screen" as "screen" | "notepad",
  /** Same key as the Mac: AIs use allowed apps without asking. Send, Pay and Delete still ask. */
  usrAllowWithoutAsking: false,
  /** Go Live, hands-free (the Mac's keys): the AI that drives, and the mode it works in. */
  handsFreeKind: "claude",
  handsFreeModel: "haiku",
  handsFreeMode: "direct" as "direct" | "hybrid" | "tandem",
  /** Go Live's cloud executor in Tandem. */
  handsFreeWorker: "haiku" as "haiku" | "sonnet" | "codex" | "gemini",
  liveVoice: "",
  liveSpeed: 1,
  /** Settings › Voice, as on the Mac: hands-free (""), or hold Right Ctrl or Right Alt to talk. */
  liveTalkKey: "" as "" | "rightCtrl" | "rightAlt",
  /** Hands-free, only a voice clearly louder than the room starts Live. */
  liveNearVoiceOnly: true,
  /** How readily the microphone hears speech, 0 to 1. */
  micSensitivity: 0.5,
  /** Seconds of quiet before Live sends, 0.5 to 3. */
  livePause: 1.1,
  /** Dictation and Live with Windows speech recognition, which sends audio to Microsoft, instead
   * of Parakeet on this PC. Off unless the owner chooses it in Settings › Voice. */
  windowsSpeech: false,
  ...migrate({}),
  studioStartup: "",
  studioSetup: false,
  editorMode: "Edit" as "Edit" | "Split" | "Preview",
  editorFont: "Monospaced" as "Monospaced" | "System",
  editorSize: 14,
  settingsPane: "general",
  showInspector: true,
  /** Whether the sidebar is shown (the Mac's split view keeps this itself). */
  showSidebar: true,
  atlasLayout: "Orbit",
  atlasShowsLayoutPicker: true,
  atlasFolderGuides: true,
  atlasMomentumOn: true,
  atlasMomentum: 0.5,
  /** Windows adds this: whether Orbit follows the pointer or moves the other way. */
  atlasFollowsPointer: true,
  menuAtlasLayout: "Orbit",
  // The Other Computer screen lets AIs here read the linked computer's memories while open.
  otherMacSharesWithAIs: true,
  companionEnabled: false,
  chatsStartOnAir: false,
  /** Set once the owner has finished or skipped Connect your AI apps. */
  connectAIsSeen: false,
  /** Settings › Usage: the plan chosen for each AI, by claude, codex and gemini. */
  usagePlans: {} as Record<string, string>,
  /** Solo, Group or Council: the mode new chats start in, as on the Mac. */
  chatDefaultMode: "solo" as "solo" | "group" | "council",
  /** Solo's effort slider, lowest first, at most five; empty follows the AIs on this PC. */
  chatLevels: [] as { kind: string; model: string; effort: string }[],
  /** The stop new Solo chats start on. */
  chatLevelStart: 1,
  aiWebSearchDefault: true,
  chatShowsAIs: true,
  /** Explain every AI permission request as it arrives. */
  explainAutomatically: false,
  /** Connected apps may ask the owner's AIs a question (ask_ai). Off unless turned on. */
  asksFromApps: false,
  /** Apps whose questions run without asking first, by the name each gives itself. */
  askAllowedApps: [] as string[],
};
export type Prefs = typeof defaults;

/** Settings read from disk, with anything missing or of the wrong type set to its default. */
export function sanitize(saved: Record<string, unknown>): Prefs {
  const out = { ...defaults } as Record<string, unknown>;
  for (const [key, fallback] of Object.entries(defaults)) {
    const value = saved[key];
    if (value !== undefined && typeof value === typeof fallback) out[key] = value;
  }
  // Dusk was removed in 0.5.6. It was mostly dark, so anyone who chose it gets Midnight.
  if (saved.appearance === "Dusk") out.appearance = "Midnight";
  if (!["System", "Daylight", "Midnight"].includes(out.appearance as string)) out.appearance = "System";
  if (!styles.some(({ id }) => id === out.style)) out.style = "native";
  Object.assign(out, migrate(saved));
  // Bloom starts from the colour chosen before it had its own.
  if (saved.bloomRGB === undefined && typeof saved.accentRGB === "number") out.bloomRGB = saved.accentRGB;
  return out as Prefs;
}

/** The setting that holds a style's colour: Bloom's seed or everyone else's accent. */
export function accentKey(style: string): "bloomRGB" | "accentRGB" {
  return style === "bloom" ? "bloomRGB" : "accentRGB";
}

class PrefStore {
  values = $state<Prefs>({ ...defaults });
  #timer: ReturnType<typeof setTimeout> | undefined;

  async load() {
    this.values = sanitize(await loadSettings());
    // The other window (main or tray panel) saved a change.
    await listen<Record<string, unknown>>("settings-changed", (event) => {
      this.values = sanitize(event.payload);
    });
  }

  set<K extends keyof Prefs>(key: K, value: Prefs[K]) {
    if (this.values[key] === value) return;
    this.values[key] = value;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => void saveSettings({ ...this.values }), 250);
  }
}

export const prefs = new PrefStore();
