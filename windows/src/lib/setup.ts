// Setup code for AI apps that connect to EditR over MCP, with this PC's path to the engine. The
// same apps and wording as the Mac (Preferences.swift, AISettings).

export const setupClients = ["Claude Desktop", "Claude Code", "ChatGPT & Codex", "Cursor", "Google Antigravity", "LM Studio"];

export function setupInstructions(client: string): string {
  switch (client) {
    case "ChatGPT & Codex":
      return "Add this to the file %USERPROFILE%\\.codex\\config.toml, then restart ChatGPT.";
    case "Google Antigravity":
      return "Add this in Antigravity's MCP settings, then choose a Gemini model.";
    case "Claude Code":
      return "Add this to your project's .mcp.json, or run claude mcp add with the same command.";
    default:
      return `Paste this into ${client}'s MCP settings, then restart ${client}.`;
  }
}

/** JSON escapes the backslashes in a Windows path; Codex gets a TOML literal string, which needs none. */
export function setupSnippet(client: string, engine: string): string {
  if (client === "ChatGPT & Codex") return `[mcp_servers.editr]\ncommand = '${engine}'\nargs = ["mcp"]`;
  const server: Record<string, unknown> = { args: ["mcp"], command: engine };
  if (client === "Claude Code") server.type = "stdio";
  return JSON.stringify({ mcpServers: { editr: server } }, null, 2);
}
