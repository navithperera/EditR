// The memory map: a radial layout with you at the centre, then categories, branches and memories
// outward. A port of MapLayout in macos/EditR/Views/MemoryMap.swift, from `map read`'s nodes.

/** One node of the memory map, as the engine builds it from the vault's Markdown. */
export interface MapNode {
  name: string;
  statements: { path: string; section: string; sub: string | null; count: number }[];
  notes: { path: string; title: string; kind: string; placed: boolean }[];
  children: MapNode[];
}

export type MapKind =
  | { type: "root" }
  | { type: "branch"; path: string[] }
  | { type: "note"; note: MapNode["notes"][number]; path: string[] }
  | { type: "statements"; group: MapNode["statements"][number]; path: string[] };

export interface MapItem {
  kind: MapKind;
  label: string;
  depth: number;
  angle: number;
  parent: number | null;
  category: number;
  count: number;
}

const weight = (n: MapNode): number =>
  Math.max(1, n.statements.length + n.notes.length + n.children.map(weight).reduce((a, b) => a + b, 0));

export function mapLayout(nodes: MapNode[]): { items: MapItem[]; depth: number } {
  const items: MapItem[] = [{ kind: { type: "root" }, label: "You", depth: 0, angle: 0, parent: null, category: -1, count: 0 }];
  let deepest = 1;
  const place = (node: MapNode, path: string[], depth: number, from: number, to: number, parent: number, category: number) => {
    deepest = Math.max(deepest, depth + 1);
    const count = node.statements.reduce((sum, g) => sum + g.count, 0) + node.notes.length;
    items.push({ kind: { type: "branch", path }, label: node.name, depth, angle: (from + to) / 2, parent, category, count });
    const me = items.length - 1;
    const leaves = node.statements.length + node.notes.length;
    const total = leaves + node.children.map(weight).reduce((a, b) => a + b, 0);
    let at = from;
    const step = (to - from) / Math.max(total, 1);
    for (const group of node.statements) {
      // The branch already names the topic, so the bubble only says how much it holds.
      items.push({
        kind: { type: "statements", group, path },
        label: `${group.count} ${group.count === 1 ? "memory" : "memories"}`,
        depth: depth + 1,
        angle: at + step / 2,
        parent: me,
        category,
        count: group.count,
      });
      at += step;
    }
    for (const note of node.notes) {
      items.push({ kind: { type: "note", note, path }, label: note.title, depth: depth + 1, angle: at + step / 2, parent: me, category, count: 1 });
      at += step;
    }
    for (const child of node.children) {
      const span = step * weight(child);
      place(child, [...path, child.name], depth + 1, at, at + span, me, category);
      at += span;
    }
  };
  const total = nodes.map(weight).reduce((a, b) => a + b, 0);
  let start = -Math.PI / 2;
  nodes.forEach((node, c) => {
    // Each category gets a slice proportional to how much it holds, with a small gap.
    const span = (2 * Math.PI * weight(node)) / Math.max(total, 1);
    place(node, [node.name], 1, start + span * 0.04, start + span * 0.96, 0, c);
    start += span;
  });
  return { items, depth: deepest };
}

/** Every branch path in the map, for Move to Branch's suggestions. Preferences isn't a branch. */
export function branchPaths(nodes: MapNode[]): string[] {
  const walk = (n: MapNode, prefix: string[]): string[] => {
    const path = [...prefix, n.name];
    return [path.join(" / "), ...n.children.flatMap((c) => walk(c, path))];
  };
  return nodes.filter((n) => n.name !== "Preferences").flatMap((n) => walk(n, []));
}

/** Distinct hues in order, so neighbouring categories never share a colour family (the Mac's). */
export const palette = ["#ff2d55", "#ff9500", "#ffcc00", "#34c759", "#007aff", "#af52de", "#30b0c7", "#ff3b30", "#5856d6", "#a2845e", "#00c7be"];
