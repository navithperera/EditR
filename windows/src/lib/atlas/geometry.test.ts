import { describe, expect, it } from "vitest";
import type { NoteRow } from "../types";
import { arrange, Camera, dot, facing, fibonacci, OrbitCoast } from "./geometry";
import { branchPaths, mapLayout, type MapNode } from "./map";

const note = (path: string, type: string): NoteRow => ({ path, title: path, type, updated: "", summary: "", tags: "" });
const notes = [
  note("journal/2026-12-01.md", "journal"),
  note("knowledge/bread.md", "knowledge"),
  note("knowledge/sourdough.md", "knowledge"),
  note("profile/core.md", "profile"),
  note("projects/garden.md", "project"),
];
const links = [
  ["knowledge/sourdough.md", "knowledge/bread.md"],
  ["projects/garden.md", "knowledge/sourdough.md"],
  ["knowledge/bread.md", "knowledge/sourdough.md"],
  ["projects/garden.md", "missing.md"],
];

describe("arrange", () => {
  it("joins links both ways into one drawn link per pair", () => {
    const g = arrange(notes, links, "Clusters");
    expect(g.links).toHaveLength(2);
    const bread = g.links.find((l) => l.a === 2 && l.b === 1)!;
    expect(bread.forward && bread.backward).toBe(true);
    expect(g.degree).toEqual([0, 1, 2, 0, 1]);
  });

  it("puts Orbit's memories on the unit sphere, one point each", () => {
    const g = arrange(notes, links, "Orbit");
    for (const p of g.points) expect(Math.hypot(...p)).toBeCloseTo(1, 6);
    expect(new Set(g.points.map((p) => p.join())).size).toBe(notes.length);
    // Folders with more than one memory get a hub on the sphere.
    expect(g.folders.map((f) => f.name)).toEqual(["knowledge"]);
  });

  it("groups Clusters by kind in the Mac's order", () => {
    const g = arrange(notes, links, "Clusters");
    expect(g.clusters.map((c) => c.name)).toEqual(["profile", "project", "knowledge", "journal"]);
    // The first cluster sits at the top of the ring.
    expect(g.clusters[0].center[1]).toBeCloseTo(-0.55, 6);
  });

  it("grows Canopy branches from the memory they link to and shelves the rest", () => {
    const g = arrange(notes, links, "Canopy");
    expect(g.shelf?.members.sort()).toEqual([0, 3]);
    expect(g.links.filter((l) => l.tree)).toHaveLength(2);
    // A parent sits above its child.
    const [bread, sourdough, garden] = [1, 2, 4].map((i) => g.points[i][1]);
    expect(Math.min(bread, sourdough)).toBeLessThan(garden);
  });

  it("attaches sections to their note", () => {
    const g = arrange(notes, [], "Orbit", [
      { path: "profile/core.md", heading: "Work", count: 2 },
      { path: "profile/core.md", heading: "Home", count: 1 },
    ]);
    expect(g.branches.map((b) => b.heading)).toEqual(["Work", "Home"]);
    for (const b of g.branches) expect(Math.hypot(...b.point)).toBeCloseTo(1.06, 6);
  });
});

describe("camera", () => {
  it("projects flat views around the centre, panned", () => {
    const cam = new Camera(400, 300, "Clusters", 1, 10, -5);
    expect(cam.project([0, 0, 0])).toEqual([210, 145, 0]);
  });

  it("turns Orbit so a memory faces you", () => {
    const v = fibonacci(3, 10);
    const cam = new Camera(400, 400, "Orbit", 1, 0, 0);
    const [x, y] = facing(v, cam);
    const turned = new Camera(400, 400, "Orbit", 1, x, y);
    const p = turned.project(v);
    expect(p[0]).toBeCloseTo(200, 3);
    expect(p[1]).toBeCloseTo(200, 3);
    expect(p[2]).toBeCloseTo(1, 6);
    expect(dot(v, v)).toBeCloseTo(1, 6);
  });
});

describe("Orbit momentum", () => {
  it("ignores a pointer that had stopped, and caps a wild flick", () => {
    expect(OrbitCoast.start(20, 10, 0.5)).toBeNull();
    const coast = OrbitCoast.start(9000, 0, 0.5)!;
    expect(coast.speedX).toBe(3000);
  });

  it("slows to a stop, later when heavier", () => {
    const run = (momentum: number) => {
      const coast = OrbitCoast.start(1000, 0, momentum)!;
      let frames = 0;
      while (!coast.stopped) {
        coast.advance(1 / 60);
        frames++;
      }
      return frames;
    };
    expect(run(1)).toBeGreaterThan(run(0.1));
  });

  it("never moves far on a stalled frame", () => {
    const coast = OrbitCoast.start(3000, 0, 1)!;
    expect(coast.advance(2)[0]).toBeCloseTo(150, 6);
  });
});

describe("map", () => {
  const nodes: MapNode[] = [
    {
      name: "Academics",
      statements: [],
      notes: [{ path: "knowledge/bread.md", title: "Bread", kind: "knowledge", placed: true }],
      children: [{ name: "MSc", statements: [], notes: [{ path: "projects/garden.md", title: "Garden", kind: "project", placed: true }], children: [] }],
    },
    { name: "Preferences", statements: [{ path: "profile/preferences.md", section: "", sub: null, count: 3 }], notes: [], children: [] },
  ];

  it("lays out you, categories, branches and memories outward", () => {
    const { items, depth } = mapLayout(nodes);
    expect(items[0].label).toBe("You");
    expect(items.filter((i) => i.depth === 1).map((i) => i.label)).toEqual(["Academics", "Preferences"]);
    expect(items.find((i) => i.label === "3 memories")?.depth).toBe(2);
    expect(depth).toBe(3);
  });

  it("suggests every branch but Preferences for Move to Branch", () => {
    expect(branchPaths(nodes)).toEqual(["Academics", "Academics / MSc"]);
  });
});
