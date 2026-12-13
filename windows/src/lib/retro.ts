// Artwork and timing from Retro.swift. Keep the spectrum out of text and status colours.
export const spectrum = ["#ffbe00", "#ff9b00", "#ff7900", "#ff5229", "#e93621", "#c91825"];

export const reader = [
  "        bbbbbb       ",
  "      bbbbbbbbc      ",
  "     bbbcccccccc     ",
  "    bbbccwwcckkk     ",
  "   bbbccwwkkwkkkkkkk ",
  "   bbcccywwwwkkkk    ",
  "   bbbbyyyyyy        ",
  "  bbbccoyyyyo        ",
  "  bbcccooyyyo        ",
  " bbcbbbooooy         ",
  " bbccboorro          ",
  "bbbbb rrro           ",
  "bb    k  k           ",
  "   kkkkk   kkkkk     ",
  "  kwwwwwkkkwwwwwk    ",
  "  rkkkwwwkwwwkkkr    ",
  "  rrrrkkkkkkkrrrr    ",
  "      rrrrrrr        ",
];

const path = [0, 1, 2, 5, 8, 7, 6, 3];

export function pixels(beat: number, writing: boolean) {
  return path.map((cell, i) => {
    const age = (beat + 8 - i) % 8;
    return {
      x: writing ? i * 5 : (cell % 3) * 6,
      y: writing ? (age < 3 ? Math.abs(age - 1) * 4 : 8) : Math.floor(cell / 3) * 6,
      fill: spectrum[age] ?? "var(--hairline)",
    };
  });
}

export function segments(done: number, total: number, width: number) {
  const n = Math.max(1, Math.floor(width / 8));
  return Array.from({ length: n }, (_, i) =>
    total > 0 && (i + 1) * total <= done * n ? spectrum[Math.floor((i * 6) / n)] : "var(--hairline)",
  );
}
