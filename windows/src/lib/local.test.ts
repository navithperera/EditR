import { describe, expect, it } from "vitest";
import { adapterOptions, toDownload, untitled, type LocalAsset } from "./local.svelte";

const assets: LocalAsset[] = [
  { key: "runtime", size: 220, installed: false, needs: null },
  { key: "phi", size: 3400, installed: false, needs: "runtime" },
  { key: "embedder", size: 135, installed: true, needs: "runtime" },
];

describe("toDownload", () => {
  it("counts what a model runs on until that is downloaded", () => {
    expect(toDownload(assets, "phi")).toBe(3620);
    expect(toDownload(assets.map((a) => (a.key === "runtime" ? { ...a, installed: true } : a)), "phi")).toBe(3400);
    expect(toDownload(assets, "embedder")).toBe(0);
  });
});

describe("untitled", () => {
  it("asks about waiting proposals first, then recent revisions, each once", () => {
    const proposals = [
      { proposal_id: "p1", reason: "Add a fact", title: null },
      { proposal_id: "p2", reason: "Fix", title: "Fixed a typo" },
    ];
    const revisions = Array.from({ length: 30 }, (_, i) => ({ commit: `c${i}`, message: `Change ${i}`, title: null }));
    const items = untitled(proposals, revisions, new Set(["c0"]));
    expect(items[0]).toEqual({ id: "p1", hint: "Add a fact", proposal: true });
    expect(items.map((i) => i.id)).not.toContain("p2");
    expect(items.map((i) => i.id)).not.toContain("c0");
    expect(items).toHaveLength(1 + 24);
  });
});

describe("adapterOptions", () => {
  const arc = { luid: "0:5001", name: "Intel(R) Arc(TM) A370M Graphics", memory: 4e9, discrete: true };
  const iris = { luid: "0:6002", name: "Intel(R) Iris(R) Xe Graphics", memory: 128e6, discrete: false };
  it("offers a choice only with a separate card, fastest first", () => {
    expect(adapterOptions([iris])).toEqual([]);
    const options = adapterOptions([arc, iris]);
    expect(options[0]).toEqual({ value: "auto", label: "Automatic (Intel(R) Arc(TM) A370M Graphics)" });
    expect(options.map((o) => o.value)).toEqual(["auto", "0:5001", "0:6002", "cpu"]);
    expect(options[2].label).toContain("built into the processor");
  });
});
