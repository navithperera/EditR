# Declarative plugins

Choose the folder containing [plugin.json](../scripts/example-plugin/plugin.json) in Settings → Chats → Plugins on Mac. The file must be regular UTF-8 JSON of at most 64 KiB. Neither the chosen folder nor the file may itself be a symbolic link. Only that file is imported. Other files are ignored.

Use version 1, a display name of 1–80 bytes and a unique id. Begin IDs and entry names with a lower-case ASCII letter. Use lower-case ASCII letters, digits and hyphens, up to 30 characters. Supply 1–48 entries with unique names across the following optional arrays. Unknown fields are rejected.

| Field | Entry | Use |
| --- | --- | --- |
| snippets | name, text | Insert a prompt with optional {{variables}} |
| skills | name, text | Insert labelled instructions with optional {{variables}} |
| references | name, text | Share static reference text only after the owner selects it in chat access |
| jobs | name, text | Open the job editor with a disabled draft |
| workflows | name, steps | Copy a draft into Workflows for review |

Prompt text may use up to 3800 bytes. A workflow has 1–80 plain steps of at most 160 bytes each. Begin with Open, Click or Wait followed by a space and a target. Use the exact placeholder `Type {{text}}` for input. Never include passwords or private data.

## Commands and permissions

The desktop calls `plugins review --path FOLDER`, then `plugins install --path FOLDER --digest DIGEST`. Review returns manifest, digest and enabled. List with `plugins list`. To enable, disable or remove, pass the corresponding verb with `--id ID --digest DIGEST`. These commands use the engine's JSON envelope. Install never enables anything. Remove an older version before replacing it.

Enabled prompts appear as /id:name. Paired phones with posting rights receive opaque IDs from chat.commands and pass those IDs to chat.say. Turning off a plugin removes its entries. Text already inserted in a draft and job or workflow copies remain independent. Review prompts as carefully as messages you write yourself. They reach the selected AIs with the current chat's permissions.

Version 1 has no executable entry points, panel message API, server registration or requests for tools. EditR rejects these declarations. There is no callback to the author.
The Mac can offer its own chat_lookup tool for a reference. It accepts the exact plugin-id:name and returns the approved text. Treat this as sharing that text with the receiving AI. A lookup cannot read the plugin folder or run a command. Removing a grant stops future lookups. It cannot recall text already shared.
