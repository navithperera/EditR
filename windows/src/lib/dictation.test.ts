import { describe, expect, it } from "vitest";
import { withSpeech } from "./dictation.svelte";

describe("withSpeech", () => {
  it("adds what was heard after what was typed", () => {
    expect(withSpeech("", "Hello there")).toBe("Hello there");
    expect(withSpeech("@Claude ", "what do you think?")).toBe("@Claude what do you think?");
    expect(withSpeech("Typed", "")).toBe("Typed");
  });
});
