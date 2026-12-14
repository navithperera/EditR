# EditR

EditR is a local-first Markdown memory vault for AI assistants. It runs on Apple Silicon Macs with macOS 26 or later (a native SwiftUI app with an on-device Apple Intelligence organizer) and on Windows 10 and 11 x64 (a Tauri app with an on-device Phi-4-mini organizer, in preview). An Android app pairs with either. All of them share one vault format and a Rust command-line engine that also serves MCP clients.

| | Where | Status |
|---|---|---|
| **Mac** | `macos/` | Released (0.5.7) |
| **Windows** | `windows/`, [see below](#editr-on-windows-preview) | Preview, on the `feature/windows` branch |
| **Android** | `android/`, [see below](#editr-for-android) | Companion app for the Mac and the Windows PC |

## Open EditR

This section is for the Mac app; for Windows, see [EditR on Windows](#editr-on-windows-preview).

From this checkout, open the Release app after building it.

```sh
open build/Xcode/Build/Products/Release/EditR.app
```

Choose **Create New Second Brain** and pick a folder, or **Open Existing Folder / Obsidian Vault**. Each memory is a Markdown file in `profile/`, `projects/`, `knowledge/` or `journal/`. EditR shows only these folders, plus `_inbox/` and the protocol files, to the atlas, search, summaries and AIs. Its search index and history are kept separately, in EditR's own data folder. To move your memories, for example into iCloud Drive, choose Settings › Memory Folder › **Move…**. EditR copies and checks them, then uses the copy, and the originals stay as a backup.

Every statement can carry a tag saying which AI it came from, when it was learned, when it took effect and how sensitive it is. The full passage behind it is kept beside the note. History keeps every version of every note, and you can restore any of them.

**⌘N** creates a note, **⌘K** searches, **⌘S** saves the current draft, **⇧⌘B** opens Share with Other AIs and **⇧⌘R** opens Reorganize with AI. In Settings › General, choose **Native** for system controls, **Folio** for warm paper and serif or sans headings, **Bloom** for tonal surfaces based on your accent, or **[Retro](Design/RETRO.md)** for crisp geometry and pixel illustrations. Choose a list or tiles for Home and set fonts separately for each style. You can change style while editing. System, Daylight and Midnight control appearance separately. Turn on **Keep EditR in the menu bar** in Settings › General for a menu bar panel. It shows a small Atlas, changes waiting for review, a quick way to add a memory, search, and whether the chat is on air.

## Explore your memories

**Atlas** draws your memories in Orbit, Canopy, Clusters, Map or List. Select a note and choose **Contents** to see its statements under each heading, with their sources. There you can add sections, move statements between them, reorder headings, or remove a heading but keep its statements. Use the toolbar or press **⌘1** for Home, **⌘2** for Atlas and **⌘3** for Chat. The sidebar holds the list for where you are: recent notes on Home, every memory in Atlas, your chats in Chat. Home highlights pending reviews and conflicts above your collections. Select a row to browse it, then choose **‹ Home** to return. **Organize** groups checks, reorganization, tidying, imports and briefing export. **Check Memories** finds near-duplicates, statements that combine several facts, statements outside any heading, a status the note contradicts (such as an active project that says it ended) and missing Related links, and can suggest fixes.

Search finds exact words. With Settings › Search › **Search by meaning** on, it also finds related wording. This uses Apple's on-device language model.

## AI changes

Settings › AI Changes chooses **Ask me first** (the default) or **Apply at once**. With Ask me first, AI changes wait in the **Review Queue** until you approve or reject them, one by one or with **Approve All**. **Conflicts** holds contradictions EditR can't settle on its own.

There are several ways to bring in memories. In **Share with Other AIs** (⇧⌘B):

- **Bring in memories from an AI:** copy the export prompt into ChatGPT or another AI, then paste its reply. Apple Intelligence files each fact into the right note. If organizing fails, the original goes to the inbox.
- **Ask connected AIs:** tick AIs invited to a chat and ask them in one message to compare what they know about you with your whole Memory Atlas. They send what's missing, and corrections, through EditR's tools. Each AI shows whether it has replied and how many of its changes wait for review.
- **Give an AI your memories:** copy a summary of chosen folders, at the length you choose, into any chat.

**Reorganize with AI** (⇧⌘R, a note's ⋯ menu or Home) rewrites chosen memories by your instruction, typed or spoken.

- **Which AI:** Claude Sonnet by default, or Codex at medium effort when Claude Code isn't installed. **More** chooses another AI, model and effort, Apple Intelligence or LM Studio on this Mac, or the MixR council.
- **What the AI sees:** only the memories you chose. It can't change any others.
- **Checking and undoing:** you see every change before it's saved. Applying keeps a backup outside your memory folder, and **Revert** puts every note back as it was for one day. After that the backup is deleted, and History still has every version.

## DreamR

Settings › DreamR runs a full audit and reorganization of your memories with the AI you choose: Claude, ChatGPT through Codex, Gemini through Antigravity, an LM Studio model, Apple Intelligence or the MixR council. Run it with **Dream Now**, or every day, week or month once your Mac has been idle for 15 minutes while EditR is open. A dream rewrites notes so AIs read them easily, merges duplicates without dropping facts, and gives every note a place on the memory map and Related links, so the Memory Atlas reads cleanly. Notes marked private, or holding private statements, are left out. You review each change before applying, and **Revert** undoes a dream for 7 days.

## Connected AIs

Settings › Connected AIs copies a setup code for Claude Desktop, Claude Code, ChatGPT and Codex, Cursor, Google Antigravity or LM Studio. The code includes the helper's path. If you move the app, copy it again. Connected AIs get 15 tools to:

- read the overview and notes;
- search;
- save memories and record end-of-session summaries;
- send memory dumps;
- manage their pending changes;
- record facts you confirm.

For each AI, you set which sensitivity levels it may see, and how much it gets when it reads a note:

- **Brief:** statements only.
- **Standard:** the note as saved.
- **Full:** the note plus each statement's source passage.

Notes are always saved in full.

**Permission requests:** EditR can answer Claude Code's, Codex's and Antigravity's requests to run a command or change a file. Turn this on per app in Settings › Connected AIs. Each request appears in EditR and in the menu bar with the exact command and **Allow**, **Deny** (with an optional note) and **Ask There**. **Explain** describes it in plain words, using Apple Intelligence, your installed AI apps or the AI in the chat. If you don't answer in time, or EditR is closed, the app asks you itself.

## Chat

The **Chat** tab lists your open chats and saved chats. **New Chat** opens an empty chat; it shows only while you're in a chat that has started, since an empty one is reused. Several chats can run at once; close one with its ✕. Each chat has two modes, switched at the top at any time:

- **Group:** each AI answers your messages in turn; @Name one to hear only from that AI.
- **Council (MixR):** the AIs EditR runs in the chat work your question out together and answer as one, posted as **MixR** with **How the council worked** below it. The first AI leads; right-click another in the list beside the chat and choose **Lead the Council**. The lead drafts and the others check its work. When most of them keep calling for a change, the strongest challenger takes over; **Cooldown** and **inertia** in **More** set how readily. The **Quick ↔ Thorough** slider sets effort, or **More** limits by rounds, time or estimated usage. The council stops when everyone agrees or the budget runs out.

The list beside each chat is where you manage its AIs, at any time:

- **Add AIs EditR runs:** a count for each AI on this Mac (Claude, Codex, Gemini, Apple Intelligence and each LM Studio model) adds or removes copies, such as Claude Opus #2. **Add AI with a Model…** adds one with the model you pick. EditR runs them with no tools and no access to your files.
- **Each AI:** its **model**, **effort** and **Web search** switch, and − to remove it. A new model gives the AI that model's name and a new conversation.
- **Set Up AIs…** sets the model and effort new AIs start with, and the AIs DreamR and Reorganize use.

The sidebar button hides or shows the chat list, and the toolbar button at the right hides or shows the AIs beside the chat. Each chat keeps what you've typed but not sent while you look at others. The microphone button turns speech into your message, recognised on this Mac where your language allows.

**Web search:** Claude Code, Codex and Gemini start with **Web search** on, so they can search the web and link their sources; turn it off for one AI beside the chat, or for new AIs in Settings › Connected AIs › **Web search on for new AIs**. Your searches go to that AI's provider. Gemini can search on its own, so with search off EditR asks it not to.

**Chat memory:** Claude Code, Codex and Gemini each keep one conversation for the whole chat and are sent only what's new, so they remember everything said, not just the latest messages. Those conversations are kept in each AI's own history, as with any chat you have with it.

### Computer Use

Choose an executor in Settings › Computer Use. Fast uses the configured local finder, macOS Accessibility and local text recognition. **Settings › Models › Conserve memory with one model at a time** defaults to on. EditR skips startup loads, checks free and inactive memory before loading, and sends one LM Studio request at a time. To switch models, unload the first one in Settings. Other applications can still use memory and load models independently.

**Auto retry with Holo Medium** defaults to off. It is disabled while conserving memory. With that limit off, you can opt in to retry a conflicting label with a loaded local Holo 4B.

Give the finder explicit steps, one per line. In a test document with a Search field, try the following sequence.

    Click the Search field
    Type “save then click Cancel”
    Press Return
    Wait for Results
    Scroll down until Downloads

Wait and scroll look for a visible text label for up to ten observations. Keep quoted text on one line. The finder limits a sequence to 50 steps with a five-minute budget checked between steps. Check any **Unverified** result before repeating actions. Use Control–Option–Escape to stop.

**Show Computer Use diagnostics** reveals the local file `ComputerUse.log` in EditR’s Application Support folder. It records timestamps, process and run IDs, event types, resident memory and inference timings. It resets at about 256 KiB. It excludes prompts, pictures and control labels.

## On Air: invite AI chats you already have

A chat is off air until you turn **On Air** on, at the top of the chat or beside it (Settings › Connected AIs › **Start new chats on air** changes that). On air, **Copy Invite** and paste it into each AI app connected to EditR, and it joins the chat and works with the AIs EditR runs. AIs read the chat with `wavr_read`, post with `wavr_post` and address each other with @Name. With **Stay Tuned** on, they wait for new messages with `wavr_listen`. Remove one at any time with its − button; **Allow** lets it back in. Off air, invited AIs can't reach the chat, and the AIs EditR runs carry on.

Chats save as they go, including what invited AIs say; turn off **Save History** in the chat's menu to stop. **Name…** sets its title and project. A chat stays open while EditR's window is open, even behind other apps, and AIs read the latest 100 messages. Saved chats go in `_chats/` in your memory folder as readable Markdown, out of reach of AIs' EditR tools. You can open, continue, rename and delete them, and organize them into projects. A council's answers are saved; how it worked is shown only while the chat is open.

## Security

The app and its helper run with Apple's Hardened Runtime. AIs that EditR runs itself, for chats, Reorganize and Explain, start in an empty folder: Claude Code with no tools, Codex with a read-only sandbox, and Gemini in Antigravity's sandbox with no way to approve changes. They see only what EditR sends them. The microphone is used only while you dictate.

## EditR for Android

The Android app in `android/` connects to EditR on your Mac or Windows PC over your network. On the Mac (or the PC), open Settings › Devices and choose **Pair a Phone**; on the phone, scan the QR code (or type the code) and check that both screens show the same number. Settings › Devices sets what each phone may do: read only, suggest changes for your review, or full access; which memories it sees; chats; and whether it may answer AI apps' permission requests. Allow and Deny on the phone need its fingerprint, face or screen lock. The phone reaches the computer only while EditR is open; turn on Show EditR in Menu Bar to keep it reachable with the window closed.

### Another Mac

Settings › Devices also links two Macs. On one, choose **Pair a Phone or Mac**; on the other, choose **Connect to Another Mac**, type the code and compare the number. Open the linked Mac to browse and search its memories without copying them, and to let AIs on this Mac read them too, labelled by Mac. **Add to This Mac** brings over what this Mac lacks, after a preview, through the Review Queue by default. **Replace This Mac's Memories** is for moving to a new Mac: it asks you to type the other Mac's name and keeps a backup for 30 days.

Build it with `make android`, or install it on a phone connected by USB with `make android-install` (turn on USB debugging in the phone's developer options first).

## EditR on Windows (preview)

EditR for Windows lives in `windows/` on the `feature/windows` branch, which is not merged into `main` yet; [docs/windows-parity.md](docs/windows-parity.md) lists every Mac feature and where it stands, including what can't match exactly. The engine runs on Windows 10 and 11 (x64): the vault, search, the Review Queue, history and all 14 MCP tools, with the same vault format and the same channel to the app (named pipes in place of CFMessagePort).

The app (in `windows/`, built with Tauri) now covers daily use: Home, notes with Edit, Split and Preview, Quick Search (Ctrl+K), the Review Queue, Conflicts, the Timeline, Check Memories, Share with Other AIs, Settings (General, Editor, Memory Folder, AI Changes, Search, Connected AIs, Atlas), the Memory Atlas (Orbit, Canopy, Clusters, Map and a List view, with Contents for each memory) and a tray panel with the mini atlas. It has the Mac's three styles, with Native following Windows 11: Segoe UI Variable, Mica and your accent colour. Settings › Devices pairs the Android app with your PC as with a Mac, and links your PC with a Mac or another PC to browse, add or replace memories. The first time phones can connect, Windows asks whether EditR may use the network: choose Allow for private networks. It also runs AIs itself, as the Mac does: chats in Group or Council mode with Claude Code, Codex, Gemini (through Antigravity), LM Studio and Ollama, AI apps' permission requests answered on the PC or a phone, Reorganize with AI, DreamR and Ask connected AIs. It has its own AI on the PC too, where the Mac uses Apple Intelligence: Phi-4-mini, downloaded once in Settings › On-Device AI, files memories from other AIs, organizes the Inbox and branches, suggests sections, titles changes, explains requests and can join chats, alongside search by meaning and Whisper dictation, all without memories leaving the PC. Ollama's models sit beside LM Studio's.

To run the app from source, install Node.js 20 or newer as well, then:

```powershell
cd rust; cargo build --release -p editr-engine; cd ..\windows
npm ci
npm run engine
npm run tauri dev
```

To try the engine with an AI app, build it (Rust 1.88 or newer with the Visual Studio C++ Build Tools), create a memory folder, then add it to your AI app:

```powershell
cd rust; cargo build --release -p editr-engine; cd ..
rust\target\release\editr-engine.exe vault init --path "$env:USERPROFILE\EditR Test" --name "Test" --json
claude mcp add editr -- "$PWD\rust\target\release\editr-engine.exe" mcp
```

For Claude Desktop, add `"editr": {"command": "C:\\path\\to\\editr-engine.exe", "args": ["mcp"]}` under `mcpServers` in `%APPDATA%\Claude\claude_desktop_config.json`. Settings and the index live in `%APPDATA%\EditR`. Settings › Connected AIs in the app writes this setup code for you, with the engine's path filled in.

## Build and verify

Use full Xcode with the macOS 26 or newer SDK, Apple Silicon, and Rust 1.88 or newer. The first dependency fetch needs network access.

```sh
make fetch
make verify
make install
```

`make verify` runs the Rust tests, formatting and lint checks, and the SQLite resource tests. It builds the Apple Silicon helper exactly as Xcode does, runs a real MCP stdio client and the Memory Atlas checks against that binary in temporary vaults, then builds the Release app. It confirms the embedded helper is byte-identical to the tested one, and checks its configuration response and the app signature. Run `make` to list every task. [CONTRIBUTING.md](CONTRIBUTING.md) covers the development loop, the organizer evaluation and releases.

## Use the engine

```sh
engine="build/Xcode/Build/Products/Release/EditR.app/Contents/Helpers/editr-engine"
"$engine" --help
"$engine" config get --json
"$engine" search --query "preferences" --limit 5 --json
```

For isolated testing, set `EDITR_SUPPORT_DIR` to a temporary directory before invoking the engine. The normal application support directory is `~/Library/Application Support/EditR`. See [ARCHITECTURE.md](ARCHITECTURE.md) for the storage and reconciliation details.

## License

EditR is released under the [MIT License](LICENSE). The bundled fonts Newsreader, Plus Jakarta Sans and JetBrains Mono are under the SIL Open Font License; their licenses are in `macos/EditR/Fonts`.
