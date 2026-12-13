// Search results contain paths only. Never show the full list while waiting for a match.
export function remoteRows<T extends { path: string }>(notes: T[], hits: string[] | null, unavailable: boolean): T[] {
  if (unavailable) return [];
  if (hits === null) return notes;
  const paths = new Set(hits);
  return notes.filter((note) => paths.has(note.path));
}
