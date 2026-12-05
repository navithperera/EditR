import { describe, expect, it } from "vitest";
import { ago, bodyLines, count, detectSource, findingLabel, inline, list, notePath, sha256, size, when } from "./format";

describe("format", () => {
  it("says how long ago a device was seen", () => {
    const now = new Date("2026-12-04T12:00:00Z");
    expect(ago("2026-12-04T11:55:00Z", now)).toBe("5 minutes ago");
    expect(ago("2026-12-03T12:00:00Z", now)).toBe("yesterday");
    expect(ago("2026-12-04T11:59:50Z", now)).toBe("now");
    expect(ago("not a date", now)).toBe("not a date");
  });

  it("names new notes as the Mac does", () => {
    expect(notePath("Garden Planner", "projects")).toBe("projects/garden-planner.md");
    expect(notePath("Café & Crème!", "knowledge")).toBe("knowledge/café-crème.md");
    expect(notePath("  ", "journal")).toBe("");
  });
  it("counts", () => {
    expect(count(1, "change")).toBe("1 change");
    expect(count(3, "change")).toBe("3 changes");
    expect(count(2, "person", "people")).toBe("2 people");
  });
  it("drops front matter for the preview", () => {
    expect(bodyLines("---\ntitle: A\n---\n# A\nText")).toEqual(["# A", "Text"]);
    expect(bodyLines("# A\r\nText")).toEqual(["# A", "Text"]);
    expect(bodyLines("---\nnot closed")).toEqual(["---", "not closed"]);
  });
  it("reads inline Markdown", () => {
    expect(inline("See [[garden|the garden]] and **this**, `code`, *that* and [site](https://example.com).")).toEqual([
      { kind: "text", text: "See " },
      { kind: "wikilink", target: "garden", text: "the garden" },
      { kind: "text", text: " and " },
      { kind: "strong", text: "this" },
      { kind: "text", text: ", " },
      { kind: "code", text: "code" },
      { kind: "text", text: ", " },
      { kind: "em", text: "that" },
      { kind: "text", text: " and " },
      { kind: "link", text: "site", href: "https://example.com" },
      { kind: "text", text: "." },
    ]);
    expect(inline("plain")).toEqual([{ kind: "text", text: "plain" }]);
  });
  it("splits comma lists", () => {
    expect(list(" a, b ,, c ")).toEqual(["a", "b", "c"]);
  });
  it("dates history entries", () => {
    const now = new Date(2026, 11, 3, 15, 0);
    expect(when(new Date(2026, 11, 3, 14, 5).toISOString(), now)).toMatch(/^Today · /);
    expect(when(new Date(2026, 11, 2, 9, 0).toISOString(), now)).toMatch(/^Yesterday · /);
    expect(when(new Date(2026, 10, 30, 9, 0).toISOString(), now)).toMatch(/^3 days ago · /);
    expect(when("not a date", now)).toBe("not a date");
  });
  it("hashes as the engine does", async () => {
    expect(await sha256("")).toBe("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    expect(await sha256("abc")).toBe("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
  });
  it("detects which AI an export came from, earliest mention first", () => {
    expect(detectSource("Memory export from Gemini\n- Uses ChatGPT at work")).toBe("gemini");
    expect(detectSource("From OpenAI's assistant")).toBe("chatgpt");
    expect(detectSource("Le Chat export")).toBe("mistral");
    expect(detectSource("Just some notes")).toBeNull();
  });
  it("labels findings as the Mac does", () => {
    expect(findingLabel("near_duplicate")).toBe("Duplicate");
    expect(findingLabel("something_new")).toBe("something_new");
  });
});

describe("size", () => {
  it("reads like Windows' download sizes", () => {
    expect(size(118_000_000)).toBe("118 MB");
    expect(size(3_435_000_000)).toBe("3.4 GB");
    expect(size(512)).toBe("under 1 MB");
  });
});
