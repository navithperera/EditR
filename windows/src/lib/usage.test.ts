import { expect, it } from "vitest";
import { percent, planChoices, planOf, relative, resetsText } from "./usage";

it("offers each AI's plans and prefers the one chosen", () => {
  expect(planChoices("codex")).toContain("chatgptPlus");
  expect(planChoices("gemini").at(-1)).toBe("apiKey");
  expect(planOf("claudeMax5", { seen: 0, plan: "claudePro" })).toBe("claudeMax5");
  expect(planOf("unknown", { seen: 0, plan: "chatgptPro" })).toBe("chatgptPro");
  expect(planOf(undefined, undefined)).toBe("unknown");
});

it("words a limit's figures", () => {
  const now = Date.parse("2026-12-14T12:00:00Z");
  expect(relative(now / 1000 + 3 * 3600, now)).toMatch(/3 hours/);
  expect(relative(now / 1000 - 2 * 86400, now)).toMatch(/2 days ago/);
  expect(resetsText({ used: 0.5, resets: now / 1000 + 600 }, now)).toMatch(/^Resets in 10 minutes/);
  expect(resetsText({ used: 0.5, resets: now / 1000 - 1 }, now)).toBe("Has reset since");
  expect(resetsText({ used: 0.5 }, now)).toBe("");
  expect(percent(0.426)).toBe("43%");
});
