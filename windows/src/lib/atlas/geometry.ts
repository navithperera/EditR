// The Memory Atlas's layout, camera and Orbit momentum: a port of AtlasGeometry, AtlasCamera and
// OrbitCoast in macos/EditR/Views/AtlasPlot.swift, with the same numbers, so the atlas looks the
// same on both computers. Layout runs once per change; only projection runs per frame.
import type { AtlasSection, NoteRow } from "../types";

export type Layout = "Orbit" | "Canopy" | "Clusters" | "Map" | "List";
export type V3 = [number, number, number];

export const layouts: { value: Layout; label: string; icon: string; hint: string }[] = [
  { value: "Orbit", label: "Orbit", icon: "globe", hint: "Drag to rotate · Pinch or use the zoom buttons · Click a memory to select it" },
  { value: "Canopy", label: "Canopy", icon: "tree", hint: "Each branch grows from the memory it links to · Drag to pan · Click to select" },
  { value: "Clusters", label: "Clusters", icon: "clusters", hint: "Grouped by memory type · Drag to pan · Click a memory to select it" },
  { value: "Map", label: "Map", icon: "brain", hint: "Your memories as categories and branches · Drag to pan · Click to rename, move or edit" },
  { value: "List", label: "List", icon: "list", hint: "Every memory by kind, with the map's categories first · Click a memory to select it" },
];

export function layoutOf(value: string): Layout {
  return layouts.find((l) => l.value === value)?.value ?? "Orbit";
}

/** Memory kinds in the Mac's order (MemoryKind.all), and their names. */
export const kinds = ["profile", "project", "knowledge", "journal"];
export const kindNames: Record<string, string> = {
  profile: "Profile",
  project: "Projects",
  knowledge: "Knowledge",
  journal: "Journal",
};
export const kindName = (kind: string) => kindNames[kind] ?? (kind ? kind[0].toUpperCase() + kind.slice(1) : "Other");
const kindOrder = (kind: string) => {
  const i = kinds.indexOf(kind);
  return i < 0 ? kinds.length : i;
};

const add = (a: V3, b: V3): V3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const scale = (a: V3, k: number): V3 => [a[0] * k, a[1] * k, a[2] * k];
export const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const length = (a: V3) => Math.sqrt(dot(a, a));
export const normalize = (a: V3): V3 => scale(a, 1 / length(a));

/** One drawn connection per pair of memories. `forward` means `a` links to `b`. */
export interface Link {
  a: number;
  b: number;
  forward: boolean;
  backward: boolean;
  tree: boolean;
}
/** A folder, memory type or shelf. `extent` is a radius (x) or half-size (x, y). */
export interface Region {
  name: string;
  members: number[];
  center: V3;
  extent: [number, number];
}
/** A topic section drawn as a small branch attached to its note. */
export interface Branch {
  note: number;
  heading: string;
  count: number;
  point: V3;
}

export interface Geometry {
  layout: Layout;
  points: V3[];
  links: Link[];
  degree: number[];
  neighbours: number[][];
  folders: Region[];
  clusters: Region[];
  roots: number[];
  shelf: Region | null;
  vault: V3;
  branches: Branch[];
}

const folderOf = (path: string) => {
  const i = path.lastIndexOf("/");
  return i < 0 ? "" : path.slice(0, i);
};
const byString = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

export function fibonacci(i: number, n: number): V3 {
  const y = 1 - (2 * (i + 0.5)) / Math.max(n, 1);
  const r = Math.sqrt(Math.max(0, 1 - y * y));
  const a = i * Math.PI * (3 - Math.sqrt(5));
  return [r * Math.cos(a), y, r * Math.sin(a)];
}

/** Lay out notes (sorted by path, as the Mac sorts them) for one of the drawn views. */
export function arrange(notes: NoteRow[], raw: string[][], layout: Layout, sections: AtlasSection[] = []): Geometry {
  const n = notes.length;
  const index = new Map<string, number>();
  notes.forEach((note, i) => {
    if (!index.has(note.path)) index.set(note.path, i);
  });
  const list: Link[] = [];
  const pairs = new Map<string, number>();
  const degree = new Array<number>(n).fill(0);
  const neighbours = Array.from({ length: n }, () => [] as number[]);
  const outgoing = Array.from({ length: n }, () => [] as number[]);
  for (const pair of raw) {
    if (pair.length !== 2) continue;
    const s = index.get(pair[0]);
    const t = index.get(pair[1]);
    if (s === undefined || t === undefined || s === t) continue;
    const key = `${Math.min(s, t)}:${Math.max(s, t)}`;
    const k = pairs.get(key);
    if (k !== undefined) {
      if (list[k].a === s) list[k].forward = true;
      else list[k].backward = true;
    } else {
      pairs.set(key, list.length);
      list.push({ a: s, b: t, forward: true, backward: false, tree: false });
      degree[s] += 1;
      degree[t] += 1;
      neighbours[s].push(t);
      neighbours[t].push(s);
    }
    outgoing[s].push(t);
  }
  const rank = degree;
  const hubFirst = (a: number, b: number) => (rank[a] !== rank[b] ? rank[b] - rank[a] : a - b);
  const folders = notes.map((note) => folderOf(note.path));
  const locations: V3[] = Array.from({ length: n }, () => [0, 0, 0]);
  const clusters: Region[] = [];
  let roots: number[] = [];
  let shelf: Region | null = null;
  let vault: V3 = [0, -0.9, 0];
  const parent: (number | null)[] = new Array(n).fill(null);
  const group = (key: (i: number) => string) => {
    const groups = new Map<string, number[]>();
    for (let i = 0; i < n; i++) {
      const k = key(i);
      const members = groups.get(k);
      if (members) members.push(i);
      else groups.set(k, [i]);
    }
    return groups;
  };

  if (layout === "Orbit") {
    // Each folder claims the free sphere points nearest its anchor, so folders read as caps.
    const sphere = Array.from({ length: n }, (_, i) => fibonacci(i, n));
    const groups = group((i) => folders[i]);
    const names = [...groups.keys()].sort(byString);
    const taken = new Array<boolean>(n).fill(false);
    const bySize = [...names].sort((x, y) => {
      const a = groups.get(x)!.length;
      const b = groups.get(y)!.length;
      return a !== b ? b - a : byString(x, y);
    });
    for (const name of bySize) {
      const anchor = fibonacci(names.indexOf(name), names.length);
      const free = [...Array(n).keys()].filter((i) => !taken[i]).sort((x, y) => dot(sphere[y], anchor) - dot(sphere[x], anchor));
      const members = [...groups.get(name)!].sort(hubFirst);
      members.forEach((member, k) => {
        const slot = free[k];
        if (slot === undefined) return;
        locations[member] = sphere[slot];
        taken[slot] = true;
      });
    }
  } else if (layout === "Clusters" || layout === "Map" || layout === "List") {
    const groups = group((i) => notes[i].type);
    const types = [...groups.keys()].sort((a, b) => kindOrder(a) - kindOrder(b) || byString(a, b));
    const largest = Math.max(1, ...[...groups.values()].map((g) => g.length));
    const ring = types.length > 1 ? 0.55 : 0;
    const room = types.length > 1 ? ring * Math.sin(Math.PI / types.length) * 0.94 : 0.8;
    types.forEach((type, g) => {
      const members = [...groups.get(type)!].sort(hubFirst);
      const angle = (2 * Math.PI * g) / types.length - Math.PI / 2;
      const center: V3 = [ring * Math.cos(angle), ring * Math.sin(angle), 0];
      const radius = Math.min(room, 0.11 + 0.3 * Math.sqrt(members.length / largest));
      members.forEach((i, k) => {
        const r = members.length === 1 ? 0 : radius * 0.84 * Math.sqrt((k + 0.5) / members.length);
        const a = k * 2.399963;
        locations[i] = add(center, [r * Math.cos(a), r * Math.sin(a), 0]);
      });
      clusters.push({ name: type, members, center, extent: [radius, radius] });
    });
  } else {
    // Canopy. A link from a child to its parent forms a branch. Breadth-first search picks one parent.
    const children = Array.from({ length: n }, () => [] as number[]);
    const hasParent = new Array<boolean>(n).fill(false);
    for (let child = 0; child < n; child++) {
      for (const target of outgoing[child]) {
        children[target].push(child);
        hasParent[child] = true;
      }
    }
    const level = new Array<number>(n).fill(0);
    const seen = new Array<boolean>(n).fill(false);
    const order: number[] = [];
    const forest: number[] = [];
    const grow = (root: number) => {
      seen[root] = true;
      forest.push(root);
      const queue = [root];
      for (let head = 0; head < queue.length; head++) {
        const node = queue[head];
        order.push(node);
        for (const child of children[node]) {
          if (seen[child]) continue;
          seen[child] = true;
          parent[child] = node;
          level[child] = level[node] + 1;
          queue.push(child);
        }
      }
    };
    for (let i = 0; i < n; i++) if (!hasParent[i]) grow(i);
    for (let i = 0; i < n; i++) if (!seen[i]) grow(i);
    const kids = Array.from({ length: n }, () => [] as number[]);
    for (const node of order) {
      const p = parent[node];
      if (p !== null) kids[p].push(node);
    }
    const leaves = new Array<number>(n).fill(1);
    for (const node of [...order].reverse()) {
      if (kids[node].length) leaves[node] = kids[node].reduce((sum, k) => sum + leaves[k], 0);
    }
    // Memories with no links rest on a shelf. Linked roots stay in the canopy row.
    const trees = forest.filter((i) => kids[i].length > 0 || rank[i] > 0);
    const singles = forest.filter((i) => kids[i].length === 0 && rank[i] === 0);
    roots = trees;
    // Tidy tree: every leaf gets one slot; a parent sits above the middle of its leaves.
    const start = new Array<number>(n).fill(0);
    let cursor = 0;
    for (const root of trees) {
      start[root] = cursor;
      cursor += leaves[root] + 0.6;
    }
    for (const node of order) {
      if (!kids[node].length) continue;
      let next = start[node];
      for (const child of kids[node]) {
        start[child] = next;
        next += leaves[child];
      }
    }
    const width = Math.max(cursor - 0.6, 1);
    const unit = Math.min(1.9 / width, 0.34);
    const deepest = Math.max(0, ...order.filter((i) => parent[i] !== null).map((i) => level[i]));
    const perRow = singles.length === 0 ? 1 : Math.min(singles.length, Math.max(8, Math.ceil(Math.sqrt(singles.length * 4))));
    const rows = Math.ceil(singles.length / perRow);
    const shelfTop = trees.length === 0 ? 0 : deepest + 1.15;
    const span = singles.length === 0 ? deepest : shelfTop + Math.max(rows - 1, 0) * 0.55;
    const k = span === 0 ? 0 : Math.min(1.45 / span, 0.5);
    const top = -0.58 + (1.45 - span * k) / 2;
    vault = [0, Math.max(-0.94, top - 0.34), 0];
    for (const node of order) {
      if (parent[node] === null && !kids[node].length) continue;
      const center = start[node] + leaves[node] / 2;
      locations[node] = [(center - width / 2) * unit, top + level[node] * k, 0];
    }
    const shelfUnit = Math.min(1.9 / perRow, 0.22);
    singles.forEach((node, j) => {
      const row = Math.floor(j / perRow);
      const inRow = Math.min(perRow, singles.length - row * perRow);
      const x = ((j % perRow) - (inRow - 1) / 2) * shelfUnit;
      locations[node] = [x, top + (shelfTop + row * 0.55) * k, 0];
    });
    if (singles.length) {
      const y0 = top + shelfTop * k;
      const y1 = top + (shelfTop + (rows - 1) * 0.55) * k;
      shelf = { name: "Unbranched", members: singles, center: [0, (y0 + y1) / 2, 0], extent: [((perRow - 1) / 2) * shelfUnit, (y1 - y0) / 2] };
    }
    for (const link of list) {
      if (parent[link.a] === link.b || parent[link.b] === link.a) link.tree = true;
    }
  }

  const regions: Region[] = [];
  if (layout !== "Canopy") {
    for (const [name, members] of group((i) => folders[i])) {
      if (members.length <= 1 || !name || !(layout === "Orbit" || name.includes("/"))) continue;
      let c = scale(members.reduce<V3>((sum, i) => add(sum, locations[i]), [0, 0, 0]), 1 / members.length);
      if (layout === "Orbit") c = length(c) > 1e-6 ? normalize(c) : [0, -1, 0];
      regions.push({ name, members, center: c, extent: [0, 0] });
    }
    regions.sort((a, b) => byString(a.name, b.name));
  }

  // Branches fan out around their note, outward from the centre so they do not cover links.
  const branches: Branch[] = [];
  const bySource = new Map<string, AtlasSection[]>();
  for (const s of sections) {
    const items = bySource.get(s.path);
    if (items) items.push(s);
    else bySource.set(s.path, [s]);
  }
  for (const [path, items] of bySource) {
    const i = index.get(path);
    if (i === undefined) continue;
    const p = locations[i];
    const count = items.length;
    items.forEach((item, k) => {
      const spread = count === 1 ? 0 : k / (count - 1) - 0.5;
      let point: V3;
      if (layout === "Orbit") {
        // A ring in the sphere's tangent plane, pushed slightly outward.
        const normal: V3 = length(p) > 1e-6 ? normalize(p) : [0, 0, 1];
        const helper: V3 = Math.abs(normal[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0];
        const u = normalize(cross(normal, helper));
        const v = cross(normal, u);
        const angle = (2 * Math.PI * k) / Math.max(count, 1);
        const r = 0.13 + 0.01 * count;
        point = scale(normalize(add(normal, scale(add(scale(u, Math.cos(angle)), scale(v, Math.sin(angle))), r))), 1.06);
      } else if (layout === "Canopy") {
        point = add(p, [spread * Math.min(0.5, 0.07 * count), 0.13, 0]);
      } else {
        const out = Math.hypot(p[0], p[1]) > 1e-6 ? Math.atan2(p[1], p[0]) : -Math.PI / 2;
        const angle = out + spread * Math.min(Math.PI * 1.4, 0.45 * count);
        const r = 0.09 + 0.004 * count;
        point = add(p, [r * Math.cos(angle), r * Math.sin(angle), 0]);
      }
      branches.push({ note: i, heading: item.heading, count: item.count, point });
    });
  }

  return { layout, points: locations, links: list, degree, neighbours, folders: regions, clusters, roots, shelf, vault, branches };
}

/** Maps layout coordinates to the canvas. Orbit treats the pan as a rotation. */
export class Camera {
  width: number;
  height: number;
  layout: Layout;
  zoom: number;
  panX: number;
  panY: number;
  constructor(width: number, height: number, layout: Layout, zoom: number, panX: number, panY: number) {
    this.width = width;
    this.height = height;
    this.layout = layout;
    this.zoom = zoom;
    this.panX = panX;
    this.panY = panY;
  }
  get sphere() {
    return Math.min(this.width * 0.42, this.height * 0.4) * this.zoom;
  }
  get flat(): [number, number] {
    if (this.layout === "Canopy") return [this.width * 0.46 * this.zoom, this.height * 0.44 * this.zoom];
    const s = Math.min(this.width, this.height) * 0.47 * this.zoom;
    return [s, s];
  }
  get angles(): [number, number] {
    return [this.panX * 0.009 + 0.38, this.panY * 0.009 - 0.22];
  }
  /** Canvas x, y and, for Orbit, depth from -1 (back) to 1 (front). */
  project(v: V3): V3 {
    if (this.layout !== "Orbit") {
      const [sx, sy] = this.flat;
      return [this.width / 2 + v[0] * sx + this.panX, this.height / 2 + v[1] * sy + this.panY, 0];
    }
    const [a, b] = this.angles;
    const x = v[0] * Math.cos(a) + v[2] * Math.sin(a);
    const z = v[2] * Math.cos(a) - v[0] * Math.sin(a);
    const y = v[1] * Math.cos(b) - z * Math.sin(b);
    const depth = v[1] * Math.sin(b) + z * Math.cos(b);
    const p = 3.8 / (3.8 - depth);
    return [this.width / 2 + x * this.sphere * p, this.height / 2 + y * this.sphere * p, depth];
  }
}

/** The pan that turns Orbit so a memory faces you, from the current pan. */
export function facing(v: V3, camera: Camera): [number, number] {
  const [a0, b0] = camera.angles;
  const a = Math.atan2(-v[0], v[2]);
  const b = Math.atan2(v[1], Math.hypot(v[0], v[2]));
  const turn = (x: number) => x - 2 * Math.PI * Math.round(x / (2 * Math.PI));
  return [camera.panX + turn(a - a0) / 0.009, camera.panY + turn(b - b0) / 0.009];
}

/**
 * Orbit's spin after a drag: it starts at the drag's speed and slows under friction, as if the
 * globe had weight. Momentum, from 0.1 (light) to 1 (heavy), sets how long the spin takes to fade.
 */
export class OrbitCoast {
  /** A flick faster than this, in pixels a second, spins as if it were this fast. */
  static fastest = 3000;
  /** Slower than this and there's nothing to carry on: the pointer had stopped before letting go. */
  static slowest = 60;
  speedX: number;
  speedY: number;
  /** Seconds for the speed to fall to about a third. */
  fade: number;
  private constructor(x: number, y: number, momentum: number) {
    const clamp = (v: number) => Math.min(OrbitCoast.fastest, Math.max(-OrbitCoast.fastest, v));
    this.speedX = clamp(x);
    this.speedY = clamp(y);
    this.fade = 0.12 + Math.min(1, Math.max(0.1, momentum)) * 1.1;
  }
  static start(x: number, y: number, momentum: number): OrbitCoast | null {
    const coast = new OrbitCoast(x, y, momentum);
    return Math.hypot(coast.speedX, coast.speedY) > OrbitCoast.slowest ? coast : null;
  }
  get stopped() {
    return Math.hypot(this.speedX, this.speedY) < 8;
  }
  /** Moves on by `seconds` (a frame, at most 1/20 s so a stall can't fling it) and returns how far. */
  advance(seconds: number): [number, number] {
    const dt = Math.min(0.05, Math.max(0, seconds));
    const step: [number, number] = [this.speedX * dt, this.speedY * dt];
    const friction = Math.exp(-dt / this.fade);
    this.speedX *= friction;
    this.speedY *= friction;
    return step;
  }
}
