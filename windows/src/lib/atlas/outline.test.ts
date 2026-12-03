import { describe, expect, it } from "vitest";
import { evidenceLine } from "./outline";

describe("provenance", () => {
  it("names you, the AI it came via, and its dates, as the Mac does", () => {
    expect(evidenceLine({ source: "user", captured: "2026-12-01", via: "Claude", effective: "2026-11-30" })).toBe(
      "You · via Claude · captured 2026-12-01 · happened 2026-11-30",
    );
    expect(evidenceLine({ source: "chatgpt", captured: "2026-12-02", learned: "2026-12-02" })).toBe(
      "chatgpt · captured 2026-12-02 · learned 2026-12-02",
    );
  });
});
