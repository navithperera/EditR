import { expect, test } from "vitest";
import { phoneAccess } from "./computer";

test("phone control needs chat posting and an explicit grant", () => {
  for (const value of [undefined, "", "unknown"]) expect(phoneAccess(value, "post")).toBe("off");
  expect(phoneAccess("control", "read")).toBe("off");
  expect(phoneAccess("control", "post")).toBe("control");
  expect(phoneAccess("watch", "off")).toBe("watch");
});
