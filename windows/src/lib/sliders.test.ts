import { expect, it } from "vitest";
import { fillOf } from "./sliders";

it("fills a slider up to its value", () => {
  expect(fillOf({ min: "0", max: "4", value: "1" })).toBe(0.25);
  expect(fillOf({ min: "0.5", max: "3", value: "3" })).toBe(1);
  expect(fillOf({ min: "", max: "", value: "50" })).toBe(0.5);
  expect(fillOf({ min: "1", max: "1", value: "1" })).toBe(0);
  expect(fillOf({ min: "0", max: "10", value: "-3" })).toBe(0);
});
