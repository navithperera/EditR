<script lang="ts">
  // The memory map: you at the centre, then categories, branches and memories, from `map read`.
  // A port of MemoryMapView in macos/EditR/Views/MemoryMap.swift. Click to rename a branch, move
  // a memory to another branch, or edit a group of statements.
  import { onDestroy } from "svelte";
  import { brain } from "../../lib/brain.svelte";
  import { engine, message } from "../../lib/bridge";
  import { branchPaths, mapLayout, palette, type MapItem, type MapNode } from "../../lib/atlas/map";
  import { fit, intersects, kindRGB, readPaint, rgba, rgbOf, rounded, type Box, type Paint, type RGB } from "../../lib/atlas/paint";
  import { local } from "../../lib/local.svelte";
  import { look } from "../../lib/look.svelte";
  import { prefs } from "../../lib/prefs.svelte";
  import Button from "../Button.svelte";
  import Dialog from "../Dialog.svelte";

  let {
    zoom = $bindable(1),
    openSection,
    compact = false,
    report,
  }: {
    zoom?: number;
    openSection: (path: string, heading: string | null) => void;
    /** The tray panel's mini atlas: no detail bar or Organize Branches. */
    compact?: boolean;
    /** Says whether a rename or move was staged for review or saved. */
    report?: (staged: boolean) => void;
  } = $props();

  let nodes = $state<MapNode[]>([]);
  const layout = $derived(mapLayout(nodes));
  let selected = $state<number | null>(null);
  let canvas: HTMLCanvasElement | undefined = $state();
  let width = $state(0);
  let height = $state(0);
  let panX = $state(0);
  let panY = $state(0);
  let dragging = $state(false);
  let paint = $state<Paint | null>(null);
  let renaming = $state(false);
  let newName = $state("");
  let moving = $state<MapNode["notes"][number] | null>(null);
  let destination = $state("");

  async function load() {
    try {
      const fresh = await engine<MapNode[]>(["map", "read", ...brain.guardArgs]);
      if (JSON.stringify(fresh) !== JSON.stringify(nodes)) {
        nodes = fresh;
        selected = null;
      }
    } catch (error) {
      brain.error = message(error);
    }
  }

  // Reload whenever the memories change.
  $effect(() => {
    void brain.notes;
    void load();
  });

  const colours = $derived(paint ? palette.map((c) => rgbOf(c)) : []);
  const colour = (category: number): RGB => (category < 0 || !paint ? (paint?.accent ?? [0, 120, 212]) : colours[category % colours.length]);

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
    element.addEventListener("wheel", wheel, { passive: false });
    return () => {
      observer.disconnect();
      element.removeEventListener("wheel", wheel);
    };
  });

  let pending = 0;
  $effect(() => {
    void [width, height, panX, panY, zoom, selected, layout, paint];
    if (!pending) pending = requestAnimationFrame(() => ((pending = 0), draw()));
  });
  onDestroy(() => cancelAnimationFrame(pending));

  const scaleOf = () => Math.min(width, height) * 0.44 * zoom;
  function position(item: MapItem): [number, number] {
    const r = (item.depth / Math.max(layout.depth, 1)) * scaleOf();
    return [width / 2 + panX + r * Math.cos(item.angle), height / 2 + panY + r * Math.sin(item.angle)];
  }
  function radius(item: MapItem) {
    switch (item.kind.type) {
      case "root":
        return 20;
      case "branch":
        return item.depth === 1 ? 13 : 9;
      case "note":
        return 5.5;
      case "statements":
        return 7;
    }
  }
  function nearest(x: number, y: number): number | null {
    let best: number | null = null;
    let distance = Infinity;
    layout.items.forEach((item, i) => {
      const [px, py] = position(item);
      const d = Math.hypot(px - x, py - y);
      if (d <= radius(item) + 8 && d < distance) ((distance = d), (best = i));
    });
    return best;
  }

  // MARK: Pointer

  let start: { x: number; y: number; panX: number; panY: number; id: number } | null = null;
  let moved = false;
  function down(event: PointerEvent) {
    if (event.button !== 0) return;
    start = { x: event.clientX, y: event.clientY, panX, panY, id: event.pointerId };
    moved = false;
    canvas?.setPointerCapture(event.pointerId);
  }
  function move(event: PointerEvent) {
    if (!start) return;
    const dx = event.clientX - start.x;
    const dy = event.clientY - start.y;
    if (!moved && Math.hypot(dx, dy) < 3) return;
    moved = true;
    dragging = true;
    panX = start.panX + dx;
    panY = start.panY + dy;
  }
  function up(event: PointerEvent) {
    if (!start) return;
    canvas?.releasePointerCapture(start.id);
    start = null;
    dragging = false;
    if (moved) return;
    const rect = canvas!.getBoundingClientRect();
    const hit = nearest(event.clientX - rect.left, event.clientY - rect.top);
    if (compact) {
      const item = hit === null ? null : layout.items[hit];
      if (item?.kind.type === "note") openSection(item.kind.note.path, null);
      else if (item?.kind.type === "statements") openSection(item.kind.group.path, null);
      return;
    }
    selected = hit;
  }
  function wheel(event: WheelEvent) {
    event.preventDefault();
    const factor = Math.exp(-event.deltaY * (event.ctrlKey ? 0.01 : 0.0015));
    zoom = Math.min(6, Math.max(0.4, zoom * factor));
  }

  // MARK: Drawing

  function draw() {
    if (!canvas || !paint || width <= 0 || height <= 0) return;
    const ctx = fit(canvas, width, height);
    const items = layout.items;
    if (!ctx || items.length <= 1) return;
    const p = paint;
    const points = items.map(position);
    const gap = scaleOf() / Math.max(layout.depth, 1);
    // Curved links that leave each parent outward and arrive at the child from the centre.
    ctx.lineCap = "round";
    items.forEach((item, i) => {
      if (item.parent === null) return;
      const parent = items[item.parent];
      const pp = points[item.parent];
      const out = item.parent === 0 ? pp : [pp[0] + Math.cos(parent.angle) * gap * 0.45, pp[1] + Math.sin(parent.angle) * gap * 0.45];
      const inward = [points[i][0] - Math.cos(item.angle) * gap * 0.45, points[i][1] - Math.sin(item.angle) * gap * 0.45];
      const lit = selected !== null && (selected === i || selected === item.parent);
      const w = item.depth === 1 ? 3 : item.depth === 2 ? 2 : 1.2;
      ctx.beginPath();
      ctx.moveTo(pp[0], pp[1]);
      ctx.bezierCurveTo(out[0], out[1], inward[0], inward[1], points[i][0], points[i][1]);
      ctx.lineWidth = lit ? w + 1 : w;
      ctx.strokeStyle = rgba(colour(item.category), lit ? 0.95 : 0.5);
      ctx.stroke();
    });
    const taken: Box[] = [];
    items.forEach((item, i) => {
      const [x, y] = points[i];
      const r = radius(item);
      const tint = colour(item.category);
      if (selected === i) {
        ctx.beginPath();
        ctx.arc(x, y, r + 7, 0, Math.PI * 2);
        ctx.fillStyle = rgba(tint, 0.22);
        ctx.fill();
        ctx.beginPath();
        ctx.arc(x, y, r + 3, 0, Math.PI * 2);
        ctx.lineWidth = 2;
        ctx.strokeStyle = rgba(tint);
        ctx.stroke();
      }
      if (item.kind.type === "statements") {
        // A small stack of cards: these are statements inside a profile or preferences note.
        const card = { x: x - r, y: y - r * 0.7, w: 2 * r, h: 1.4 * r };
        rounded(ctx, { ...card, x: card.x + 2, y: card.y - 2 }, 2.5);
        ctx.fillStyle = rgba(tint, 0.4);
        ctx.fill();
        rounded(ctx, card, 2.5);
        ctx.fillStyle = rgba(tint, 0.9);
        ctx.fill();
        ctx.lineWidth = 1;
        ctx.strokeStyle = rgba(p.surface, 0.9);
        ctx.stroke();
        taken.push({ x: card.x - 2, y: card.y - 2, w: card.w + 4, h: card.h + 4 });
        return;
      }
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.fillStyle =
        item.kind.type === "root"
          ? rgba(p.accent)
          : item.kind.type === "note"
            ? rgba(kindRGB(p, item.kind.note.kind))
            : rgba(tint, item.depth === 1 ? 1 : 0.8);
      ctx.fill();
      ctx.lineWidth = 1.2;
      ctx.strokeStyle = rgba(p.surface, 0.9);
      ctx.stroke();
      taken.push({ x: x - r - 2, y: y - r - 2, w: 2 * r + 4, h: 2 * r + 4 });
    });
    // Labels: the centre and categories always, then branches, then memories where they fit.
    const order = items.map((_, i) => i).sort((a, b) => items[a].depth - items[b].depth || items[b].count - items[a].count);
    for (const i of order) {
      const item = items[i];
      const [x, y] = points[i];
      const important = item.depth <= 1 || item.kind.type === "branch" || selected === i || item.parent === selected;
      const size = item.depth === 0 ? 13 : item.depth === 1 ? 12.5 : 10.5;
      const weight = item.depth === 0 ? 700 : item.depth === 1 ? 600 : 500;
      ctx.font = `${weight} ${size}px ${p.font}`;
      const title = item.label.length > 28 ? item.label.slice(0, 27) + "…" : item.label;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      if (item.depth === 0) {
        ctx.fillStyle = "#fff";
        ctx.fillText(title, x, y);
        continue;
      }
      // Labels sit outward from the centre, but flip or shift to stay inside the canvas.
      const r = radius(item) + 5;
      const w = ctx.measureText(title).width + 10;
      const h = size + 8;
      let right = Math.cos(item.angle) >= 0;
      if (right && x + r + w > width - 4) right = false;
      if (!right && x - r - w < 4) right = true;
      const box = { x: right ? x + r : x - r - w, y: y - h / 2, w, h };
      box.x = Math.min(Math.max(box.x, 4), width - 4 - w);
      if (!important && taken.some((t) => intersects(t, box))) continue;
      rounded(ctx, box, h / 2);
      ctx.fillStyle = rgba(p.surface, 0.88);
      ctx.fill();
      if (item.depth === 1) {
        ctx.lineWidth = 1;
        ctx.strokeStyle = rgba(colour(item.category));
        ctx.stroke();
      }
      ctx.fillStyle = rgba(p.text);
      ctx.fillText(title, box.x + w / 2, box.y + h / 2 + 0.5);
      taken.push(box);
    }
  }

  // MARK: Actions

  const item = $derived(selected !== null ? layout.items[selected] : null);

  async function run(args: string[], input: unknown) {
    let ok = false;
    await brain.change([...args, "--content-stdin"], JSON.stringify(input), () => {
      ok = true;
      report?.(brain.mode !== "direct");
    });
    await load();
    return ok;
  }
  async function rename() {
    if (item?.kind.type !== "branch") return;
    if (await run(["map", "rename"], { path: item.kind.path, to: newName.trim() })) renaming = false;
  }
  async function moveNote() {
    if (!moving) return;
    if (await run(["map", "apply"], { notes: [{ path: moving.path, branch: destination.trim() }] })) moving = null;
  }
</script>

<div class="map">
  <canvas
    bind:this={canvas}
    class:grabbing={dragging}
   
    aria-label="Memory map with {nodes.length} categories"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
  ></canvas>

  {#if !compact}
    <div class="organize">
      {#if local.busy}
        {#if local.progress}<span class="t-caption secondary card working">{local.progress}</span>{/if}
        <Button onclick={() => void local.cancel()}>Stop</Button>
      {:else if local.ready}
        <Button
          icon="sparkle"
          title="{local.name} groups your memories into clear branches on this PC."
          onclick={() => void local.organizeBranches()}>Organize Branches</Button
        >
      {:else}
        <Button icon="download" title="Organize Branches uses {local.name}, EditR's AI on this PC." onclick={() => local.openSettings()}
          >Organize Branches…</Button
        >
      {/if}
    </div>
  {/if}

  {#if !compact && item}
    <div class="detail card">
      {#if item.kind.type === "root"}
        <div class="stack tight">
          <strong class="t-headline">Your memory map</strong>
          <span class="t-caption secondary">{nodes.length} categories. Organize Branches groups new memories with EditR's on-device AI.</span>
        </div>
      {:else if item.kind.type === "branch"}
        {@const path = item.kind.path}
        <div class="stack tight grow">
          <strong class="t-headline">{path.join(" › ")}</strong>
          <span class="t-caption secondary">{item.count} {item.count === 1 ? "memory" : "memories"} on this branch</span>
        </div>
        {#if !(path.length === 1 && path[0] === "Preferences")}
          <Button
            icon="rename"
            onclick={() => {
              newName = path[path.length - 1] ?? "";
              renaming = true;
            }}>Rename…</Button
          >
        {/if}
      {:else if item.kind.type === "note"}
        {@const note = item.kind.note}
        {@const path = item.kind.path}
        <div class="stack tight grow">
          <strong class="t-headline one-line">{note.title}</strong>
          <span class="t-caption secondary">{path.join(" › ") + (note.placed ? "" : " (default)")}</span>
        </div>
        <Button
          icon="branch"
          onclick={() => {
            destination = note.placed ? path.join(" / ") : "";
            moving = note;
          }}>Move to Branch…</Button
        >
        <Button icon="knowledge" onclick={() => brain.openNote(note.path)}>Open</Button>
      {:else}
        {@const group = item.kind.group}
        {@const path = item.kind.path}
        <div class="stack tight grow">
          <strong class="t-headline">{path.join(" › ") + (group.sub && group.sub !== path[path.length - 1] ? " › " + group.sub : "")}</strong>
          <span class="t-caption secondary">{group.count} {group.count === 1 ? "statement" : "statements"} in {group.path}</span>
        </div>
        <Button icon="edit" onclick={() => openSection(group.path, group.section || null)}>Edit</Button>
      {/if}
    </div>
  {/if}
</div>

{#if renaming}
  <Dialog label="Rename Branch" width={400} onclose={() => (renaming = false)}>
    <h2 class="t-title3">Rename Branch</h2>
    <p class="secondary">Renames it everywhere: in your profile and in every note on this branch.</p>
    <form id="rename-branch" onsubmit={(e) => (e.preventDefault(), void rename())}>
      <input class="field" aria-label="Name" bind:value={newName} />
    </form>
    {#snippet footer()}
      <Button onclick={() => (renaming = false)}>Cancel</Button>
      <Button kind="primary" type="submit" form="rename-branch" disabled={!newName.trim()}>Rename</Button>
    {/snippet}
  </Dialog>
{/if}

{#if moving}
  <Dialog label="Move to Branch" width={420} onclose={() => (moving = null)}>
    <h2 class="t-title3">Move {moving.title}</h2>
    <form id="move-note" onsubmit={(e) => (e.preventDefault(), void moveNote())}>
      <input class="field" aria-label="Category / Branch" placeholder="Academics / MSc" bind:value={destination} />
    </form>
    <span class="t-caption secondary">Existing branches</span>
    <div class="branches scroll">
      {#each branchPaths(nodes) as path (path)}
        <button type="button" class="link" onclick={() => (destination = path)}>{path}</button>
      {/each}
    </div>
    {#snippet footer()}
      <Button onclick={() => (moving = null)}>Cancel</Button>
      <Button kind="primary" type="submit" form="move-note" disabled={!destination.trim()}>Move</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .map {
    position: relative;
    width: 100%;
    height: 100%;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    cursor: grab;
    touch-action: none;
  }
  canvas.grabbing {
    cursor: grabbing;
  }
  .organize {
    position: absolute;
    top: 12px;
    right: 12px;
  }
  .detail {
    position: absolute;
    left: 50%;
    bottom: 12px;
    transform: translateX(-50%);
    width: min(620px, calc(100% - 24px));
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
  }
  .tight {
    gap: 2px;
    min-width: 0;
  }
  .grow {
    flex: 1;
  }
  .one-line {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  h2,
  p {
    margin: 0 0 10px;
  }
  .branches {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    max-height: 180px;
    margin-top: 6px;
  }
  .link {
    padding: 0;
    border: none;
    background: none;
    color: var(--primary);
    text-align: left;
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
