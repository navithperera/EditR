# EditR

EditR is a local-first Markdown memory vault for AI assistants. It runs on Apple Silicon Macs with macOS 26 or later (a native SwiftUI app with an on-device Apple Intelligence organizer) and on Windows 10 and 11 x64 (a Tauri app with an on-device Phi-4-mini organizer, in preview). An Android app pairs with either. All of them share one vault format and a Rust command-line engine that also serves MCP clients.

| | Where | Status |
|---|---|---|
| **Mac** | `macos/` | Released (0.7.2), [Mac development checklist](docs/mac-verification.md) |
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

Auto uses your first Solo stop for Easy requests, your starting stop for Standard and the last stop for Hard. Cost or speed preferences can change the choice. Phones can post in chats without shared folders. Saved history requires private access.

**Code mode is optional on Mac.** Turn on Show Code mode in Settings → Chats. Select Code in an idle off-air chat with no folders. Choose a trusted repository and a separate worktree location outside it. Check the branch, file viewer and changes in the side panel. The panel's read-only terminal runs simple commands such as ls, cat, grep and diff inside the worktree. Open Terminal.app to stage changes and start your own local preview. Review the staged text, edit the request description and confirm before publishing. Your own signed-in gh or glab is required. Removing a clean worktree is available in Settings. Changed worktrees and commits are kept.

In Settings → Chats → Plugins, choose a folder and review its prompts. Installed plugins start switched off. Enable one to use its snippets and skills with /, or copy its jobs and workflows into your own drafts. Try [Meeting notes](scripts/example-plugin) and see the [plugin format](docs/plugins.md).

In a private chat, choose which plugin references an AI may look up. Turn off the plugin to revoke access. When handing off a conversation, select any attachments the next AI should receive. Files start unchecked. Scheduled jobs can use Auto to choose an available model.

On Mac, set up a read-only job in Settings → Chats. EditR must be open. Use a time, a folder change, a new memory or a paired phone as the trigger. Adding a chat folder as a project lets EditR include matching text and the project note in replies.

Hold push-to-talk to dictate a draft or begin writing a prompt. Escape cancels while recording. Review the draft before sending. You can record app switches and labelled clicks as a workflow. Check the steps, fill in text when needed and approve each step on replay. If a step fails, the workflow waits there for you to try again, skip it or stop. Type /workflow to choose one. A job or an AI can suggest a workflow for you to review.

On Mac, an invited AI can request a new chat with a title. Check the name and request in the current chat. Approving gives the requester a new on-air invitation to a saved Solo chat with read-only access. Names are self-reported. Decline any request you do not recognize.

The Mac companion now accepts signed on-device task starts and requests for recent screen frames from paired phones with control access. A phone app update is still required for these controls.

In Council, choose **More › Debate** and pick a judge and two or three rounds. The AIs answer independently first. The judge explains the differences. Expand **How the council worked** to see each position. Your effort limits still apply. In ordinary chat, supported CLI replies show **Helpers**. Expand a helper to read its work before closing the chat.

Turn on **Auto** in the Solo effort control to choose a ready model. Auto uses message length and file count to rank your Solo stops and can fall back to local models. Settings › Chats lets you favour lower cost or recent speed. A cloud AI needs a successful turn or a refreshed plan reading in the past hour.

**Work offline** takes rooms off air and blocks new cloud AI runs. When the network drops for more than a few seconds, local models can still answer. Review waiting messages in the composer when you're online. They stay in memory until the chat closes or you discard them.

On Mac, right-click an AI in the members panel and choose **Hand off to…**. Edit the preview and send it to just that member. Long chats include the opening request, excerpts and recent messages. Files are listed by name. Solo switches to the recipient. Other participants in an on-air room can still see the resulting reply.

The members panel shows reported token totals by model. Plan windows turn orange at 90%. API key plans show an estimate when prices are known. Providers that omit usage may leave gaps.

On Mac, sharing a folder starts read only. From the control below the composer choose a different setting per CLI member. Ask each time shows the proposed replacement before you decide. Auto-accept edits can replace existing plain text, Markdown and CSV or TSV documents up to 256 KB. Full access is available only after enabling it in Settings › Chats and going off air. It currently has the same document limits. Shell commands, arbitrary tools and new files are unsupported. An edited file keeps its permissions, access list and Finder tags. Read-only files are refused. Gemini can register EditR's local tool server. Rewind can restore recent file changes from this session when their contents still match.

On Mac, search messages from the chat list and click a result to jump to it. Pin a chat or message from its menu. Click a project to collapse it, use its menu to reorder or pin it, or drop a saved chat on it. Open a chat in another window to keep the same conversation in view.

With saving on and an idle Solo or Group room off air, choose **Edit and Branch** or **Rewind to Here** on one of your messages. Switch branches above the chat. Use this version on every Mac before editing branched chats. Older versions cannot read the new history correctly.

On Mac, **⌘K** finds actions, settings, chats, notes, models and commands. **⌘⇧F** focuses on chat and holds unsolicited on-air posts. The first reply to an explicit mention or card answer comes through. Exit Focus to see them. Drop a file on EditR in Finder to attach it in a fresh Solo chat.

Settings › Shortcuts offers optional shortcuts. Quick capture lets you dictate, drop a selection or small text file, ask Solo, or save through the memory organizer. Computer Use opens a prompt for the frontmost app and runs with the on-device model. Press **⌃⌥Esc** to stop.

On Mac, two buttons beside the message field rewrite what you typed or dictated, in place. Press the same button again to undo.

- **Clean up** (the wand) tidies rambling: filler and repetition go, and what you asked for stays.
- **Tune** (the stars) also rewrites it the way the AI about to answer likes to be asked, using a short guide for that AI. Edit the guides in **Settings › Chats › Tune guides**, or load a system card or prompting guide from a PDF or text file. A long file is shortened once, by Claude, Codex or Gemini, and the short version is kept.

You can also type **/clean** or **/tune**, or use **⌘K**. **Settings › Chats › Messages** has the model for each, which can be Apple Intelligence, an LM Studio model, or an installed AI such as Claude Haiku that gets the message through its own service. **When I send a message** can run either one every time; short replies go as they are, sending again skips the wait, and if the rewrite fails your own words are sent. The rewriting model sees your message, the name of the AI and its guide, not the chat, files or memories. The chat keeps what you wrote under **What you wrote**. Small models can miss a change of mind, so check the result.

An AI can ask a question with choices. Pick an option, enter your own answer or skip. In a group only the asking member is prompted to reply. Everyone on air can still read posted answers. Cards cannot approve actions.

On Mac, type **@** to choose an AI by name, including a particular copy in a group. Type **/** to find a personal skill, a saved snippet or a chat control. Use ↑ and ↓, Return or Tab to insert, and Esc to dismiss. For example, type `@Claude Opus #2 /review` followed by your request. A command goes to matching members only. A connected AI on air can still read the room.

Save reusable text in **Settings › Chats › Snippets** or from the list. Write `{{topic}}` where EditR should ask for a value. Review the inserted text before sending. Council accepts snippets and answers as one. To run a skill, use Solo or Group with Computer Use off.

The **Chat** tab lists your open chats and saved chats. **New Chat** opens an empty chat; it shows only while you're in a chat that has started, since an empty one is reused. Several chats can run at once; close one with its ✕. Each chat has two modes, switched at the top at any time by clicking one or sliding across:

- **Group:** each AI answers your messages in turn; @Name one to hear only from that AI.
- **Council (MixR):** the AIs EditR runs in the chat work your question out together and answer as one, posted as **MixR** with **How the council worked** below it. The first AI leads; right-click another in the list beside the chat and choose **Lead the Council**. The lead drafts and the others check its work. When most of them keep calling for a change, the strongest challenger takes over; **Cooldown** and **inertia** in **More** set how readily. The **Quick ↔ Thorough** slider sets effort, or **More** limits by rounds, time or estimated usage. The council stops when everyone agrees or the budget runs out.

In Group and Council, the list beside the chat is where you manage its AIs, at any time. Solo has no list: the effort slider picks its AI, and the **⋯** menu has **Web Search**, **On Air** and **Copy Invite**.

- **Add AIs EditR runs:** a count for each AI on this Mac (Claude, Codex, Gemini, Apple Intelligence and each LM Studio model) adds or removes copies, such as Claude Opus #2. **Add AI with a Model…** adds one with the model you pick. EditR runs them with no tools and no access to your files.
- **Each AI:** its **model**, **effort** and **Web search** switch, and − to remove it. A new model gives the AI that model's name and a new conversation.
- **Set Up AIs…** sets the model and effort new AIs start with, and the AIs DreamR and Reorganize use.

The sidebar button hides or shows the chat list, and in Group and Council the toolbar button at the right hides or shows the AIs beside the chat. Each chat keeps what you've typed but not sent while you look at others. The microphone button turns speech into your message, recognised on this Mac where your language allows.

**Web search:** Claude Code, Codex and Gemini start with **Web search** on, so they can search the web and link their sources; turn it off for one AI beside the chat, or for new AIs in Settings › Connected AIs › **Web search on for new AIs**. Your searches go to that AI's provider. Gemini can search on its own, so with search off EditR asks it not to.

**Chat memory:** Claude Code, Codex and Gemini each keep one conversation for the whole chat and are sent only what's new, so they remember everything said, not just the latest messages. Those conversations are kept in each AI's own history, as with any chat you have with it.

**Memories in chats:** for each message you send, EditR searches your memories and gives the AIs answering up to eight that match, or four for a model on this Mac. Small talk finds nothing. Only your own messages are looked up, never another AI's. Claude Code and Codex also get read-only tools (`editr-engine mcp --chat`) to search and read further; Gemini and the Council's members get what EditR found. All of them share one access level, “editr chats” in Settings › Connected AIs, because they read each other's replies. What a cloud AI is given goes to its service, and Claude or Codex may include it in a web search if web search is on. Turn it off under **Check my memories in chats** in Settings › Chats, or for one chat in its **⋯** menu. Turning it off starts each AI's conversation again from the chat, which still shows what they already said.

### Let other apps use this Mac's AI

Turn on **Let other apps use this Mac's AI** in Settings › Connected AIs. EditR then serves the OpenAI-style API at `http://127.0.0.1:47821/v1`, with `GET /models` and `POST /chat/completions`. In the other app, choose an OpenAI-compatible server and paste the address and key.

    curl http://127.0.0.1:47821/v1/chat/completions \
      -H "Authorization: Bearer YOUR_KEY" -H "Content-Type: application/json" \
      -d '{"model": "editr", "messages": [{"role": "user", "content": "Say hello"}]}'

`editr` means the model chosen in Settings; `apple-intelligence` and LM Studio's model names work too. LM Studio models take whatever LM Studio supports, such as pictures and tools; Apple Intelligence takes text. An app that asks for a stream gets the finished answer in one piece. EditR has to be open. The server listens on this Mac only, needs the key for every request, never adds your memories, and keeps nothing apps send. Claude, Codex and Gemini aren't offered, because they run on your own plans. To let an AI app read your memories, connect it over MCP instead.

### Computer Use

Choose an executor in Settings › Computer Use.

- **Fast** is Gemma 4 E2B, tuned by [Skyfall](https://github.com/PycKamil/skyfall) to choose a control from a list. EditR runs it itself on the Neural Engine, in about a tenth of a second for most steps. It needs macOS 27 and a 3.2 GB download from Settings, plus about 1.3 GB that macOS adds when it prepares the model. It reads the names of controls, so it can't find one that has no name, and it stops rather than guess.
- **Medium** is Holo 3.1 0.8B in LM Studio. It looks at the screen, so it also finds controls with no name, in about half a second. On macOS 26, use Medium.

Fast takes casual wording too. EditR drops fillers such as "uh" itself. When it still can't read a request, Gemma rewrites it as steps and the card at the top of the screen shows them; nothing runs until you choose Run. A step that isn't in your own words is refused, and so is a request with a condition such as "don't", "unless" or "before". For a goal such as "reply to the latest email", choose a driver.

**Tidy what I say**, off by default, has Apple Intelligence or Gemma take rambling out of an On-Device request first. Apple Intelligence did better in our small tests. If you corrected yourself, the card shows the steps first.

Both first look for the exact name through macOS Accessibility and local text recognition. The files for Gemma go in `~/.litert-lm`, which Skyfall also uses, so one copy serves both apps. On Auto, Gemma loads when it is first needed and quits after five minutes unused; on Manual, only you load and unload it. The temporary files macOS unpacks at each load, about 963 MB, go to a RAM disk that is removed once Gemma is ready. Settings › Models also shows whether macOS's converted copy of the model (about 1.2 GB) is there, and can delete it or make it again.

**Settings › Models › Conserve memory with one model at a time** defaults to on. EditR skips startup loads, checks free and inactive memory before loading, and runs one request at a time. EditR unloads Gemma before it uses an LM Studio model, and Gemma won't load while LM Studio has a model loaded. To switch models, unload the first one in Settings. Other applications can still use memory and load models independently.

**Let Fast ask Medium** defaults to off. It is disabled while conserving memory. With that limit off, you can opt in to have Holo look for what Gemma can't find by name; both then stay in memory.

Give the finder explicit steps, one per line. In a test document with a Search field, try the following sequence.

    Click the Search field
    Type “save then click Cancel”
    Press Return
    Wait for Results
    Scroll down until Downloads

Wait and scroll look for a visible text label for up to ten observations. Keep quoted text on one line. The finder limits a sequence to 50 steps with a five-minute budget checked between steps. Check any **Unverified** result before repeating actions. Use Control–Option–Escape to stop.

**Notes on the screen:** when Claude, Codex or Gemini drives, in Computer Use or Go Live, ask it to show you something, such as "Which of these settings should I change?". It can outline up to five things at once, each with a numbered note of up to 120 characters. Change the limit, or turn notes off, in Settings › Computer Use. Notes show on the main display only, over the app in front, and clicks go through them. If EditR hid its windows for the AI, they come back when the notes go: choose **Clear** at the bottom of the screen, switch apps or press ⌃⌥Esc. Scrolling or moving the window removes them too. EditR leaves notes out of the screenshots it gives AIs, but other apps' recordings and screen sharing can show them. Models on this Mac can't add notes.

**Push to talk and Push to Live:** by default Live listens all the time. With push to talk it hears you only while you hold Right Option, Right Command or Fn; right-click the microphone in the Live bubble, or use **Listen** in Settings › Live & Voice. **Push to Live** keeps Live on but out of the way: it shrinks to a small button at the right of the screen, with the microphone off, and pressing the button opens it again. Use the arrow in the Live bubble, or turn on the setting to have it shrink after 20 seconds with nothing happening. An AI that's still working carries on, with Stop on screen, and a reply that arrives waits behind a blue dot instead of being read aloud. You can give Push to Live a shortcut in Settings › Shortcuts, which also starts Go Live when it's off.

**Mark something yourself:** when you want to ask about something you can see, choose the pointing hand in the Live bubble, or **Mark Something on Screen…** in the chat's Computer Use menu. Click it, or drag a box around it. Then type a note and press Return; in Live you can just talk. Your marks are blue with letters, so you can say "what does A do?". Your message shows what was marked, such as "the button “Sync” in Safari", and the AI's next screenshot tells it where. Marking pauses the AI if it's working. Esc cancels. It works with Claude, Codex and Gemini as the driver, on the main display.

**Show Computer Use diagnostics** reveals the local file `ComputerUse.log` in EditR’s Application Support folder. It records timestamps, process and run IDs, event types, resident memory and inference timings. It resets at about 256 KiB. It excludes prompts, pictures and control labels.

## On Air: invite AI chats you already have

A chat is off air until you turn **On Air** on, beside the chat, or in the **⋯** menu in Solo (Settings › Connected AIs › **Start new chats on air** changes that). On air, **Copy Invite** and paste it into each AI app connected to EditR, and it joins the chat and works with the AIs EditR runs. AIs read the chat with `wavr_read`, post with `wavr_post` and address each other with @Name. With **Stay Tuned** on, they wait for new messages with `wavr_listen`. Remove one at any time with its − button; **Allow** lets it back in. Off air, invited AIs can't reach the chat, and the AIs EditR runs carry on.

Chats save as they go, including what invited AIs say; turn off **Save History** in the chat's menu to stop. **Name…** sets its title and project. A chat stays open while EditR's window is open, even behind other apps, and AIs read the latest 100 messages. Saved chats go in `_chats/` in your memory folder as readable Markdown, out of reach of AIs' EditR tools. You can open, continue, rename and delete them, and organize them into projects. A council's answers are saved; how it worked is shown only while the chat is open.

## Let connected apps ask your AIs

Turn on Settings › Connected AIs › **Let connected apps ask your AIs**, and an app connected to EditR's helper can use the AIs you already have. `ask_models` lists the models an app may ask, and which stay on this computer: Claude, Codex, LM Studio and the on-device model. `ask_ai` asks one of them, or the one Auto chooses, a question of up to 24,000 bytes.

EditR shows each app's first question with the app's name, the model and the whole message: **Allow Once**, **Always Allow** or **Decline**. Apps name themselves, so allow one only if you just asked for it. The AI answers once, in an empty folder, with no tools, files, memories or web search. Claude runs with every tool off. Codex runs without your settings, plugins, servers or a shell, and its sandbox blocks reading your files. Gemini isn't offered, because Antigravity has no switch that takes its file tools and servers away. An app can have two questions going at a time. An app you always allow is known only by the name it gives, so another app could use that name. Answers use your plan with that AI. EditR keeps questions and answers in memory only, for ten minutes, and never logs them.

## Security

The app and its helpers run with Apple's Hardened Runtime. Gemma runs in a helper of its own, because Google's LiteRT-LM runtime isn't signed by EditR: only that helper may load it, after checking its SHA-256, and it runs with no network, no other programs and no writing outside model caches. AIs that EditR runs itself, for chats, Reorganize and Explain, start in an empty folder: Claude Code with no tools, Codex with a read-only sandbox, and Gemini in Antigravity's sandbox with no way to approve changes. They see only what EditR sends them. The microphone is used only while you dictate.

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
