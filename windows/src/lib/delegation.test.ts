import { expect, it } from "vitest";
import { validCrew, delegation, paceIndex, sharing } from "./delegation";
it("keeps local and cloud hand-offs separate", () => {
  const finder = { key: "local", fast: true, effort: "high" };
  expect(delegation("direct", 4, "sonnet", finder)).toEqual({ mode: "direct" });
  expect(delegation("hybrid", 0, "sonnet", finder)).toEqual({ mode: "hybrid", pace: 0, finder });
  expect(delegation("tandem", 4, "haiku", finder)).toEqual({ mode: "tandem", pace: 4, worker: "haiku" });
  expect(sharing("hybrid", "codex")).toContain("stay on this PC");
  expect(sharing("tandem", "codex")).toContain("Codex");
});
it("uses Balanced for invalid saved paces", () => {
  for (const invalid of [-1, 1.5, 5, NaN]) expect(paceIndex(invalid)).toBe(2);
  for (let n = 0; n < 5; n++) expect(paceIndex(n)).toBe(n);
});
it("requires a bounded roster with unambiguous worker names", () => {
  const worker = { kind: "local" as const, name: "Reader", effort: "" };
  expect(validCrew([worker])).toBe(true);
  expect(validCrew([worker, { ...worker, name: " reader " }])).toBe(false);
  expect(validCrew([{ ...worker, name: " " }])).toBe(false);
  expect(validCrew(Array.from({ length: 7 }, (_, i) => ({ ...worker, name: "Seat " + i })))).toBe(false);
  expect(delegation("crew", 1, "haiku", { key: "", fast: false, effort: "" }, [worker])).toMatchObject({ workers: [worker] });
});
