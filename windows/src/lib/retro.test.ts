import { expect, it } from "vitest";
import { pixels, reader, segments, spectrum } from "./retro";

it("keeps the reader on its 21 by 18 grid", () => {
  expect(reader).toHaveLength(18);
  for (const row of reader) expect(row).toMatch(/^[ bckwyor]{21}$/);
});

it("moves one square per beat and returns to the start after eight beats", () => {
  for (const writing of [true, false]) {
    for (let beat = 0; beat < 8; beat++) {
      const cells = pixels(beat, writing);
      expect(cells[beat].fill).toBe(spectrum[0]);
      expect(cells.filter((cell) => spectrum.includes(cell.fill))).toHaveLength(6);
      expect(cells).toEqual(pixels(beat + 8, writing));
    }
  }
});

it("only fills complete segments of measured work", () => {
  const filled = (done: number, total: number) => segments(done, total, 80).filter((c) => spectrum.includes(c)).length;
  expect(filled(0, 0)).toBe(0);
  expect(filled(0, 100)).toBe(0);
  expect(filled(59, 100)).toBe(5);
  expect(filled(99, 100)).toBe(9);
  expect(filled(100, 100)).toBe(10);
});
