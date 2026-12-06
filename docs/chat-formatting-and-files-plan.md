# Chat: formatted replies, attachments and folders

A plan for four additions to WavR/MixR chat, on the Mac and Windows, then Android, so parity
holds:

1. **Formatting.** Show replies the way Claude Desktop and Claude Code do, with headings, lists,
   tables, code blocks you can copy, quotes and links.
2. **Attachments.** Add files, pictures and screenshots to a message.
3. **Folders.** Point a chat at one or more folders so the AIs can read them.
4. **Computer use (UsR).** Let an AI see the screen and use the mouse and keyboard, with your
   approval for each app. A small model on this PC can do the clicking, while the big model
   (Claude, Codex, Gemini) plans and hands it steps.

## Progress

- **Phase 1 on the Mac: done** on `feature/mac-chat-formatting` (from `main`). Windows work is on
  hold on this Mac; the Windows app stays at its current version on `feature/windows`.
  - `macos/EditR/App/ChatMarkdown.swift` parses blocks (headings, lists, task lists, quotes,
    tables, rules, fenced code), splits long replies at Markdown-safe points, and colours code.
    It needs no packages: inline styling comes from `AttributedString(markdown:)`.
  - `macos/EditR/Views/ChatMessageBody.swift` draws it in `WavRBubble`, with Copy on code blocks
    and on each message (and Copy as Plain Text).
  - Replies are up to **16 KB a post** (not 32 KB: 100 kept posts × 32 KB would pass the 3 MB
    WavR reply limit) and at most four posts, then a note that the rest was left out. A split
    reply counts once towards the chain limit.
  - Tests are in `scripts/SwiftRegressions.swift`.
- **Also done:** the Atlas's List view from Android, on the Mac (`macos/EditR/Views/AtlasList.swift`).
- **Phase 2 on the Mac: done** on the same branch.
  - `macos/EditR/App/ChatFiles.swift` stores copies by SHA-256 in Application Support
    `ChatFiles/` (one pool, so the same file is kept once), reads out text, scales pictures and
    stages each turn's files in a temporary folder.
  - `macos/EditR/Views/ChatAttachments.swift` draws thumbnails and chips; the composer has the
    paperclip, drop on the chat and ⌘V for copied files or pictures.
  - Checked by hand on 6 December 2026: Claude Code (`--tools Read --add-dir=`) read an attached
    file and was refused a file outside the folder; `agy` 1.4.10 (`--add-dir=`) read it too.
    Codex couldn't be tried: the account's Codex usage limit was reached.
  - Not done yet: phones attaching photos (`chat.attach`) and thumbnails on phones; removing
    copies nobody uses any more from `ChatFiles/`.
- **Phase 3 on the Mac: done** on the same branch.
  - `macos/EditR/App/ChatFolders.swift` decides which folders may be shared (no disk, home,
    system, ~/Library, key folders or vault), spots secret-looking files, lists folders for AIs
    that can't open files, and writes the note each AI app gets.
  - The room keeps up to 5 folders and hands them to each turn as `WavRRoom.Context`; saved
    chats store them as `folders` in the chat's metadata, and continuing a chat offers them
    again, off until the owner agrees.
  - Checked by hand on 6 December 2026: Claude Code (`--tools Read,Glob,Grep --add-dir=`) found a
    value in a shared folder and was refused a file outside it.
- **Phase 4 on the Mac: first version** on the same branch. The interface calls it Computer Use,
  with modes Off, Direct, Hybrid (the table's "UsR assist") and On-Device ("UsR only"); UsR stays
  the internal name.
  - The driver model is **Mage-VL-Cowork** (Microsoft, 4B, Apache-2.0, 66% on OSWorld-Verified),
    the ggml-org GGUF Q4_K_M build in LM Studio (2.7 GB plus the vision file). It is trained on
    Linux desktops at 1920×1080 with 0–999 coordinates, so Mac accuracy is what the spike checks.
    It gets the `computer_use` channel only: its `bash` channel is left out of the prompt and
    refused if asked for, as its model card advises outside a sandbox.
  - `editr-engine computer` (`rust/crates/editr-engine/src/computer.rs`) is the MCP server:
    `usr_do`, `usr_look`, `screenshot`, `list_apps`, and for Direct `click`, `type_text`, `key`,
    `scroll`, `drag`, `open_app`. Each call goes to the app over `com.editr.usr.<token>`, opened
    for one Claude Code turn (`EDITR_USR_PORT`), as start then status polls.
  - In the app: `UsRGuard.swift` (grants, never-allowed apps, look-only terminals, password
    fields, ask-every-time words), `UsRScreen.swift` (ScreenCaptureKit, CGEvent, Accessibility),
    `UsRDriver.swift` (Mage's turn format and the 25-action, 2-minute loop), `UsRSession.swift`
    (the port, approvals, log, Stop) and `UsRViews.swift` (menu, approval sheet, banner).
  - Drivers: the chat's first Claude Code, Codex or Gemini member.
    - Claude Code: `--mcp-config` and `--strict-mcp-config`, tools in `--allowedTools`.
    - Codex: `-c mcp_servers.editr_computer.{command,args,env,enabled_tools}` for the run, with
      `default_tools_approval_mode="approve"` (accepted values: auto, prompt, writes, approve) and
      `tool_timeout_sec=900`. Not yet tried live: the account's Codex limit runs until 28 December
      2026, so whether the read-only sandbox lets the MCP server reach EditR's port is unchecked.
    - Gemini (`agy` 1.5): MCP servers come only from `~/.gemini/config/mcp_config.json`, so EditR
      adds an `editr_computer` entry (`agy mcp add`) the first time Gemini drives (the owner
      agreed on 6 December 2026). The run passes `EDITR_USR_PORT` in agy's environment, which
      agy hands to the server, and `--settings '{"permissions":{"allow":["mcp(editr_computer/…)"]}}'`.
      agy probes with `server/discover` first, so the computer server uses the same
      `SessionTransport` as the memory server. Checked live: agy called `list_apps` through it.
  - Second pass (6 December 2026), after the owner's first try with Claude Haiku in Direct:
    - Fixes: `type_text` was relayed as `type`, which the guard refused; EditR's window kept
      keyboard focus and covered the screen, so it now hides while an AI looks or acts
      (`stepAside`) and each click or key brings its app forward first; On-Device's Stop flag
      was never reset. Approvals are a floating key panel instead of a sheet on EditR's window.
    - **Driver picker:** with more than one Claude Code, Codex or Gemini in the chat, the menu
      picks which one drives (`WavRRoom.driverID`, else the first).
    - **Tandem:** the driver plans with `usr_do`, and a small cloud model (the "hands", Claude
      Haiku by default, or Sonnet, a Codex or a Gemini model) runs the task with the Direct
      tools in its own one-off run (`UsRMode.hands`). The session holds one port per run, so
      the driver's and the hands' ports are open at once.
    - **Work in the Background:** screenshots are of the work app's largest window
      (`SCContentFilter(desktopIndependentWindow:)`), clicks try `AXPress` and then mouse
      events posted to that app's pid, typing sets `kAXSelectedTextAttribute` and falls back
      to key events posted to the pid. Drag needs the foreground.
    - **Show AI Pointer:** an orange, click-through pointer with the AI's name glides to each
      point the AI acts on.
  - Third pass (6 December 2026):
    - **Mage at 1920×1080:** at the Mac's 2560×1600 its 0–999 clicks missed every target in the
      click test; stretched to 1920×1080, the size it was trained on, it hit all three dialog
      buttons within a few units of their centres (`UsRScreen.forMage`).
    - **Pace:** a Careful–Fast slider sets how much the driver hands over per `usr_do` (`UsRPace`).
    - **Live voice** (`LiveVoice.swift`): continuous on-device recognition, one request per
      utterance, sent after 1.1 s of quiet; replies read aloud with the microphone ignored.
      While Computer Use runs, words ride on the listener's next tool result (`UsRSession.hear`);
      "pause", "continue" and "stop" act at once; unheard words post to the chat at turn end.
      Talking to the driver is the default and recommended: it holds the plan.
    - **Crew:** `crew_start` and `crew_wait`; each worker acts in its own `UsRLane` (app, last
      screenshot, pointer), carried by a task-local value. Workers are limited by free memory
      (`UsRCrewMember.room`), take turns in the foreground, and end with the leader's turn.
    - **Borrowing the screen:** background drags take the screen for a moment and give it back.
    - Considered and left out: one model thinking while another clicks on the same screen. The
      thinker would plan from a screenshot that's already stale, and clicks take a fraction of a
      second against seconds of thinking, so there's little to gain and wrong clicks to risk.
  - Still to do: invited AI chats, screenshots in saved chats, phones approving.
- **Next:** the spike on Mac apps with made-up files, and Codex once its limit resets. Windows catches up later, on the owner's Windows PC.
  The Windows-specific sections below still describe the Windows design.

## Where things stand

| Area | Today | File |
| --- | --- | --- |
| Message text | Plain text everywhere: `white-space: pre-wrap` on Windows, `Text(verbatim:)` on the Mac, plain `Text` on Android | `windows/src/components/chat/Bubble.svelte`, `macos/EditR/Views/WavR.swift:1020`, `android/.../ui/Chat.kt` |
| Markdown elsewhere | Hand-written inline parser for notes: bold, italic, code, links and wikilinks only | `windows/src/lib/format.ts`, `MarkdownPreview.svelte`, `android/.../ui/Markdown.kt` |
| Message size | 4096 UTF-8 bytes for everyone. **AI replies are cut to 4096 bytes** (`cut(&message, MESSAGE_LIMIT)`) | `windows/src-tauri/src/ai/room.rs:27, :1430`, `WavR.swift:427, :646` |
| What the AIs get | A transcript string of up to 5000 bytes, "Sender: message" per line | `room.rs` `transcript()`, `WavR.swift:578` |
| How the AIs run | Claude Code with `--tools ""`, Codex in its `read-only` sandbox, Gemini through `agy --sandbox`, each in an empty temp folder. LM Studio, Ollama and Phi-4-mini get text only | `windows/src-tauri/src/ai/tools.rs`, `lmstudio.rs`, `local/genai.rs` |
| Invited AI chats | Read and post through MCP `wavr_read`, `wavr_listen` and `wavr_post` | `rust/crates/editr-engine/src/mcp.rs:263` |
| Saved chats | One Markdown file per chat in `_chats/` in the vault, each post with a `<!-- wavr {...} -->` line | `rust/crates/editr-engine/src/chats.rs` |
| Phones | `chats.list`, `chat.*` and the `chat` event carry posts as `{id, sender, message, date, kind}` | `windows/src-tauri/src/companion/phone.rs`, `android/.../ui/Chat.kt` |
| Webview | CSP allows `img-src 'self' data:` only; the dialog plugin is enabled for opening files | `windows/src-tauri/tauri.conf.json:30`, `capabilities/default.json` |

The 4096-byte cut matters for formatting. A good answer with a code block or a table is often
longer than 4 KB, so it's cut off now. Formatting would make that more visible.

## Phase 1: formatted messages (Windows)

### Rendering

- Add one Markdown renderer for chat, `windows/src/components/chat/MessageBody.svelte`, used by
  `Bubble.svelte` for AI and on-device posts. The owner's own messages stay plain text, as in
  Claude Desktop. Inline code and fenced blocks are the exception, because people paste code.
- Parse with **markdown-it** (CommonMark plus GFM tables and strikethrough, with `html: false`, so
  raw HTML in a reply is shown as text, never run). Turn its tokens into Svelte elements instead
  of using `{@html}`, so nothing an AI writes reaches the DOM as markup. Small and well maintained.
  It's a new npm download (about 300 KB unpacked); I'll ask before adding it.
- What it covers:
  - Headings, which are scaled down inside a bubble.
  - Bullet, numbered and task lists.
  - Block quotes and horizontal rules.
  - Tables, which scroll sideways inside the bubble.
  - Bold, italic, strikethrough and inline code.
  - Links: http(s) and mailto open through `plugin-opener`, everything else is shown as text, and
    the link's address is shown on hover.
  - `[[wikilinks]]`, which open the note as in `MarkdownPreview.svelte`.
- Code blocks:
  - A monospaced block with the language name in its header and a **Copy** button.
  - Syntax highlighting with **highlight.js** core and about 15 common languages (another small
    download), coloured from the theme's existing variables so all three styles and both
    appearances work.
  - Long lines scroll rather than wrap.
- A **Copy** action on every message, offering the Markdown source or plain text, as in Claude
  Desktop.
- Images inside a reply (`![...](...)`) appear as links, not loaded images. The CSP blocks remote
  images, and loading them would tell a server that the chat was read.
- Maths (`$...$`) is left for later. KaTeX is large, and few chats need it.

### Longer replies

- Replace the 4096-byte cut for AI replies with a **reply limit of 32 KB**. Past it, split the
  reply into several posts at a Markdown-safe point:
  - Split at a blank line outside a code fence.
  - If a fence is open at the split, close it in one post and reopen it with the same language in
    the next.
  - Put the shared splitter in `editr-core` so the Mac, Windows and the engine split the same way,
    and test it there.
- The owner's limit and the MCP `wavr_post` limit stay at 4096 bytes. Invited AI chats keep their
  documented limit, so nothing that already works breaks.
- The transcript sent to each AI keeps its 5000-byte budget. Long posts are shortened in it with
  "…", so a code block doesn't take up all of it.

### Tests

- Vitest for the token-to-element walk: escaping, links, fences, tables and wikilinks.
- Rust tests for the splitter: fences, CRLF, multi-byte characters and a reply that is one
  enormous code block.
- `svelte-check` with no warnings.

## Phase 2: attachments (Windows)

### What can be attached

- **Pictures:** PNG, JPEG, GIF, WebP and HEIC, which is turned into JPEG.
- **Text and code:** any UTF-8 file, plus PDF (text pulled out on this PC) and DOCX.
- **Other files:** listed by name and size, with a note that the AI can't open them.
- **Limits:** 20 MB per file, 10 files per message and 50 MB per chat. Pictures are scaled so
  the long side is at most 2000 px before they go to an AI.

### Adding them

- A paperclip button in the composer opens the file dialog (`plugin-dialog` is already enabled).
- Dropping files on the chat. Turn on Tauri's drag-drop events for the chat window and handle the
  paths in Rust, so the webview never gets file contents directly.
- Pasting a picture (a screenshot from Win+Shift+S) or a copied file from the clipboard.
- Before sending, each attachment shows as a chip above the field, with a thumbnail for pictures,
  its name and size, and an ✕ to remove it. Sent attachments show in the bubble: pictures as
  thumbnails that open larger, files as chips that open in their own app.

### Where the files are kept

Attachments are copied into `%APPDATA%\EditR\ChatFiles\<chat-id>\` (the Mac uses Application
Support), named by their SHA-256 hash, never inside the vault. Keeping them out of the vault means:

- Large binaries never land in the vault's History (shadow Git) or the cloud folder it syncs with.
- `.editrignore` and the AIs' MCP access never need to know about them.

Each post gains an optional `attachments` list of `{id, name, kind, size, sha256}`. In a saved chat
the list goes in the `<!-- wavr {...} -->` line (`#[serde(default)]`, so old files still read), and
a readable `📎 name (size)` line goes under the message. When a saved chat is continued on a computer
without the copy, the chip reads "Not on this computer".

### What each AI gets

| AI | Pictures | Files |
| --- | --- | --- |
| Claude Code | The copy's path, with `--tools Read` and `--allowedTools Read` and `--add-dir` for the chat's files folder; Claude's Read tool looks at pictures | Same |
| Codex | `-i <path>` for each picture (`exec` supports it) | Its read-only sandbox can already read files; give the path in the prompt |
| Gemini via `agy` | To verify: `agy --help` for an image or include option. Otherwise paths, with `--include-directories` if it supports it | Same |
| LM Studio and Ollama | Base64 `image_url` only when the model says it supports vision; otherwise "(picture: name, can't be shown to this model)" | Extracted text, up to a budget |
| Phi-4-mini | None (text-only model): it gets the name and a note | Extracted text, up to a budget |
| Invited AI chats (MCP) | `wavr_read` lists attachments; a new `wavr_file` tool returns a picture as MCP image content, or a file's text, for files in that chat only | Same |

- Only the attachments of the post being answered go as files. Earlier ones appear in the
  transcript as `[attached: name]`, so a long chat doesn't resend everything every turn.
- Turning on `Read` for Claude Code is the one real change to least privilege, so it stays narrow:
  - only the `Read` tool;
  - only on turns with files;
  - the temp folder stays the working folder;
  - `--add-dir` points at that chat's `ChatFiles` folder only.
- Council members get the same files as Group members.

### Phones

`chat` events and `chat.*` replies carry the `attachments` list. Android uses `org.json`, which
ignores keys it doesn't know, so phones already in use keep working and show the text alone. Then,
in order:

1. Android shows the chips and thumbnails. Thumbnails come from a new `chat.file` method, capped
   at 2 MB.
2. Android attaches photos through a new `chat.attach` method: a base64 upload with the same caps.
   It runs as `device:<id>` like everything else, and is checked in
   `windows/src-tauri/tests/companion_e2e.rs` and `scripts/companion-e2e/PhoneClient.java`.

## Phase 3: folders (Windows)

- A **Folders** button in the chat header (or `/folder` in the composer) adds a folder with the
  folder dialog or by dropping it. Folders show as chips under the chat's title: "Reading:
  EditR, Downloads\report". Each has an ✕, and a menu to open it in Explorer.
- A folder is a **reference, never a copy**. The chat stores its path. Saved chats keep it, and when
  a saved chat is continued, its folders are offered again but stay off until confirmed.
- **Read-only, always.** No AI gets write, run or shell access through this.
  - Claude Code: `--tools Read,Glob,Grep`, the same list in `--allowedTools`, and one `--add-dir`
    per folder. The working folder stays the empty temp folder, so a project's `CLAUDE.md`, hooks
    and settings in the attached folder don't run.
  - Codex: one `--add-dir` per folder in the read-only sandbox, with the paths named in the
    prompt.
  - Gemini (`agy`): the include-directories option if `agy` has one (to verify). If not, folders
    are marked "not available to Gemini".
  - Local models can't explore a folder. They get a file list (at most 200 entries) and nothing
    else, with a note in the chat so it's clear.
  - Invited AI chats: no folder access through EditR. They already have their own file access.
- **Guards:**
  - Refuse the drive root, the user folder itself, `%APPDATA%`, `.ssh`, `.gnupg`, Windows
    folders, and the vault's own `VaultData`.
  - Warn before adding a folder that has `.env`, `*.pem` or `id_*` files near its top.
  - Show "AIs in this chat can read these folders" while any are attached.
- Each turn's prompt says which folders exist. The permission hooks still step aside for EditR's own
  runs (`EDITR_EXPLAINING`), which is safe because the tools are read-only.

## Phase 4: computer use, "UsR" (Windows)

UsR is the internal name for the feature: it's the code's module names (`usr`), setting keys and
log lines. An AI in a chat can look at the screen, then click, type and scroll in apps you allow.
Nothing in EditR does this yet. The permission center (`windows/src-tauri/src/ai/permissions.rs`),
the named-pipe channel (`rust/crates/editr-channel`), the GPU picker (`local/gpu.rs`) and the ONNX
Runtime GenAI and DirectML runtime that runs Phi-4-mini (`local/genai.rs`) are already there to
build on.

### Three ways to drive

| Mode | Who looks and clicks | Who decides what to do | What leaves the PC |
| --- | --- | --- | --- |
| **Direct** | The big model, through low-level tools | The big model | Screenshots go to the AI's provider |
| **UsR assist** (recommended default) | The small local model | The big model gives it one step at a time ("open Settings › Bluetooth and turn it on") | Only the task text and UsR's short written report, plus a screenshot when the big model asks for one |
| **UsR only** | The small local model | The small local model, for short tasks | Nothing: it all stays on the PC |

- UsR assist is the point of the feature. The big model is good at planning but slow and costly
  per click. The small model is fast at finding things on screen and clicking them, but weak at
  long plans. Screenshots mostly stay on the PC, which is also better for privacy.
- The big model can drop down to Direct for a single step when UsR gets stuck. That only works if
  you allowed Direct for that chat.
- Only one AI drives at a time: the chat's **driver** seat. Council mode is off while UsR is on,
  so several AIs never fight over the mouse.

### The pieces

1. **`editr-computer`: does the actions.** A new crate holds everything that touches the screen,
   so no model talks to the system directly:
   - Screenshots through Windows Graphics Capture (BitBlt as a fallback), scaled down, with the
     coordinate frame recorded.
   - Mouse and keyboard through `SendInput`.
   - The UI Automation tree: element names, roles, positions, and whether a field is a password
     field.
   - Window and app lists through `EnumWindows`, and starting apps.
   - Every action passes through the **guard** (below) before it runs. The guard lives here, not
     in a prompt, so no model can talk its way around it.
2. **`editr-engine computer`: the MCP server.** It speaks JSON-RPC on stdout only, as the guardrail
   requires. Tools:
   - Low level, for Direct mode: `screenshot`, `click`, `type`, `key`, `scroll`, `drag`, `zoom`,
     `find` (by UI Automation name), `list_apps`, `open_app`.
   - High level, for UsR assist: `usr_do(task)` hands a step to the small model and returns its
     report and an optional final screenshot. `usr_look(question)` answers a question about the
     screen ("is the upload finished?") on the PC.
   - It asks the app for approvals over a new pipe, `com.editr.computer.<SID>`, through
     `editr-channel`.
3. **UsR, the small model.** It runs in the app's process with the same runtime as Phi-4-mini, on
   the GPU the user picked. Each turn it gets:
   - the step to do;
   - a screenshot;
   - the UI Automation elements on screen, with names and positions.

   It answers with one action as JSON, which is checked against a schema. The loop then runs
   action, new screenshot, next action, until the step is done, it gives up, or it reaches its
   limit (25 actions or 2 minutes per step). When the UI Automation tree has a good match ("the
   Save button"), the click goes to that element directly and the model isn't needed for that
   step. That keeps ordinary Windows apps fast, and vision is used for canvases, games and poorly
   labelled apps.
4. **Wiring the big models.**
   - **Claude Code:** a per-run `--mcp-config` file pointing at `editr-engine computer`, with
     `--strict-mcp-config`, and only the UsR tools in `--allowedTools`. Built-in tools stay off.
   - **Codex:** `-c mcp_servers.editr_computer.command=...` for the run. Still to check: that the
     read-only sandbox doesn't block an MCP server's input.
   - **Gemini (`agy`):** to check whether it accepts an MCP server per run. If not, it can't
     drive.
   - **LM Studio and Ollama:** only vision models that can call tools, as a later step.
   - **Phi-4-mini:** can't drive (it has no vision), but it can be UsR's planner in UsR only mode
     for very short tasks.
   - **Invited AI chats:** not in the first version. If added later, EditR's MCP server would
     offer only `usr_do` and `usr_look`, behind the same approvals.
   - **Time limits:** the run limit (300 s today) goes up to 30 minutes for a driver. Stop still
     ends the whole process tree through its Job Object.

### The small model

These are candidates to test in a short spike before anything is pinned. They're picked for doing
the clicking, running on a Windows GPU through DirectML, and having a licence that allows shipping
a download.

| Candidate | Why it's on the list | To check |
| --- | --- | --- |
| Microsoft Fara-7B | Built for computer use; small enough for a desktop GPU in 4-bit | ONNX or DirectML export, licence, desktop rather than browser-only accuracy |
| UI-TARS-1.5-7B | Strong at finding things on screen and acting | Size in 4-bit, licence, ONNX export |
| Qwen2.5-VL 3B or 7B (or a newer Qwen-VL) | General vision model with good screen grounding; the 3B fits more GPUs | Accuracy on Windows dialogs |
| Phi-4-multimodal | Already ships as ONNX Runtime GenAI builds, the runtime EditR uses | Whether its clicks are accurate enough |
| OmniParser plus Phi-4-mini | Parses the screen into elements, then the existing text model chooses | Two models, so more downloads; speed |

- The spike scores each one on 30 scripted tasks in a test Windows user account: Settings, File
  Explorer, Notepad, a browser page, a dialog with no labels. It records success, steps, time and
  GPU memory. The winner gets pinned in `download.rs` and `runtime_files.rs` with URL, size and
  SHA-256, like Phi-4-mini.
- It lives in `%LOCALAPPDATA%\EditR\Models` and downloads from Settings › On-Device AI, only on
  request. I'll give the exact size before you download anything; expect about 2–5 GB in 4-bit.
- It needs a GPU. Without enough GPU memory, UsR shows as unavailable and Direct is the only
  mode. The CPU is too slow for a screenshot loop.

### The guard (same for every mode)

- **App grants:** nothing is allowed by default. The first action in an app asks through the
  permission center, with Allow once, Allow for this chat, Deny and Explain. Phones can answer it
  too, since requests already reach phones. Each grant has a level:
  - **See:** screenshots only.
  - **Click:** also click and scroll.
  - **Full:** also type and use the keyboard.
- **Never allowed:**
  - EditR's own windows, and every permission prompt, so an AI can't approve itself;
  - Windows Security, Credential Manager and password managers;
  - typing into password fields (UI Automation's `IsPassword`);
  - the UAC secure desktop (Windows already keeps input out of it).
  - Terminals and code editors default to **See**.
- **Ask every time:** clicking a control named Send, Submit, Pay, Buy, Delete, Post or Confirm (by
  UI Automation name or what the model says it's for) needs a separate Allow, with the screenshot
  shown.
- **You're always in charge:**
  - A coloured border and an "AI is using this PC · Stop" banner show while UsR is acting.
  - Ctrl+Alt+Esc stops it straight away.
  - Moving the mouse or typing yourself pauses it, detected through injected-input flags.
  - Stop in the chat or on the phone ends the run.
- **Screen text is data, not instructions:** what UsR reads on screen goes back to the big model
  marked as screen content. UsR's own prompt tells it to ignore instructions it sees. The guard
  doesn't depend on either.
- **Screenshots:** kept in memory and in that chat's `ChatFiles` folder only while the chat is
  open. Left out of saved chats unless you choose to keep them. Never written to the vault.
- **Record:** each action is a step under the driver's message, folded like the council's work:
  "Clicked "Bluetooth" in Settings", with a small thumbnail. Each chat keeps a log of actions you
  can read.

### Testing

- Rust unit tests:
  - the guard (grants, levels, the never-allowed list, the ask-every-time names);
  - coordinate scaling between screenshot and screen;
  - checking UsR's JSON actions;
  - the action loop's limits.
- A **dry backend** in `editr-computer` that records actions against a fake screen, so CI (which
  may have no interactive desktop) runs the MCP server end to end with `fake_ai` acting as a
  driver.
- A manual test pass in a separate Windows test account with made-up files only, never your own
  session or memories, including the spike's 30 tasks.

## Phase 5: the Mac and Android

The engine pieces from Phases 1 to 4 are shared: the splitter, the `attachments` field in
`chats.rs`, `wavr_file`, the companion methods and the `editr-engine computer` MCP surface. These
platform pieces need porting:

- **Mac, formatting:** Apple's `swift-markdown` (cmark-gfm) package, turned into SwiftUI views.
  `AttributedString(markdown:)` does inline only. Highlighting through a small tokenizer or a
  package, chosen when we get there. Zero Swift warnings, and Liquid Glass for code-block headers.
- **Mac, files:** paperclip, drop and paste in `WavR.swift`; files kept in Application Support
  `ChatFiles/`; `AICommands.swift` gets the same flags as `tools.rs`. Apple Intelligence (text
  only) gets the treatment Phi-4-mini gets.
- **Mac, UsR:**
  - Actions: ScreenCaptureKit for screenshots, CGEvent for input, and the Accessibility API in
    place of UI Automation. macOS asks for Screen Recording and Accessibility permission the first
    time.
  - The small model runs through MLX or Core ML. Apple's on-device model is checked as a planner
    for UsR only mode.
  - The same guard, with Keychain Access and System Settings › Privacy added to the never-allowed
    list.
- **Android:** a commonmark-java parse into Compose (or Markwon). The chips and photo picker from
  Phase 2. For UsR, phones only approve, watch the steps and Stop; phones don't drive.
- `docs/windows-parity.md` gains rows for all three features, marking what isn't available yet.

## Order and size

| Phase | Work | Rough size |
| --- | --- | --- |
| 1 | Formatting, longer replies, shared splitter | 2–3 days |
| 2 | Attachments on Windows, AI wiring, `wavr_file`, phones read-only | 4–5 days |
| 3 | Folders on Windows | 2 days |
| 4a | UsR spike: pick the small model (scripted tasks, no app changes) | 2–3 days |
| 4b | `editr-computer`, the guard, the MCP server, Direct mode | 4–5 days |
| 4c | UsR assist and UsR only, the model download, the chat's steps view | 4–5 days |
| 5 | Mac and Android ports, UsR on the Mac included | 8–11 days |

Each phase ends with `scripts\verify-windows.ps1` (and `make verify` for shared engine changes), a
CHANGELOG line under Unreleased, and a manual pass with the fake `claude.exe`, `codex.exe` and
`agy.exe` from `fake_ai`. That fake gets an option to echo the arguments and attachments it
received, so tests can check the flags. Every screenshot uses a test vault.

## Decisions needed

1. **Attachment storage:** `%APPDATA%\EditR\ChatFiles` (recommended: keeps the vault and its
   History small, but files don't follow a saved chat to another computer), or beside the saved
   chat in the vault's `_chats/` (follows the chat, but grows the vault and History).
2. **Reply limit:** decided: 16 KB per post, up to four posts, split where Markdown allows.
3. **Owner messages:** decided: plain text, with fenced code as code blocks.
4. **Order:** decided: the Mac first; Windows is on hold on this machine.
5. **New downloads:** the Mac needed none. markdown-it and highlight.js when Windows resumes;
   commonmark-java for Android in Phase 5. UsR candidate models only during the 4a spike, each with
   its size given first.
6. **UsR's default mode:** UsR assist (recommended), Direct, or UsR only.
7. **Who may drive:** Claude Code, Codex and Gemini run by EditR (recommended for the first
   version), or also invited AI chats through MCP.
8. **UsR in the app:** keep "UsR" as the name you see, like WavR and MixR, or show a plain name
   such as "Computer use" and keep UsR only in the code.
