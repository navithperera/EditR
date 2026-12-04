import { describe, expect, it } from "vitest";
import { changeKind, diffLines, dreamStats, frontmatter, until, type Backup } from "./reorganize";

describe("reorganize", () => {
  it("names each kind of change", () => {
    expect(changeKind({ path: "a.md", before: null, after: "x" })).toBe("New");
    expect(changeKind({ path: "a.md", before: "x", after: null })).toBe("Deleted");
    expect(changeKind({ path: "a.md", before: "x", after: "y" })).toBe("Changed");
  });

  it("diffs lines and shortens long unchanged runs", () => {
    const same = Array.from({ length: 10 }, (_, i) => `line ${i}`);
    const rows = diffLines({
      path: "a.md",
      before: ["old", ...same].join("\n"),
      after: ["new", ...same, "added"].join("\n"),
    });
    expect(rows.map((r) => r.kind + r.text)).toEqual([
      "-old",
      "+new",
      " line 0",
      " line 1",
      "   ⋯ 6 unchanged lines",
      " line 8",
      " line 9",
      "+added",
    ]);
    expect(diffLines({ path: "a.md", before: null, after: "a\nb" })).toEqual([
      { kind: "+", text: "a" },
      { kind: "+", text: "b" },
    ]);
  });

  it("says how long a backup can be undone", () => {
    const backup = { expires: "2026-12-05T10:00:00Z" } as Backup;
    expect(until(backup, new Date("2026-12-04T11:00:00Z"))).toBe("undo until 23 hours from now");
    expect(until({ expires: "" } as Backup)).toBe("can be undone for a day");
  });

  it("counts what a dream does", () => {
    const stats = dreamStats({
      summary: "",
      skipped: [],
      changes: [
        { path: "a.md", before: "---\nbranch: A\n---\n", after: "---\nbranch: B\n---\n" },
        { path: "b.md", before: null, after: "---\nbranch: B\n---\n" },
        { path: "c.md", before: "x", after: null },
      ],
    });
    expect(stats).toEqual({ changed: 1, added: 1, deleted: 1, mapped: 2 });
    expect(frontmatter("---\ntitle: 'X'\n  nested: y\n---\n")).toEqual({ title: "X" });
  });
});
