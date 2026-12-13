import { expect, it } from "vitest";
import { canvas, effortFor, executor, matches, migrate, pickModel } from "./models";

it("keeps parameter counts separate from quantization and model versions", () => {
  const fast = "org/Holo-3.1-0.8B-4bit";
  expect(matches("fast", fast)).toBe(true);
  expect(matches("medium", fast)).toBe(false);
  expect(matches("medium", "holo3.1-14b")).toBe(false);
  expect(matches("medium", "holo3.1-4B-Q4_K_M")).toBe(true);
  expect(matches("fast", "different-0.8b")).toBe(false);
});
it("never silently replaces a missing choice or uses a text-only model", () => {
  const model = { key: "holo-3.1-4b", type: "llm", size_bytes: 12, loaded_instances: [], capabilities: { vision: true } };
  expect(pickModel([model], "medium", "")).toBe(model);
  expect(pickModel([model], "medium", "gone")).toBeUndefined();
  expect(pickModel([{ ...model, capabilities: null }], "medium", "")).toBeUndefined();
  expect(pickModel([model], "fast", model.key)).toBe(model);
});
it("allows the legacy canvas only for custom Medium reasoners", () => {
  expect(executor("fast", "custom", true)).toBe("finder");
  expect(executor("medium", "Holo-3.1-4b", true)).toBe("finder");
  expect(executor("medium", "custom", false)).toBe("finder");
  expect(canvas(executor("medium", "custom", true), 900, 1800)).toEqual([1920, 1080]);
  expect(canvas("finder", 900, 1800)).toEqual([540, 1080]);
});
it("honours old choices without resurrecting an explicitly cleared choice", () => {
  const old = { "usrModel.quick": "a", "usrModel.mage": "b" };
  expect(migrate(old)).toMatchObject({ "usrModel.holo": "a", "usrModel.medium": "b", "usrReasons.medium": true });
  expect(migrate({ ...old, "usrModel.medium": "" })["usrModel.medium"]).toBe("");
  expect(migrate({ ...old, "usrModel.thorough": "c" })["usrModel.medium"]).toBe("c");
});
it("stores only supported effort for the given engine and model", () => {
  const saved = { "codex/x": "high", "lmstudio/x": "low" };
  expect(effortFor(saved, "codex", "x", ["high"])).toBe("high");
  expect(effortFor(saved, "codex", "x", ["low"])).toBe("");
  expect(effortFor(saved, "lmstudio", "x", ["low"])).toBe("low");
  expect(effortFor(saved, "codex", "y", ["high"])).toBe("");
});
