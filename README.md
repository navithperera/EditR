# EditR

EditR is a local-first Markdown memory vault for Apple Silicon Macs running macOS 26 or later. It includes a native SwiftUI app, an on-device Apple Intelligence organizer, and a Rust command-line engine that also serves MCP clients.

## Open EditR

From this checkout, open the Release app after building it.

```sh
open build/Xcode/Build/Products/Release/EditR.app
```

Choose **Create New Second Brain** and pick a folder, or **Open Existing Folder / Obsidian Vault**. Each memory is a Markdown file in `profile/`, `projects/`, `knowledge/` or `journal/`. EditR shows only these folders, plus `_inbox/` and the protocol files, to the atlas, search, summaries and AIs. Its search index and history are kept separately, in EditR's own data folder. To move your memories, for example into iCloud Drive, choose Settings › Memory Folder › **Move…**. EditR copies and checks them, then uses the copy, and the originals stay as a backup.

Every statement can carry a tag saying which AI it came from, when it was learned, when it took effect and how sensitive it is. The full passage behind it is kept beside the note. History keeps every version of every note, and you can restore any of them.

**⌘N** creates a note, **⌘K** searches, **⌘S** saves the current draft, **⇧⌘B** opens Share with Other AIs and **⇧⌘R** opens Reorganize with AI. Settings is one window covering General, Editor, Memory Folder, AI Changes, Search, Connected AIs and Memory Atlas. Every option is explained in plain words. Settings › General chooses a style: **Native** (like Apple's own apps, with your Mac's accent colour), **Folio** (warm editorial: parchment, serif or sans headings and earthy accents) or **Bloom** (Material You: tonal colours from your accent colour and rounded pills). Turn on **Keep EditR in the menu bar** in Settings › General for a menu bar panel. It shows a small Memory Atlas, changes waiting for review, a quick way to add a memory, search, and whether WavR is on air.

## Explore your memories

**Memory Atlas** draws your memories in Orbit, Canopy, Clusters or Map. Select a note and choose **Contents** to see its statements under each heading, with their sources. There you can add sections, move statements between them, reorder headings, or remove a heading but keep its statements. **Overview** shows recent notes and common actions. **Check Memories** finds near-duplicates, statements that combine several facts, statements outside any heading, a status the note contradicts (such as an active project that says it ended) and missing Related links, and can suggest fixes.

Search finds exact words. With Settings › Search › **Search by meaning** on, it also finds related wording. This uses Apple's on-device language model.

## AI changes

Settings › AI Changes chooses **Ask me first** (the default) or **Apply at once**. With Ask me first, AI changes wait in the **Review Queue** until you approve or reject them, one by one or with **Approve All**. **Conflicts** holds contradictions EditR can't settle on its own.

There are several ways to bring in memories. In **Share with Other AIs** (⇧⌘B):

- **Bring in memories from an AI:** copy the export prompt into ChatGPT or another AI, then paste its reply. Apple Intelligence files each fact into the right note. If organizing fails, the original goes to the inbox.
- **Ask connected AIs:** tick AIs in the WavR room and ask them in one message to compare what they know about you with your whole Memory Atlas. They send what's missing, and corrections, through EditR's tools. Each AI shows whether it has replied and how many of its changes wait for review.
- **Give an AI your memories:** copy a summary of chosen folders, at the length you choose, into any chat.

**Reorganize with AI** (⇧⌘R, a note's ⋯ menu or Overview) rewrites chosen memories by your instruction, typed or spoken.

- **Which AI:** Claude Sonnet by default, or Codex at medium effort when Claude Code isn't installed. **More** chooses another AI, model and effort, Apple Intelligence or LM Studio on this Mac, or the MixR council.
- **What the AI sees:** only the memories you chose. It can't change any others.
- **Checking and undoing:** you see every change before it's saved. Applying keeps a backup outside your memory folder, and **Revert** puts every note back as it was for one day. After that the backup is deleted, and History still has every version.

## DreamR

Settings › DreamR runs a full audit and reorganization of your memories with the AI you choose: Claude, ChatGPT through Codex, Gemini through Antigravity, an LM Studio model, Apple Intelligence or the MixR council. Run it with **Dream Now**, or every day, week or month once your Mac has been idle for 15 minutes while EditR is open. A dream rewrites notes so AIs read them easily, merges duplicates without dropping facts, and gives every note a place on the memory map and Related links, so the Memory Atlas reads cleanly. Notes marked private, or holding private statements, are left out. You review each change before applying, and **Revert** undoes a dream for 7 days.

## Connected AIs

Settings › Connected AIs copies a setup code for Claude Desktop, Claude Code, ChatGPT and Codex, Cursor, Google Antigravity or LM Studio. The code includes the helper's path. If you move the app, copy it again. Connected AIs get 14 tools to:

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

**Permission requests:** EditR can answer Claude Code's, Codex's and Antigravity's requests to run a command or change a file. Turn this on per app in Settings › Connected AIs. Each request appears in EditR and in the menu bar with the exact command and **Allow**, **Deny** (with an optional note) and **Ask There**. **Explain** describes it in plain words, using Apple Intelligence, your installed AI apps or the AI in the WavR room. If you don't answer in time, or EditR is closed, the app asks you itself.

## Chat

The **Chat** tab holds WavR and MixR. Switch between them at the top of its list. Each list shows your open chats, and **New WavR Chat** or **New MixR Chat** opens another, so several rooms can be on air and several councils can work at once. Close a chat with its ✕. Each chat shows its members beside it.

**Web search:** turn on **Web search** for a member in MixR's list, and Claude Code, Codex or Gemini can search the web and link their sources, in MixR and in WavR chats. Your searches go to that AI's provider. Gemini can search on its own, so with search off EditR asks it not to.

**Chat memory:** in a WavR chat, Claude Code, Codex and Gemini each keep one conversation for the whole chat and are sent only what's new, so they remember everything said, not just the latest messages. Those conversations are kept in each AI's own history, as with any chat you have with it.

## WavR

WavR is a group chat between you and your AIs. In **Chat**, choose **WavR** and **Go on Air**, then paste the invitation into each AI app connected to EditR. AIs read the room with `wavr_read`, post with `wavr_post` and address each other with @Name. With **Stay Tuned** on, they wait for new messages with `wavr_listen`. Apple Intelligence and LM Studio models can join as on-device members and reply in the app.

**New Chat** opens a room for working with your AIs together. Choose the AIs EditR runs in it: Claude Code, Codex and Gemini (each with no tools and no access to your files), Apple Intelligence and LM Studio models, including extra copies set up in MixR, such as Claude Opus #2. Each one answers your messages in turn; @Name one to hear only from that AI. AI chats you already have can join with the invite too. A new chat saves its history as it goes; turn off **Save history** in New Chat to keep it in memory only. **Name…** sets its title and project.

The room stays on air while EditR's window is open, even behind other apps. It keeps the latest 100 messages in memory. **End Room** offers to save a Go on Air chat; a chat that saves as it goes just ends. A continued chat keeps saving to the same file. Saved chats go in `_chats/` in your memory folder as readable Markdown, out of reach of AIs' EditR tools. You can open, continue, rename and delete them, and organize them into projects.

## MixR

MixR makes several AIs answer as one. EditR runs the members itself: your installed Claude Code and Codex, Gemini through Antigravity, Apple Intelligence, and LM Studio models. Each has its own model and effort, and none gets tools or access to your files. **Add Another** seats a second or third copy of the same AI, such as Claude Opus #2, so several copies of one AI can work a question together.

- **Leadership:** the first member that's on leads. Drag to reorder. The lead drafts and the others check its work. When most of them keep calling for a change, the strongest challenger takes over. **Cooldown** and **inertia** in **More** set how readily the lead changes.
- **Effort:** the **Quick ↔ Thorough** slider sets it. **More** limits by rounds, time or estimated usage instead.
- **Finishing:** the council stops when everyone agrees or the budget runs out. You get one answer, with **How the council worked** below it.
- **Discussion and voice:** each MixR chat posts its council's discussion to its own room; **Discussion** shows it. The microphone button turns speech into your question, recognised on this Mac where your language allows.

## Security

The app and its helper run with Apple's Hardened Runtime. AIs that EditR runs itself, for MixR, Reorganize and Explain, start in an empty folder: Claude Code with no tools, Codex with a read-only sandbox, and Gemini in Antigravity's sandbox with no way to approve changes. They see only what EditR sends them. The microphone is used only while you dictate.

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
