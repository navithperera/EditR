// Settings › Usage, as the Mac's UsageSettings (0.6.8): the plans each AI can be on, and how a
// limit's figures read. The readings come from src-tauri/src/ai/usage.rs.
export interface UsageWindow {
  used: number;
  resets?: number | null;
}
export interface UsageReading {
  fiveHour?: UsageWindow | null;
  weekly?: UsageWindow | null;
  seen: number;
  plan?: string | null;
  others?: Record<string, UsageWindow>;
}

export const planTitles: Record<string, string> = {
  unknown: "Not set",
  claudePro: "Pro",
  claudeMax5: "Max 5×",
  claudeMax20: "Max 20×",
  claudeTeam: "Team or Enterprise",
  chatgptFree: "Free",
  chatgptPlus: "Plus",
  chatgptPro: "Pro",
  chatgptBusiness: "Business, Enterprise or Edu",
  geminiFree: "Free",
  geminiPro: "Google AI Pro",
  geminiUltra: "Google AI Ultra",
  apiKey: "API key (pay as you go)",
};

export function planChoices(kind: string): string[] {
  if (kind === "claude") return ["unknown", "claudePro", "claudeMax5", "claudeMax20", "claudeTeam", "apiKey"];
  if (kind === "codex") return ["unknown", "chatgptFree", "chatgptPlus", "chatgptPro", "chatgptBusiness", "apiKey"];
  return ["unknown", "geminiFree", "geminiPro", "geminiUltra", "apiKey"];
}

/** The plan chosen in Settings, or else the one the AI reported. */
export function planOf(chosen: string | undefined, reading: UsageReading | undefined): string {
  return chosen && chosen !== "unknown" ? chosen : (reading?.plan ?? "unknown");
}

/** "in 3 hours", "2 days ago": a time in seconds since 1970, from `now` in milliseconds. */
export function relative(seconds: number, now = Date.now()): string {
  const diff = seconds - now / 1000;
  const format = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });
  const steps: [Intl.RelativeTimeFormatUnit, number][] = [
    ["day", 86400],
    ["hour", 3600],
    ["minute", 60],
  ];
  for (const [unit, size] of steps) if (Math.abs(diff) >= size) return format.format(Math.round(diff / size), unit);
  return format.format(Math.round(diff), "second");
}

/** When a limit resets, or that it has since. */
export function resetsText(window: UsageWindow, now = Date.now()): string {
  if (!window.resets) return "";
  return window.resets * 1000 > now ? `Resets ${relative(window.resets, now)}` : "Has reset since";
}

export const percent = (used: number) => `${Math.round(used * 100)}%`;
