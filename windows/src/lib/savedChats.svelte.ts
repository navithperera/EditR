// The commands for a saved chat, shared by its context menu in the chat list and its actions
// menu when open, as the Mac's ChatMenuItems. Rename, a new project and delete ask first, in
// SavedChatPrompts, which the window shows once.
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import type { MenuItem } from "../components/Menu.svelte";
import { brain } from "./brain.svelte";
import { chats, type SavedChat } from "./chats.svelte";

export type SavedPrompt =
  | { kind: "rename"; chat: SavedChat }
  | { kind: "newProject"; chat: SavedChat }
  | { kind: "delete"; chat: SavedChat }
  | { kind: "renameProject"; project: string };

class Prompts {
  current = $state<SavedPrompt | null>(null);
}
export const savedPrompts = new Prompts();

function reveal(chat: SavedChat) {
  const root = brain.vault?.path;
  if (root) void revealItemInDir(`${root}\\${chat.path.replaceAll("/", "\\")}`);
}

/** Rename, move to a project, show in File Explorer and delete. */
export function savedChatItems(chat: SavedChat): MenuItem[] {
  const move = (project: string) => void chats.changeSaved(["move", "--id", chat.id, "--project", project]);
  return [
    { label: "Rename…", icon: "rename", action: () => { savedPrompts.current = { kind: "rename", chat }; } },
    "separator",
    { label: "Move to No Project", icon: "projects", disabled: !chat.project, action: () => move("") },
    ...chats.projects.map((name) => ({
      label: `Move to ${name}`,
      icon: "projects" as const,
      disabled: name === chat.project,
      action: () => move(name),
    })),
    { label: "Move to New Project…", icon: "folderAdd", action: () => { savedPrompts.current = { kind: "newProject", chat }; } },
    "separator",
    { label: "Show in File Explorer", icon: "folderOpen", action: () => reveal(chat) },
    "separator",
    { label: "Move to Recycle Bin…", icon: "trash", danger: true, action: () => { savedPrompts.current = { kind: "delete", chat }; } },
  ];
}
