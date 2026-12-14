<script lang="ts">
  // Orbit, Canopy and Clusters, drawn on a canvas: a port of AtlasPlot in
  // macos/EditR/Views/AtlasPlot.swift with the same layout, sizes, colours and label rules.
  // Drag to rotate (Orbit) or pan, scroll or pinch to zoom, click a memory to select it.
  import { onDestroy } from "svelte";
  import type { NoteRow } from "../../lib/types";
  import { Camera, facing, OrbitCoast, type Branch, type Geometry, type V3 } from "../../lib/atlas/geometry";
  import { contains, fit, intersects, kindRGB, readPaint, rgba, rounded, Velocity, type Box, type Paint } from "../../lib/atlas/paint";
  import { look } from "../../lib/look.svelte";
  import { prefs } from "../../lib/prefs.svelte";

  let {
    notes,
    graph,
    folderGuides,
    selection,
    select,
    openSection,
    zoom = $bindable(1),
    label = "Memory Atlas",
  }: {
    notes: NoteRow[];
    graph: Geometry;
    folderGuides: boolean;
    selection: string | null;
    select: (path: string | null) => void;
    openSection: (path: string, heading: string) => void;
    zoom?: number;
    label?: string;
  } = $props();

  let canvas: HTMLCanvasElement | undefined = $state();
  let width = $state(0);
  let height = $state(0);
  let panX = $state(0);
  let panY = $state(0);
  let hover = $state<number | null>(null);
  let dragging = $state(false);
  let paint = $state<Paint | null>(null);
  /** The memory last clicked here, so selecting it doesn't also swing the globe to it. */
  let tapped: string | null = null;
  let tween = 0;
  let coastFrame = 0;
  const velocity = new Velocity();
  const reduceMotion = matchMedia("(prefers-reduced-motion: reduce)");

  const orbit = $derived(graph.layout === "Orbit");
  const camera = () => new Camera(width, height, graph.layout, zoom, panX, panY);

  // Colours follow the style, appearance and accent.
  $effect(() => {
    void [prefs.values.style, prefs.values.appearance, prefs.values.accentRGB, prefs.values.bloomRGB, look.accent, look.dark];
    if (canvas) paint = readPaint(canvas, look.dark);
  });

  $effect(() => {
    const element = canvas;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => {
      width = entry.contentRect.width;
      height = entry.contentRect.height;
    });
    observer.observe(element);
    return () => observer.disconnect();
  });

  // Redraw on the next frame whenever anything drawn changes.
  let pending = 0;
  $effect(() => {
    void [width, height, panX, panY, zoom, hover, selection, graph, notes, paint, folderGuides];
    if (!pending) pending = requestAnimationFrame(() => ((pending = 0), draw()));
  });

  onDestroy(() => {
    cancelAnimationFrame(pending);
    cancelAnimationFrame(tween);
    cancelAnimationFrame(coastFrame);
  });

  // A memory chosen elsewhere (the sidebar, a link) is brought into view.
  $effect(() => {
    const value = selection;
    if (!value || value === tapped) return;
    const i = notes.findIndex((n) => n.path === value);
    if (i >= 0 && width > 0) focus(i);
  });

  $effect(() => {
    void graph.layout;
    stopCoast();
  });

  // Not passive, so zooming doesn't also scroll what's around the atlas.
  $effect(() => {
    const element = canvas;
    if (!element) return;
    element.addEventListener("wheel", wheel, { passive: false });
    return () => element.removeEventListener("wheel", wheel);
  });

  interface Frame {
    points: [number, number][];
    depth: number[];
    radius: number[];
  }

  function frame(cam: Camera, selected: number | null): Frame {
    const n = notes.length;
    const base = n <= 60 ? 6.5 : n <= 250 ? 5.0 : n <= 600 ? 3.6 : 2.8;
    const growth = n <= 250 ? 1.1 : n <= 600 ? 0.7 : 0.45;
    const f: Frame = { points: [], depth: [], radius: [] };
    graph.points.forEach((v, i) => {
      const p = cam.project(v);
      f.points.push([p[0], p[1]]);
      f.depth.push(p[2]);
      let r = base + Math.min(3.5, Math.sqrt(graph.degree[i]) * growth);
      if (orbit) r *= 0.8 + 0.2 * p[2];
      if (i === selected) r += 2.5;
      f.radius.push(r);
    });
    return f;
  }

  function nearest(x: number, y: number): number | null {
    const f = frame(camera(), null);
    let best: number | null = null;
    let score = Infinity;
    f.points.forEach(([px, py], i) => {
      const d = Math.hypot(px - x, py - y);
      if (d > Math.max(10, f.radius[i] + 6)) return;
      const s = d - f.depth[i] * 4;
      if (s < score) ((score = s), (best = i));
    });
    return best;
  }

  const visibleBranch = (branch: Branch) =>
    branch.note < notes.length && (notes[branch.note].path === selection || (selection === null && graph.branches.length <= 16));

  // MARK: Pointer

  let start: { x: number; y: number; panX: number; panY: number; id: number } | null = null;
  let moved = false;
  /** Orbit's drag direction: with the pointer (natural) or the other way, like scrolling a page. */
  const way = () => (orbit && !prefs.values.atlasFollowsPointer ? -1 : 1);

  function down(event: PointerEvent) {
    if (event.button !== 0) return;
    stopCoast();
    cancelAnimationFrame(tween);
    start = { x: event.clientX, y: event.clientY, panX, panY, id: event.pointerId };
    moved = false;
    velocity.clear();
    velocity.add(event.timeStamp, event.clientX, event.clientY);
    canvas?.setPointerCapture(event.pointerId);
  }

  function move(event: PointerEvent) {
    const rect = canvas!.getBoundingClientRect();
    if (!start) {
      const hit = nearest(event.clientX - rect.left, event.clientY - rect.top);
      if (hit !== hover) hover = hit;
      return;
    }
    const dx = event.clientX - start.x;
    const dy = event.clientY - start.y;
    if (!moved && Math.hypot(dx, dy) < 3) return;
    moved = true;
    dragging = true;
    panX = start.panX + way() * dx;
    panY = start.panY + way() * dy;
    velocity.add(event.timeStamp, event.clientX, event.clientY);
  }

  function up(event: PointerEvent) {
    if (!start) return;
    const rect = canvas!.getBoundingClientRect();
    canvas?.releasePointerCapture(start.id);
    start = null;
    dragging = false;
    if (!moved) {
      tap(event.clientX - rect.left, event.clientY - rect.top);
      return;
    }
    if (orbit) {
      const [vx, vy] = velocity.get(event.timeStamp);
      spin(way() * vx, way() * vy);
    }
  }

  function tap(x: number, y: number) {
    stopCoast();
    const cam = camera();
    const hit = nearest(x, y);
    if (hit === null) {
      let best: Branch | null = null;
      let distance = Infinity;
      for (const branch of graph.branches) {
        if (!visibleBranch(branch)) continue;
        const p = cam.project(branch.point);
        const d = Math.hypot(p[0] - x, p[1] - y);
        if (d < distance) ((distance = d), (best = branch));
      }
      if (best && distance <= 11) {
        openSection(notes[best.note].path, best.heading);
        return;
      }
    }
    const path = hit === null ? null : (notes[hit]?.path ?? null);
    tapped = path;
    select(path);
  }

  function wheel(event: WheelEvent) {
    event.preventDefault();
    // A touchpad pinch arrives as a wheel event with Ctrl held; both zoom.
    const factor = Math.exp(-event.deltaY * (event.ctrlKey ? 0.01 : 0.0015));
    zoom = Math.min(12, Math.max(0.35, zoom * factor));
  }

  /** Bring a memory into view: rotate it to the front, or pan to it. */
  function focus(i: number) {
    const cam = camera();
    const v = graph.points[i];
    if (!v) return;
    let target: [number, number];
    if (orbit) {
      target = facing(v, cam);
    } else {
      const p = cam.project(v);
      const inner = { x: width * 0.2, y: height * 0.2, w: width * 0.6, h: height * 0.6 };
      if (contains(inner, { x: p[0], y: p[1], w: 0, h: 0 })) return;
      const [sx, sy] = cam.flat;
      target = [-v[0] * sx, -v[1] * sy];
    }
    cancelAnimationFrame(tween);
    stopCoast();
    if (reduceMotion.matches) {
      [panX, panY] = target;
      return;
    }
    const from: [number, number] = [panX, panY];
    const began = performance.now();
    const step = (now: number) => {
      const t = Math.min(1, (now - began) / 252);
      const eased = 1 - Math.pow(1 - t, 3);
      panX = from[0] + (target[0] - from[0]) * eased;
      panY = from[1] + (target[1] - from[1]) * eased;
      if (t < 1) tween = requestAnimationFrame(step);
    };
    tween = requestAnimationFrame(step);
  }

  /** Momentum: let go of Orbit mid-drag and it keeps turning, slowing to a stop. */
  function spin(vx: number, vy: number) {
    stopCoast();
    if (!prefs.values.atlasMomentumOn || reduceMotion.matches) return;
    const coast = OrbitCoast.start(vx, vy, prefs.values.atlasMomentum);
    if (!coast) return;
    let last = performance.now();
    const step = (now: number) => {
      const [dx, dy] = coast.advance((now - last) / 1000);
      last = now;
      panX += dx;
      panY += dy;
      if (!coast.stopped) coastFrame = requestAnimationFrame(step);
    };
    coastFrame = requestAnimationFrame(step);
  }

  function stopCoast() {
    cancelAnimationFrame(coastFrame);
    coastFrame = 0;
  }

  // MARK: Drawing

  const font = (size: number, weight: number) => `${weight} ${size}px ${paint!.font}`;

  function draw() {
    if (!canvas || !paint || width <= 0 || height <= 0) return;
    const ctx = fit(canvas, width, height);
    if (!ctx || !notes.length || graph.points.length !== notes.length) return;
    const cam = camera();
    const selected = selection === null ? null : notes.findIndex((n) => n.path === selection);
    const sel = selected !== null && selected >= 0 ? selected : null;
    const f = frame(cam, sel);
    const focusSet = new Set(sel === null ? [] : [...graph.neighbours[sel], sel]);
    let occupied: Box[] = [];
    if (graph.layout === "Orbit") drawSphere(ctx, cam);
    else if (graph.layout === "Canopy") drawTrunk(ctx, cam, f);
    else occupied = drawClusters(ctx, cam);
    if (folderGuides) occupied.push(...drawFolders(ctx, cam, f, sel));
    if (orbit) {
      drawLinks(ctx, cam, f, sel, false);
      drawNodes(ctx, f, sel, focusSet, false);
      drawLinks(ctx, cam, f, sel, true);
      drawNodes(ctx, f, sel, focusSet, true);
    } else {
      drawLinks(ctx, cam, f, sel, null);
      drawNodes(ctx, f, sel, focusSet, null);
    }
    // Labels avoid visible memories, not only other labels. Dimmed memories do not block them.
    f.points.forEach(([x, y], i) => {
      if ((orbit && f.depth[i] <= -0.05) || (sel !== null && !focusSet.has(i))) return;
      const r = f.radius[i] + 1;
      occupied.push({ x: x - r, y: y - r, w: 2 * r, h: 2 * r });
    });
    for (const branch of graph.branches) {
      if (!visibleBranch(branch)) continue;
      const p = cam.project(branch.point);
      const [nx, ny] = f.points[branch.note];
      ctx.setLineDash([2, 2]);
      ctx.strokeStyle = rgba(paint.accent, 0.62);
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(nx, ny);
      ctx.lineTo(p[0], p[1]);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.fillStyle = rgba(paint.accent);
      rounded(ctx, { x: p[0] - 3, y: p[1] - 3, w: 6, h: 6 }, 2);
      ctx.fill();
      ctx.font = font(10, 500);
      const w = ctx.measureText(branch.heading).width;
      const box = { x: p[0] + 6, y: p[1] - 7, w, h: 14 };
      if (!occupied.some((o) => intersects(o, box))) {
        ctx.fillStyle = rgba(paint.text);
        ctx.textBaseline = "middle";
        ctx.textAlign = "left";
        ctx.fillText(branch.heading, box.x, p[1]);
        occupied.push(box);
      }
    }
    drawLabels(ctx, cam, f, sel, focusSet, occupied);
  }

  function drawSphere(ctx: CanvasRenderingContext2D, cam: Camera) {
    const p = paint!;
    const cx = width / 2;
    const cy = height / 2;
    const radius = cam.sphere * 1.038;
    const dark = p.dark;
    const fill = ctx.createRadialGradient(cx - radius * 0.35, cy - radius * 0.45, 0, cx - radius * 0.35, cy - radius * 0.45, radius * 1.6);
    fill.addColorStop(0, rgba(p.accent, dark ? 0.1 : 0.04));
    fill.addColorStop(0.5, rgba(p.accent, dark ? 0.16 : 0.09));
    fill.addColorStop(1, rgba(p.accent, dark ? 0.26 : 0.18));
    ctx.fillStyle = fill;
    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, Math.PI * 2);
    ctx.fill();
    const front = new Path2D();
    const back = new Path2D();
    for (let ring = 0; ring < 11; ring++) {
      let last: V3 | null = null;
      for (let step = 0; step <= 72; step++) {
        const angle = (step * 2 * Math.PI) / 72;
        const lat = ring < 6 ? angle : ((ring - 8) * Math.PI) / 6;
        const lon = ring < 6 ? (ring * Math.PI) / 6 : angle;
        const q = cam.project([Math.cos(lat) * Math.cos(lon), Math.sin(lat), Math.cos(lat) * Math.sin(lon)]);
        if (last) {
          const path = last[2] + q[2] >= 0 ? front : back;
          path.moveTo(last[0], last[1]);
          path.lineTo(q[0], q[1]);
        }
        last = q;
      }
    }
    ctx.lineWidth = 0.6;
    ctx.strokeStyle = rgba(p.accent, dark ? 0.07 : 0.06);
    ctx.stroke(back);
    ctx.lineWidth = 0.7;
    ctx.strokeStyle = rgba(p.accent, dark ? 0.2 : 0.15);
    ctx.stroke(front);
    ctx.lineWidth = 1;
    ctx.strokeStyle = rgba(p.accent, dark ? 0.42 : 0.32);
    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, Math.PI * 2);
    ctx.stroke();
  }

  /** Draws a halo and title per memory type. Returns the title boxes. */
  function drawClusters(ctx: CanvasRenderingContext2D, cam: Camera): Box[] {
    const p = paint!;
    const titles: Box[] = [];
    for (const region of graph.clusters) {
      const c = cam.project(region.center);
      const r = region.extent[0] * cam.flat[0] + 10;
      const kind = kindRGB(p, region.name);
      ctx.beginPath();
      ctx.arc(c[0], c[1], r, 0, Math.PI * 2);
      ctx.fillStyle = rgba(kind, p.dark ? 0.11 : 0.07);
      ctx.fill();
      ctx.lineWidth = 1;
      ctx.strokeStyle = rgba(kind, p.dark ? 0.38 : 0.28);
      ctx.stroke();
      const title = `${kindTitle(region.name)} · ${region.members.length}`;
      ctx.font = font(11, 600);
      ctx.fillStyle = rgba(kind);
      ctx.textAlign = "center";
      ctx.textBaseline = "bottom";
      ctx.fillText(title, c[0], c[1] - r - 5);
      const w = ctx.measureText(title).width;
      titles.push({ x: c[0] - w / 2 - 4, y: c[1] - r - 5 - 16, w: w + 8, h: 18 });
    }
    return titles;
  }

  const kindTitle = (kind: string) =>
    ({ profile: "Profile", project: "Projects", knowledge: "Knowledge", journal: "Journal" })[kind] ?? kind;

  function drawTrunk(ctx: CanvasRenderingContext2D, cam: Camera, f: Frame) {
    const p = paint!;
    const v = cam.project(graph.vault);
    const [rx, ry] = [v[0], v[1]];
    ctx.setLineDash([3, 4]);
    ctx.lineCap = "round";
    ctx.lineWidth = 1;
    ctx.strokeStyle = rgba(p.secondary, graph.roots.length > 40 ? 0.22 : 0.4);
    ctx.beginPath();
    for (const i of graph.roots) {
      const [px, py] = f.points[i];
      ctx.moveTo(rx, ry + 11);
      ctx.bezierCurveTo(rx, (ry + py) / 2, px, (ry + py) / 2, px, py - f.radius[i]);
    }
    ctx.stroke();
    if (graph.shelf) {
      const c = cam.project(graph.shelf.center);
      const half = [graph.shelf.extent[0] * cam.flat[0] + 18, graph.shelf.extent[1] * cam.flat[1] + 16];
      const box = { x: c[0] - half[0], y: c[1] - half[1], w: 2 * half[0], h: 2 * half[1] };
      ctx.setLineDash([]);
      rounded(ctx, box, 14);
      ctx.fillStyle = rgba(p.text, 0.035);
      ctx.fill();
      ctx.setLineDash([4, 4]);
      ctx.strokeStyle = rgba(p.text, 0.12);
      ctx.stroke();
      ctx.font = font(10.5, 600);
      ctx.fillStyle = rgba(p.secondary);
      ctx.textAlign = "left";
      ctx.textBaseline = "bottom";
      ctx.fillText(`Not yet linked · ${graph.shelf.members.length}`, box.x + 10, box.y - 4);
      if (!graph.roots.length) {
        ctx.strokeStyle = rgba(p.secondary, 0.4);
        ctx.setLineDash([3, 4]);
        ctx.beginPath();
        ctx.moveTo(rx, ry + 11);
        ctx.lineTo(rx, box.y - 18);
        ctx.stroke();
      }
    }
    ctx.setLineDash([]);
    const badge = { x: rx - 34, y: ry - 11, w: 68, h: 22 };
    rounded(ctx, badge, 11);
    ctx.fillStyle = rgba(p.surface);
    ctx.fill();
    ctx.fillStyle = rgba(p.accent, 0.14);
    ctx.fill();
    ctx.strokeStyle = rgba(p.accent, 0.55);
    ctx.lineWidth = 1;
    ctx.stroke();
    ctx.font = font(11, 600);
    ctx.fillStyle = rgba(p.accent);
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText("Vault", rx, ry);
  }

  /** Dotted spokes join memories that share a folder. Returns the label boxes it drew. */
  function drawFolders(ctx: CanvasRenderingContext2D, cam: Camera, f: Frame, selected: number | null): Box[] {
    const p = paint!;
    const spokes = new Path2D();
    const hubs: { x: number; y: number; name: string }[] = [];
    for (const region of graph.folders) {
      const c = region.center;
      const hub = cam.project(orbit ? [c[0] * 1.17, c[1] * 1.17, c[2] * 1.17] : c);
      if (orbit && hub[2] < -0.2) continue;
      // Orbit folders can span a hemisphere, so spokes appear only for the selection's folder.
      const spoked = region.members.length <= 48 && (!orbit || region.members.includes(selected ?? -1));
      if (spoked) {
        for (const i of region.members) {
          if (orbit && f.depth[i] <= -0.3) continue;
          spokes.moveTo(hub[0], hub[1]);
          spokes.lineTo(f.points[i][0], f.points[i][1]);
        }
      }
      const name = region.name.slice(region.name.lastIndexOf("/") + 1);
      hubs.push({ x: hub[0], y: hub[1], name: name.charAt(0).toUpperCase() + name.slice(1) });
    }
    ctx.setLineDash([1.5, 3.5]);
    ctx.lineCap = "round";
    ctx.lineWidth = 0.9;
    ctx.strokeStyle = rgba(p.secondary, 0.32);
    ctx.stroke(spokes);
    ctx.setLineDash([]);
    const boxes: Box[] = [];
    ctx.font = font(10, 600);
    for (const hub of hubs) {
      const w = ctx.measureText(hub.name).width;
      const box = { x: hub.x - w / 2 - 6, y: hub.y - 9, w: w + 12, h: 18 };
      if (boxes.some((b) => intersects(b, box))) continue;
      rounded(ctx, box, 9);
      ctx.fillStyle = rgba(p.surface, 0.9);
      ctx.fill();
      ctx.lineWidth = 0.75;
      ctx.strokeStyle = rgba(p.secondary, 0.3);
      ctx.stroke();
      ctx.fillStyle = rgba(p.secondary);
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(hub.name, hub.x, hub.y);
      boxes.push(box);
    }
    return boxes;
  }

  function drawLinks(ctx: CanvasRenderingContext2D, cam: Camera, f: Frame, selected: number | null, front: boolean | null) {
    const p = paint!;
    const quiet = new Path2D();
    const quietHeads = new Path2D();
    const lit = new Path2D();
    const litHeads = new Path2D();
    const arrows = graph.links.length <= 320;
    const head = (path: Path2D, node: number, dx: number, dy: number) => {
      const length = Math.hypot(dx, dy);
      if (length <= 0.001) return;
      const [ux, uy] = [dx / length, dy / length];
      const size = notes.length > 250 ? 5 : 7;
      const [cx, cy] = f.points[node];
      const tip = [cx - ux * (f.radius[node] + 1.5), cy - uy * (f.radius[node] + 1.5)];
      const base = [tip[0] - ux * size, tip[1] - uy * size];
      path.moveTo(tip[0], tip[1]);
      path.lineTo(base[0] - uy * size * 0.5, base[1] + ux * size * 0.5);
      path.lineTo(base[0] + uy * size * 0.5, base[1] - ux * size * 0.5);
      path.closePath();
    };
    for (const link of graph.links) {
      const { a, b } = link;
      const emphasised = (selected !== null && (a === selected || b === selected)) || (hover !== null && (a === hover || b === hover));
      const line = new Path2D();
      let drew = false;
      let intoA = [0, 0];
      let intoB = [0, 0];
      const [pa, pb] = [f.points[a], f.points[b]];
      if (graph.layout === "Orbit") {
        // Follow the great circle so links hug the sphere instead of cutting through it.
        const [va, vb] = [graph.points[a], graph.points[b]];
        const omega = Math.acos(Math.max(-1, Math.min(1, va[0] * vb[0] + va[1] * vb[1] + va[2] * vb[2])));
        const steps = Math.max(2, Math.floor(omega * 9));
        const arc: V3[] = [];
        for (let s = 0; s <= steps; s++) {
          const t = s / steps;
          let v: V3;
          if (Math.sin(omega) < 1e-4) {
            const m: V3 = [va[0] + (vb[0] - va[0]) * t, va[1] + (vb[1] - va[1]) * t + 1e-3, va[2] + (vb[2] - va[2]) * t];
            const l = Math.hypot(...m);
            v = [m[0] / l, m[1] / l, m[2] / l];
          } else {
            const k1 = Math.sin((1 - t) * omega) / Math.sin(omega);
            const k2 = Math.sin(t * omega) / Math.sin(omega);
            v = [k1 * va[0] + k2 * vb[0], k1 * va[1] + k2 * vb[1], k1 * va[2] + k2 * vb[2]];
          }
          arc.push(cam.project([v[0] * 1.01, v[1] * 1.01, v[2] * 1.01]));
        }
        for (let s = 1; s <= steps; s++) {
          if (front !== null && (arc[s - 1][2] + arc[s][2] >= 0) !== front) continue;
          line.moveTo(arc[s - 1][0], arc[s - 1][1]);
          line.lineTo(arc[s][0], arc[s][1]);
          drew = true;
        }
        intoB = [arc[steps][0] - arc[steps - 1][0], arc[steps][1] - arc[steps - 1][1]];
        intoA = [arc[0][0] - arc[1][0], arc[0][1] - arc[1][1]];
      } else if (graph.layout === "Canopy" && link.tree) {
        const mid = (pa[1] + pb[1]) / 2;
        line.moveTo(pa[0], pa[1]);
        line.bezierCurveTo(pa[0], mid, pb[0], mid, pb[0], pb[1]);
        drew = true;
        intoB = [pb[0] - pb[0], pb[1] - mid];
        intoA = [pa[0] - pa[0], pa[1] - mid];
      } else {
        // A gentle bow keeps crossing links apart and shows direction clearly.
        const bow = graph.layout === "Canopy" ? 0.22 : 0.12;
        const cx = (pa[0] + pb[0]) / 2 - (pb[1] - pa[1]) * bow;
        const cy = (pa[1] + pb[1]) / 2 + (pb[0] - pa[0]) * bow;
        line.moveTo(pa[0], pa[1]);
        line.quadraticCurveTo(cx, cy, pb[0], pb[1]);
        drew = true;
        intoB = [pb[0] - cx, pb[1] - cy];
        intoA = [pa[0] - cx, pa[1] - cy];
      }
      if (!drew) continue;
      (emphasised ? lit : quiet).addPath(line);
      if (!(arrows || emphasised) || Math.hypot(pb[0] - pa[0], pb[1] - pa[1]) <= 24) continue;
      const ends: [number, number[], boolean][] = [
        [b, intoB, link.forward],
        [a, intoA, link.backward],
      ];
      for (const [node, along, wanted] of ends) {
        if (!wanted || (front !== null && f.depth[node] >= 0 !== front)) continue;
        head(emphasised ? litHeads : quietHeads, node, along[0], along[1]);
      }
    }
    // Dense vaults fade quiet links so structure and selection still read.
    const density = Math.max(0.2, Math.min(1, 260 / Math.max(graph.links.length, 1)));
    let strength = (selected === null ? (p.dark ? 0.66 : 0.58) : 0.14) * density;
    if (front === false) strength *= 0.35;
    ctx.lineCap = "round";
    ctx.lineWidth = notes.length > 250 ? 0.9 : 1.35;
    ctx.strokeStyle = rgba(p.accent, strength);
    ctx.stroke(quiet);
    ctx.fillStyle = rgba(p.accent, strength);
    ctx.fill(quietHeads);
    ctx.lineWidth = 6;
    ctx.strokeStyle = rgba(p.accent, front === false ? 0.06 : 0.2);
    ctx.stroke(lit);
    ctx.lineWidth = 2.2;
    ctx.strokeStyle = rgba(p.accent, front === false ? 0.45 : 1);
    ctx.stroke(lit);
    ctx.fillStyle = rgba(p.accent, front === false ? 0.45 : 1);
    ctx.fill(litHeads);
  }

  function drawNodes(ctx: CanvasRenderingContext2D, f: Frame, selected: number | null, focusSet: Set<number>, front: boolean | null) {
    const p = paint!;
    const order = f.points
      .map((_, i) => i)
      .filter((i) => {
        const [x, y] = f.points[i];
        return (front === null || f.depth[i] >= 0 === front) && x > -24 && y > -24 && x < width + 24 && y < height + 24;
      })
      .sort((a, b) => f.depth[a] - f.depth[b]);
    for (const i of order) {
      const [x, y] = f.points[i];
      const r = f.radius[i];
      const dimmed = selected !== null && !focusSet.has(i);
      let strength = dimmed ? 0.3 : 1;
      if (orbit) strength *= 0.6 + (0.4 * (f.depth[i] + 1)) / 2;
      if (i === selected) {
        ctx.beginPath();
        ctx.arc(x, y, r + 8, 0, Math.PI * 2);
        ctx.fillStyle = rgba(p.accent, 0.2);
        ctx.fill();
        ctx.beginPath();
        ctx.arc(x, y, r + 3.5, 0, Math.PI * 2);
        ctx.lineWidth = 2;
        ctx.strokeStyle = rgba(p.accent);
        ctx.stroke();
      } else if (i === hover) {
        ctx.beginPath();
        ctx.arc(x, y, r + 3, 0, Math.PI * 2);
        ctx.lineWidth = 1.5;
        ctx.strokeStyle = rgba(p.accent, 0.75);
        ctx.stroke();
      }
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.fillStyle = rgba(kindRGB(p, notes[i].type), strength);
      ctx.fill();
      ctx.lineWidth = r > 4 ? 1.5 : 1;
      ctx.strokeStyle = rgba(p.surface, dimmed ? 0.5 : 0.95);
      ctx.stroke();
    }
  }

  function drawLabels(ctx: CanvasRenderingContext2D, cam: Camera, f: Frame, selected: number | null, focusSet: Set<number>, occupied: Box[]) {
    const p = paint!;
    const bounds = { x: 0, y: 0, w: width, h: height };
    const budget = notes.length <= 40 ? notes.length : Math.min(70, 18 + Math.floor(cam.zoom * 14));
    let drawn = 0;
    const rest = f.points
      .map((_, i) => i)
      .filter((i) => {
        const [x, y] = f.points[i];
        return (
          i !== selected &&
          i !== hover &&
          (selected === null || focusSet.has(i)) &&
          (!orbit || f.depth[i] > -0.05) &&
          x >= 0 &&
          y >= 0 &&
          x <= width &&
          y <= height
        );
      })
      .sort((a, b) => graph.degree[b] - graph.degree[a] || f.depth[b] - f.depth[a] || a - b);
    const first = [selected, hover === selected ? null : hover].filter((i): i is number => i !== null);
    for (const i of [...first, ...rest]) {
      const important = i === selected || i === hover;
      if (!important && drawn >= budget) break;
      const full = notes[i].title;
      const title = full.length > 30 ? full.slice(0, 29) + "…" : full;
      ctx.font = font(important ? 11.5 : 10.5, important ? 600 : 500);
      const tw = ctx.measureText(title).width;
      const [x, y] = f.points[i];
      const r = f.radius[i] + (i === selected ? 6 : 4);
      const w = tw + 12;
      const h = 18;
      const options: Box[] = [
        { x: x - w / 2, y: y + r, w, h },
        { x: x + r, y: y - h / 2, w, h },
        { x: x - r - w, y: y - h / 2, w, h },
        { x: x - w / 2, y: y - r - h, w, h },
      ];
      const candidates = i === selected ? options : [...options.slice(1), options[0]];
      let chosen = candidates.find((box) => contains(bounds, box) && !occupied.some((o) => intersects(o, box)));
      if (!chosen && important) {
        const box = candidates[0];
        chosen = {
          ...box,
          x: box.x + Math.min(Math.max(0, 4 - box.x), width - 4 - (box.x + box.w)),
          y: box.y + Math.min(Math.max(0, 4 - box.y), height - 4 - (box.y + box.h)),
        };
      }
      if (!chosen) continue;
      rounded(ctx, chosen, h / 2);
      ctx.fillStyle = rgba(p.surface, important ? 0.96 : 0.84);
      ctx.fill();
      if (i === selected) {
        ctx.lineWidth = 1.2;
        ctx.strokeStyle = rgba(p.accent);
        ctx.stroke();
      } else if (important) {
        ctx.lineWidth = 0.75;
        ctx.strokeStyle = rgba(p.secondary, 0.35);
        ctx.stroke();
      }
      ctx.fillStyle = rgba(p.text);
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(title, chosen.x + chosen.w / 2, chosen.y + chosen.h / 2 + 0.5);
      occupied.push({ x: chosen.x - 2, y: chosen.y - 1, w: chosen.w + 4, h: chosen.h + 2 });
      drawn++;
    }
  }

  const selectedTitle = $derived(notes.find((n) => n.path === selection)?.title ?? "");
</script>

<canvas
  bind:this={canvas}
  class:grab={!dragging && hover === null}
  class:grabbing={dragging}
  class:link={!dragging && hover !== null}
 
  aria-label="{label}, {graph.layout} view, {notes.length} memories, {graph.links.length} connections{selectedTitle ? `, ${selectedTitle} selected` : ''}"
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onpointerleave={() => !start && (hover = null)}
></canvas>

<style>
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    touch-action: none;
  }
  .grab {
    cursor: grab;
  }
  .grabbing {
    cursor: grabbing;
  }
  .link {
    cursor: pointer;
  }
</style>
