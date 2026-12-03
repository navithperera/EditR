// What the engine returns, as the Mac app decodes it (macos/EditR/App/Brain.swift and
// Bridge/EditrEngineClient.swift).

export interface NoteRow {
  path: string;
  title: string;
  type: string;
  updated: string;
  summary: string;
  tags: string;
}

export interface Proposal {
  proposal_id: string;
  target_path: string;
  action: string;
  source_ai: string;
  reason: string;
  /** A readable title from the on-device model, once it has summarized the change. */
  title?: string | null;
  /** Other pending proposals that change the same note. */
  same_target?: string[] | null;
}

export interface Finding {
  kind: string;
  path: string;
  message: string;
  line?: number | null;
  fixable: boolean;
}

export interface Conflict {
  id: string;
  target_path: string;
  existing: string;
  incoming: string;
  source_ai: string;
}

export interface Revision {
  commit: string;
  message: string;
  timestamp: string;
  title?: string | null;
}

export interface AtlasSection {
  path: string;
  heading: string;
  count: number;
}

export interface InboxDump {
  path: string;
  bytes: number;
}

export interface Vault {
  id: string;
  name: string;
  path: string;
  is_cloud_synced: boolean;
}

export interface Config {
  vaults: Vault[];
  active_vault_id?: string | null;
  write_mode: string;
  lock_memory_files: boolean;
  shadow_git_enabled: boolean;
  enable_menu_bar_utility: boolean;
  clients?: Record<string, string> | null;
  default_access?: string | null;
  semantic_search?: boolean | null;
  detail?: Record<string, string> | null;
  default_detail?: string | null;
  permission_wait?: number | null;
  explainer?: string | null;
}

export interface Dashboard {
  config: Config;
  notes: NoteRow[];
  links?: string[][] | null;
  sections?: AtlasSection[] | null;
  proposals: Proposal[];
  conflicts: Conflict[];
  revisions: Revision[];
  dumps?: InboxDump[] | null;
}

export interface Hit {
  path: string;
  title: string;
  snippet: string;
  updated: string;
  heading?: string | null;
  line?: number | null;
}

export interface Brief {
  markdown: string;
  estimated_tokens: number;
}

export interface DiffLine {
  kind: "equal" | "insert" | "delete" | string;
  text: string;
  old_line?: number | null;
  new_line?: number | null;
}

export interface Difference {
  old: string;
  new: string;
  hunks: DiffLine[];
}

export interface Meta {
  title?: string;
  status?: string;
  confidence?: string;
  tags?: string[];
  sources?: string[];
}

export interface ReadNote {
  raw: string;
  frontmatter: Meta;
  backlinks: NoteRow[];
}

/** Places and areas, as on the Mac. Home, Atlas and Chat are switched at the top. */
export type Area =
  | "home"
  | "atlas"
  | "chat"
  | "review"
  | "conflicts"
  | "profile"
  | "projects"
  | "knowledge"
  | "journal"
  | "timeline";

export type Sheet = "bridge" | "search" | "newNote" | "rename" | "audit";
