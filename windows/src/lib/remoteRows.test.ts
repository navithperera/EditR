import { expect, it } from "vitest";
import { remoteRows } from "./remoteRows";

it("distinguishes a cleared search from no matches and hides stale results", () => {
  const notes = [{ path: "a" }, { path: "b" }];
  expect(remoteRows(notes, null, false)).toEqual(notes);
  expect(remoteRows(notes, [], false)).toEqual([]);
  expect(remoteRows(notes, ["b", "missing", "b"], false)).toEqual([notes[1]]);
  expect(remoteRows(notes, ["a"], true)).toEqual([]);
  expect(remoteRows(notes, null, true)).toEqual([]);
});
