// A memory's sections and statements, from `outline read`, and the changes `outline edit` takes.
// The Windows side of OutlineData and OutlineChange in macos/EditR/Views/MemoryOutline.swift.
import { brain } from "../brain.svelte";
import { engine } from "../bridge";

/** Who recorded a statement, when it was learned and when it happened. */
export interface Tag {
  source: string | null;
  learned: string | null;
  effective: string | null;
  sensitivity: string | null;
  verified: boolean;
}

/** One record of where a statement came from, kept in the vault's _provenance folder. */
export interface Evidence {
  source: string;
  captured: string;
  conversation?: string | null;
  excerpt?: string | null;
  learned?: string | null;
  effective?: string | null;
  via?: string | null;
}

export interface Statement {
  text: string;
  source: string | null;
  tag?: Tag | null;
  evidence?: Evidence[] | null;
}

export interface OutlineSection {
  heading: string | null;
  statements: Statement[];
}

export interface OutlineData {
  version: string;
  pending: boolean;
  groups: OutlineSection[];
  related: string[];
  history: string[];
}

export interface OutlineChange {
  op: "add_section" | "rename_section" | "move_section" | "remove_section" | "add" | "edit" | "move" | "remove";
  section?: string | null;
  index?: number;
  text?: string;
  heading?: string;
  to_section?: string | null;
  offset?: number;
}

export const readOutline = (path: string) => engine<OutlineData>(["outline", "read", "--path", path, ...brain.guardArgs]);

export function editOutline(path: string, ops: OutlineChange[], version: string) {
  return engine(["outline", "edit", "--path", path, "--content-stdin", ...brain.guardArgs], JSON.stringify({ ops, version }));
}

/** The words of a provenance line's evidence record, as the Mac joins them. */
export function evidenceLine(record: Evidence): string {
  return [
    record.source === "user" ? "You" : record.source,
    record.via ? `via ${record.via}` : null,
    `captured ${record.captured}`,
    record.learned ? `learned ${record.learned}` : null,
    record.effective ? `happened ${record.effective}` : null,
  ]
    .filter(Boolean)
    .join(" · ");
}
