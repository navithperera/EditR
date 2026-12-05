import { describe, expect, it } from "vitest";
import { ago, band, budgetSummary, bytes, colourOf, councilSummary, levelName, localModelLabel, localModelPlace, lookOf, phiModel, sameAI } from "./chat";

describe("chat helpers", () => {
  it("colours known AIs as the Mac does and others from their name", () => {
    expect(colourOf("Claude Opus #2")).toBe("#ff9500");
    expect(colourOf("Codex")).toBe("#5856d6");
    expect(colourOf("Helper")).toBe(colourOf("helper"));
    expect(colourOf("Someone")).toMatch(/^#[0-9a-f]{6}$/);
  });

  it("picks avatars by name", () => {
    expect(lookOf("You")).toBe("owner");
    expect(lookOf("GPT-5 Codex")).toBe("chatgpt");
    expect(lookOf("Codex")).toBe("codex");
    expect(lookOf("Gemini Test")).toBe("gemini");
    expect(lookOf("agy")).toBe("antigravity");
    expect(lookOf("qwen3", true)).toBe("local");
    expect(lookOf("Helper")).toBe("other");
  });

  it("sums up the council's work", () => {
    const outcome = { answer: "", events: [], rounds: 1, leaders: ["Claude", "Codex"], tokens: 400, stoppedBy: "consensus", seconds: 3 };
    expect(councilSummary(outcome)).toBe("Led by Claude → Codex · 1 round · finished: everyone agreed · about 1k tokens");
  });

  it("names and sums up the budget like the council", () => {
    expect(levelName(0.4)).toBe("Light");
    expect(levelName(0.95)).toBe("Thorough");
    expect(band(0.5)).toBe(2);
    expect(budgetSummary({ mode: "simple", level: 0.4, rounds: 3, minutes: 4, tokens: 120000 })).toBe(
      "Up to 3 rounds · 6 min · about 178k tokens",
    );
    expect(budgetSummary({ mode: "rounds", level: 0.4, rounds: 1, minutes: 4, tokens: 120000 })).toBe("1 round");
    expect(budgetSummary({ mode: "usage", level: 0.4, rounds: 1, minutes: 4, tokens: 120000 })).toBe("About 120k tokens");
  });

  it("counts bytes and says how long ago", () => {
    expect(bytes("héllo")).toBe(6);
    expect(ago(3)).toBe("just now");
    expect(ago(150)).toBe("2 min ago");
  });
  it("matches a change's source to an AI's name", () => {
    expect(sameAI("Claude Opus #2", "claude-opus 2")).toBe(true);
    expect(sameAI("ChatGPT", "Claude")).toBe(false);
    expect(sameAI("!!", "??")).toBe(false);
  });
});

describe("local models", () => {
  it("say where each runs", () => {
    expect(localModelLabel(phiModel)).toBe("Phi-4-mini (EditR's AI on this PC)");
    expect(localModelLabel("ollama:llama3.2:latest")).toBe("Ollama: llama3.2");
    expect(localModelLabel("qwen/qwen3-8b")).toBe("LM Studio: qwen/qwen3-8b");
    expect(localModelPlace(phiModel)).toContain("Nothing leaves this PC");
    expect(localModelPlace("ollama:x")).toBe("Runs in Ollama on this PC.");
  });
});
