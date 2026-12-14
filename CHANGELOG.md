# Changelog

## Unreleased

- Windows adds Computer Use access for paired phones in Settings › Devices. Follow and stop shares basic progress. Control also shares approval pictures, accepts signed answers and lets you pause, resume or post to the current live group chat. Access starts off.

- Windows Computer Use adds Crew. Give workers distinct names, choose local or cloud executors and review who can see the window. Workers take turns on the approved Notepad editor.

- Windows On-Device can check for labels and request scrolling in an approved background Notepad editor. A plan that needs foreground input requires Borrow the screen before it starts.

- Windows adds Go Live to Home and group chats. Start Listening sends spoken messages to the current chat after a pause. Choose a local voice in Settings › Voice or keep playback silent.

- Windows adds Hybrid and Tandem for the approved Notepad editor. A planner can delegate numbered steps to this PC or a second AI. Choose a pace and review who receives screenshots before starting. A local model can also draft steps for review.

- Windows Computer Use can review a list of local Notepad steps before you share the window. On-Device looks for controls and text on this PC. You can also choose a local vision finder. Unsupported commands stop the plan before input.

- Windows adds Settings › Models. See what LM Studio has loaded, load or unload a model, choose one for startup or set up Fast and Medium vision models. Chat shows which local models are loaded. Direct remembers Computer Use effort separately for each driver model.

- Windows adds a first Direct mode for one open Notepad window. From Chat, open Computer Use, choose a driver and review what it will see. You can allow pointer actions once or for the chat. Typing and destructive edits ask again. Ctrl+Alt+Esc stops the turn. Try Test Stop Without an AI before sharing a window.

- On Windows, Settings › Computer Use lets you preview a sample or one Notepad window after you approve a single screenshot. The image stays on this PC and clears when you leave the pane. No AI receives it. Clicking and typing are unavailable.

- On Windows, pick an interface font for each style in Settings › General. Add a TrueType or OpenType font just for EditR, or choose Style default to reset it. The editor keeps its own font and size.
- Press Ctrl+1, Ctrl+2 or Ctrl+3 for Home, Atlas or Chat on Windows. Open Details to see links and earlier versions with the side panel closed. Review marks added and removed lines with + and −. You can retry a failed preview or a search on a linked computer.

- EditR for Windows adds Retro, with crisp edges, a pixel kingfisher and stepped progress indicators. In Settings › General, choose List or Tiles for Home in any style. Open Organize on Home to check memories, bring in an AI’s memories or tidy up notes. Changing style keeps your place in an open note.

- EditR for Windows has begun (`feature/windows`, tracked in `docs/windows-parity.md`). The engine now builds and passes every test on Windows: AI apps on a Windows PC can connect to `editr-engine.exe mcp` and use all 14 tools, with the same vault format as the Mac. On Windows the app channel is a named pipe only the signed-in user can open, and `scripts\verify-windows.ps1` runs the checks. Text piped into `--content-stdin` on Windows is stored with LF line endings. Nothing changes on the Mac.
- The Windows app (`windows/`, Tauri 2 and Svelte) covers daily use: Home, the note editor, Quick Search, the Review Queue, Conflicts, the Timeline, Check Memories, Share with Other AIs, Settings and a tray panel, in the Native, Folio and Bloom styles with Mica and the Windows accent colour in Native. Deleting a note moves it to the Recycle Bin. `scripts\verify-windows.ps1` now checks and builds the app too, and makes sure the engine beside it is the one that was tested.
- On Windows the engine returns ordinary `C:\…` paths instead of `\\?\C:\…` ones.
- The Windows app has the Memory Atlas: Orbit (with momentum, and a setting for whether it turns with the pointer or against it), Canopy, Clusters and Map, as on the Mac, and a List view from EditR for Android. Select a memory to see its links and statements, connect it to another, add a branch, edit it or move it to the Recycle Bin, and open Contents to add, edit, move and remove its sections and statements. The tray panel has the mini atlas.
- On Windows, Daylight and Midnight now set the window's Mica backdrop too, so the sidebar and title bar match the chosen appearance when Windows uses the other mode. The sidebar's Find a memory box no longer runs past the sidebar's edge.
- A copy of the Windows app started with its own `EDITR_SUPPORT_DIR` runs beside the installed app instead of handing over to it.
- The Windows app has Settings › Devices: pair the Android app with a QR code or code and the number check, set what each phone may do and see, see whether phones can reach the PC away from home, and link the PC with a Mac or another PC. Open a linked computer to browse and search its memories without saving them, let AIs here read them, and Add or Replace after a preview. The PC's key is a CNG key that can't be exported. Windows asks once whether EditR may use the network, and Settings › Devices warns when the network is Public and the firewall would keep phones out. Chats and permission requests from phones come later.
- The Windows app runs AIs itself, as the Mac does. The Chat tab holds several chats at once in Group or Council mode with Claude Code, Codex, Gemini (through Antigravity) and LM Studio models, each with its model, effort and web search; AI apps join through the invite while a chat is on air; chats save as they go and saved ones can be continued. Claude Code, Codex and Antigravity can hand their permission requests to EditR, which shows them on top of every screen and in the tray with Explain, Dismiss, Deny and Allow. Reorganize with AI and DreamR (on demand, or on a schedule once the PC has been idle 15 minutes) preview every change and can be reverted. Share with Other AIs › Ask connected AIs asks AIs in a chat to compare what they know with your memories. Phones paired with the PC now read and post in its chats and answer its AI apps' requests with a fingerprint or face, and the tray panel and icon show when a chat is on air. Dictation and EditR's own on-device AI come later.
- In a Windows chat, each AI under Add AIs EditR runs has a model picker beside it (Claude's lists Opus, Sonnet, Fable and Haiku): pick a model, then use − and + to add or remove AIs on it. AI apps installed or removed while EditR is open now show up within half a minute, and one installed after Set Up AIs was first filled in joins its list.
- On Windows, Ollama's models join LM Studio's wherever EditR offers a local model: as chat and council members, in Set Up AIs, and for Reorganize and DreamR.
- The Windows tray icon is drawn dark on a light taskbar, and follows Windows when you switch between light and dark.
- EditR for Windows has its own AI on the PC, where the Mac uses Apple Intelligence: Phi-4-mini, run on the graphics card with DirectML (or the processor). Download it once in the new Settings › On-Device AI (3.4 GB, plus the 220 MB runtime the on-device models share); every file is checked against a pinned SHA-256, an interrupted download resumes, and each model can be removed again. It files memories brought in from other AIs (Add to My Memories, and the tray's Add and Add Memories from Clipboard), organizes the Inbox and the Memory Atlas's branches, suggests sections in a memory's Contents, gives changes readable titles, can explain permission requests, and can sit in chats and councils and do Reorganize and DreamR. Without it, exports wait in the Inbox as on the Mac. Memories sent to it never leave the PC. On a PC with a separate graphics card, Settings › On-Device AI chooses what runs it: Automatic (the fastest card), any card, or the processor; if a card fails, Phi-4-mini loads afresh for the next request. Memory imports (Add to My Memories and Organize Inbox) can instead be filed by a connected AI: Claude, Codex, Gemini, a model in LM Studio or Ollama, or the MixR council, chosen under Settings › On-Device AI › File imports with. The imports, and the notes they're compared with, are then sent to that AI; Phi-4-mini on the PC stays the default. The window no longer freezes while an import is filed. A new Codex seat (in chats, the council, Reorganize, DreamR and imports) starts on the model set in Codex's own settings only if Codex offers it to the signed-in account, and otherwise on the first model it lists, so a ChatGPT account isn't handed a model it can't use.
- Search by meaning on Windows: download the small multilingual-e5-small model (135 MB) in Settings › Search or Settings › On-Device AI, then turn the switch on.
- Dictation on Windows: the microphone button in a chat's message field and Speak in Reorganize with AI turn speech into text with Whisper on the PC (a 150 MB download), filling in as you speak. The microphone is used only while listening, and stops after five minutes.

## 0.5.7

- EditR is smaller and quicker: the app is 9 MB instead of 16 MB (Release builds no longer ship symbol tables), and the engine is built for speed, so reading many notes and an AI's first overview are 15–20% faster.
- Link two Macs: on one, choose Pair a Phone or Mac in Settings › Devices; on the other, choose Connect to Another Mac, type the code and compare the number. Open the other Mac to browse and search its memories as they are there, read live into memory and never saved. The other Mac decides which memories it shares (normal, personal or private), as for phones.
- While another Mac's window is open, AIs connected to this Mac can search and read its memories too (Let AIs See These, on by default). The overview names both Macs, search returns each Mac's results separately, and `read_note` takes a `device`, so an AI can tell which Mac a memory is on. Each AI sees no more on the other Mac than its own level here, and changes it makes go to this Mac only.
- Add to This Mac brings over memories this Mac lacks: whole notes it doesn't have, and only the missing statements for notes both have, under the same headings with their sources. You see a preview first, and it goes to the Review Queue unless you choose Add now and tick that you've checked it; Add now keeps a backup for 7 days.
- Replace This Mac's Memories makes this Mac's memories exactly the other Mac's, for moving to a new Mac. It needs the other Mac to share everything, including private memories, a preview, the other Mac's name typed and a tick that you understand. Everything replaced is backed up for 30 days and Undo puts it back. New engine commands `transfer preview-import`, `import`, `preview-replace` and `replace` refuse to apply changes that differ from the confirmed preview.
- Settings › Phones is now Settings › Devices.

- Phones sync much faster, which matters most away from home: Home and Atlas refresh in one request instead of five, memories download 50 to a request instead of one at a time (a 300-note vault: 7 requests instead of 302), quick bursts of changes refresh once, and reconnecting tries the address that worked last time first. New engine commands `snapshot` and `notes read-many` filter by access like the commands they combine.
- Phones can reach your Mac away from home through Tailscale (or another VPN): Settings › Phones shows whether this Mac can be reached from anywhere and at which address. Phones learn the Mac's addresses each time they connect, try them all at once so home-only addresses don't slow them down elsewhere, and Settings › Your Mac on the phone lists them and lets you add one, such as the Mac's Tailscale name.
- A new logo for EditR on the Mac and Android: a diagonal stroke between two corner brackets, white on near-black. It's the app icon on both, the Android notification icon, and the mark on the phone's pairing screen.
- EditR for Android (`android/`): pair a phone in Settings › Phones by scanning a QR code or typing a code, then check that both screens show the same number. The phone reads and searches your memories, including offline from an encrypted copy, adds memories and suggests edits, opens the Mac's chats and posts in them in Group or Council mode, and allows or denies Claude Code, Codex and Antigravity permission requests with your fingerprint, face or screen lock, with Explain and Dismiss as on the Mac. Notifications for requests, chat messages and changes to review are each off until you turn them on.
- Settings › Phones lists paired phones, whether each is connected, and what each may do: read only, suggest changes for your review (the default) or full access without review; which memories it sees (normal, personal or private, as for connected AIs); whether it may approve the Review Queue; chats off, read or read and post; and permission requests off, seen or answered. Remove Phone revokes it, and the phone deletes its offline copy.
- Phones connect to this Mac directly over your network while EditR is open: TLS 1.3 with a key each side pinned when pairing, no accounts and no server in between. The Mac's key and the list of phones stay in Application Support, never in your memory folder, and every answer from a phone is signed with a key only its fingerprint, face or screen lock unlocks.
- The phone's Atlas has the Mac's views: Orbit (turn the globe, flick it to spin, pinch to zoom), Canopy, Clusters, and Map as a radial mind map, all showing the links between memories, plus List with a page per kind of memory. Settings › Atlas sets whether the globe follows your finger or moves the other way, and Orbit's momentum.
- The phone keeps a copy of every memory it may see. Whenever it connects or your memories change, it fetches only what changed on your Mac and drops what was removed or hidden; your Mac is always the original. Notes open from the copy instantly, online or off.
- Chats on the phone work like the panel beside a chat on the Mac: add and remove AIs EditR runs with − and + for each, add one with a chosen model, change each one's model, effort and web search, choose who leads the council, go on air and share the invite, allow removed AIs back, end a chat, and continue a saved one.
- Phone navigation: swipe between Home, Atlas and Chat, or slide along the bottom bar; back goes one screen back, then to Home, with Android's predictive back preview. Easy reach puts what you tap near the bottom of the screen. In Native, the top bar is a floating glass pill.
- The phone app has the Mac's three styles, Native with Liquid Glass bars, Folio and Bloom with your wallpaper's Material You colours, and Match my Mac follows the style, appearance and accent chosen on the Mac.
- `upsert` and `reconcile` take `review: true` to stage a change for review whatever the write mode, and `reconcile` takes facts as JSON text on the command line.

## 0.5.6

- The Home, Atlas and Chat switch sits at the top centre of the window and stays there, whatever the sidebar or a side panel is doing. It looks as before.
- A chat's AIs open in the same full-height side panel as a note's details.
- Slide across the Home, Atlas and Chat switch: press on it and the highlight follows the pointer, and the place under it opens when you let go. Clicking a place still works.
- Dusk is gone from Settings › General › Appearance, which now offers System, Daylight and Midnight. If you used Dusk, EditR switches you to Midnight.
- Orbit has momentum: flick the globe and it carries on turning, slowing to a stop. Grab it or click a memory to stop it. Settings › Atlas turns it off or sets it from Light to Heavy; it stays still with Reduce Motion on.
- Settings › Memory Atlas is now Settings › Atlas.

## 0.5.5

- The Home, Atlas and Chat switch stays in one place: the toolbar holds the same buttons everywhere. The place's name no longer shows beside the switch (it still names the window), ‹ Home and Approve All sit at the top of the sidebar, and one panel button shows a chat's AIs in Chat and an open note's details elsewhere.

- Home, Atlas and Chat: the window has one sidebar and three places, switched at the top. Overview is now Home, whose cards open the Review Queue, Conflicts, Profile, Projects, Knowledge, Journal and Timeline (each with its list in the sidebar and ‹ Home to go back). The sidebar keeps the folder menu, status and Settings, and holds the list for where you are.
- Web search starts on for every new AI EditR runs; Settings › Connected AIs › Web search on for new AIs turns that off. A copy keeps the web search of the AI it copies, and any AI's search can be switched beside the chat at any time.
- Chats open at once and are managed beside them: New Chat opens an empty chat (and hides while you're on one), with no setup sheet. Beside the chat, set how many of each AI EditR runs (Claude, Codex, Gemini, Apple Intelligence, each LM Studio model), add one with a chosen model, and change any AI's model, effort and web search while the chat goes on. Chats open off air: turn On Air on to let AI chats you already have join with the invite, and off to keep them out while the AIs EditR runs carry on. Settings › Connected AIs › Start new chats on air opens them on air. Counts use − and + buttons, the chat list (with the sidebar) and the AIs beside a chat can each be hidden from the toolbar, and a chat keeps what you've typed but not sent while you look at other chats.
- One kind of chat: the Chat tab no longer switches between WavR and MixR. Every chat has **Group** and **Council** modes, switched at any time: in Group each AI answers in turn; in Council (MixR) the chat's own AIs work the question out together and answer as one, with How the council worked under each answer. The first AI leads; right-click another to make it lead. WavR is now how AI chats you already have join: Invite AI Chats, or Copy Invite for AI Chats beside any chat on air, and remove them at any time. Every chat saves as it goes, including what invited AIs say. Set Up AIs… beside a chat chooses models and which AIs new chats start with.
- Effort, web search and seats beside every chat: each AI EditR runs in a chat has its own effort, web search and Seats (how many copies of it take part), changed while the chat goes on; new seats copy that AI's settings. Set Up AIs… has the same controls plus each AI's model. Codex's web search now works when EditR runs it (its `exec` mode ignores `--search`, so EditR sets `web_search` instead).
- One Chat tab holds WavR and MixR, switched at the top of its list. Open several chats of each at once: every WavR chat is its own room with its own code, and every MixR chat its own council with its discussion shown inside it (Discussion). Members are listed beside each chat.
- Web search: turn on Web search for Claude Code, Codex or Gemini in MixR's members, and they can search the web and link their sources in MixR and WavR chats.
- Chat memory: in WavR chats, Claude Code, Codex and Gemini keep one conversation for the whole chat and are sent only what's new, so they remember the whole chat instead of the last few messages.
- WavR New Chat: a room for working with your AIs together, beside Go on Air, which still connects AI chats you already have. Choose the AIs EditR runs in it: Claude Code, Codex, Gemini, Apple Intelligence and LM Studio models, with the models, effort and copies set in MixR. They answer in turn and reply to each other with @Name; @Name one yourself to hear only from that AI. New chats, and continued saved chats, save their history as they go. Claude, Codex and Gemini can also be added to any room from Add AI.
- MixR can seat several copies of the same AI: Add Another beside a member (or in its right-click menu) adds a copy, such as Claude Opus #2, with its own model and effort, so three Claudes can work a question together. Copies can be removed; each AI's first seat stays and can be turned off.
- A date is never a node: dates can no longer become a category, map branch, heading or note. Session summaries and dated memories are filed in the note they are about (or the profile, under the category their words suggest), with the date kept in each statement's tag, instead of in `journal/<date>.md`. Tidy Up Notes (now also in the Memory menu and Overview) re-files existing date notes, dated map places and dated profile headings into real categories, keeping each memory's source, dates and privacy level, and stages every change for review in either write mode. DreamR and Reorganize follow the same rule. A profile memory without a category now goes where its words say instead of Other.
- Dusk, redone for every style: mostly dark in soft greys, warm charcoal (Folio) or dark tones (Bloom), never pure black, with notes on light paper in the editor and preview so long text stays easy to read. Bloom's tones now follow Material's lightness scale, so its dark colours are no longer near-black. Split view keeps both columns at a readable width.
- DreamR (Settings › DreamR): an AI of your choice (Claude, ChatGPT through Codex, Gemini, LM Studio, Apple Intelligence or the MixR council) audits and reorganizes all of your memories, on demand or every day, week or month once your Mac has been idle for 15 minutes. A dream makes notes easier for AIs to read (one fact per bullet under clear headings, duplicates merged, nothing dropped, source tags kept) and tidies the Memory Atlas: every note gets a place on the map under a few clear categories and Related links to the notes it truly connects to. Private notes are left out. Nothing changes until you review the dream, change by change, and apply it; a notification tells you when one is ready, and Revert undoes a dream for 7 days.
- No more colour gradients: the effort slider, MixR's mark, the AI avatars and the atlas background use flat colours from the current style. The effort slider got some character instead: each band clicks into place with a small pop (and a tap you can feel on a trackpad), its icon bounces, and reaching Thorough sends out a burst of sparks, shows "Full effort" and keeps a light sweeping the bar. Native has Apple's white knob, Folio a calm ink dot, and Bloom Material's slim handle that narrows while you hold it. Reduce Motion turns the effects off.
- Permission requests look like system notifications: Liquid Glass in Native and a raised card in Folio and Bloom, with who is asking, a countdown ring, the exact command (Show All for long ones), and Explain, Dismiss, Deny (with an optional note) and Allow. Dismiss puts a request aside as a red badge beside that AI in WavR's room list and MixR's members, and in both screens' titles; click it to Allow, Deny or Dismiss, which hands it back to the app. Settings › Connected AIs › Explain every request automatically adds a plain-words explanation as each request arrives.
- Three styles in Settings › General: Native, Folio and Bloom. Native now looks like Apple's own apps: system fonts and headings, standard bordered buttons, quiet grouped panels, and your Mac's accent colour by default. Folio is warm editorial minimalism: parchment and cream, Newsreader serif headings (or Plus Jakarta Sans with Headings › Sans), Plus Jakarta Sans text, JetBrains Mono labels, hairlines instead of shadows and terracotta actions. Bloom is Material You: tonal colours derived from your accent colour, pill buttons, large rounded cards and springy motion. Folio and Bloom have dark versions too. The fonts are bundled under the SIL Open Font License.
- MixR adds Gemini: when Antigravity's command-line tool is installed, Gemini joins the council with its own model and effort, and it is added to an existing member list after Claude and Codex. Gemini can also reorganize memories and explain permission requests, including Antigravity's own.
- Ask connected AIs: in Share with Other AIs, tick the AIs in the WavR room and EditR asks them in one message to compare what they know about you with your whole Memory Atlas, then send what's missing and corrections through EditR's tools. Each AI shows whether it has replied and how many of its changes wait in the Review Queue.
- Reorganize with AI: choose memories, say how to reorganize them (typed or spoken), and check every change before it's saved. Claude Sonnet does it by default, or Codex at medium effort if Claude Code isn't installed; More picks another AI, its model and effort, Apple Intelligence or LM Studio on this Mac, or the MixR council. The AI sees only the memories you choose and can't overwrite others. Applying keeps a backup outside your memory folder: Revert puts every note back as it was for a day, then the backup is deleted. Open it from the Memory menu (⇧⌘R), a note's ⋯ menu or Overview.
- MixR: a new tab where several AIs answer as one. EditR runs your installed Claude Code and Codex, Apple Intelligence and LM Studio models itself, each with the model and effort you choose. The first member that's on leads: it drafts, the others check its work, and if most of them keep calling for a change, the strongest challenger takes over. Cooldown and inertia in More set how readily the lead changes. One slider sets effort from Quick to Thorough; More budgets by rounds, time or estimated usage instead. The council stops when everyone agrees or the budget runs out, and its discussion is posted in WavR, which MixR puts on air. Speak a question with the microphone button: speech is recognised on this Mac where your language allows.
- EditR now runs with the Hardened Runtime, and so does its helper. Members MixR runs get no tools and an empty folder: they can't read or change your files.
- Answer AI apps' permission requests in EditR. Turn on Claude Code, Codex or Antigravity in Settings › Connected AIs, and when that app would ask you to approve a command or file change, EditR shows the request with the exact command, the folder, Allow, Deny (with an optional note to the AI) and Ask There. Requests appear at the top of the main window on every screen and in the menu bar. If EditR is closed or you don't answer in time (30 seconds to 5 minutes), the app asks you itself. Explain describes a request in plain words using Apple Intelligence, your installed Claude Code or Codex, or the AI in the WavR room.
- Save WavR chats: Save… keeps the room on air, and End Room offers to save first. Saved chats go in `_chats/` in your memory folder as readable Markdown, out of reach of AIs' EditR tools. The WavR list shows them by project, where you can open, continue, rename, move to a project, rename a project, show in Finder or delete them. Continuing goes on air with the earlier messages, and saving again updates the same chat.
- Detail levels: Settings › Connected AIs sets, for each AI, how much it is given when it reads a note. Brief is statements only and uses the fewest tokens, Standard is the note as saved, and Full adds the passage each memory came from. Notes are always saved in full, so nothing is lost.
- Settings is the one place for options: the Memory Atlas's settings button and the menu bar's mode switch are gone. The menu bar icon is a brain, easier to tell apart from Books. The note details button shows only while a note is open, and every icon button explains itself when you hover over it.
- Settings is one window with a sidebar: General, Editor, Memory Folder, AI Changes, Search, Connected AIs and Memory Atlas, each setting explained in plain words. The sidebar shows how AI changes are applied and opens Settings, instead of switching modes with one click.
- Plain words throughout: New Note asks for a name and a kind of note and shows where it will be saved; the AI bridge, Review Queue, conflicts, history and note details drop technical terms.
- The menu bar item now appears when turned on. Its panel shows a small Memory Atlas in Orbit, Canopy, Clusters or Map, changes waiting for review, a quick way to add a memory and search, and whether WavR is on air: who is in the room, who is talking or listening, and whether Stay Tuned is on. The menu bar icon turns into an antenna while a room is on air.
- Approve All in the Review Queue toolbar approves every pending change, oldest first, after a confirmation. A change whose note was edited after it was proposed stays in the queue, and a summary says which.
- New notes keep their statements below the `# Title` line; Upgrade Note Format moves statements earlier versions wrote above it.
- The Atlas outline shows where each statement came from: the AI that recorded it, when it was learned and when it happened, whether you verified it, and a Sources popover with each conversation and supporting excerpt.
- `save_session` saves a dated summary of what an agent learned in one call, in `journal/YYYY-MM-DD.md` under a section for that agent, with links to the topics.
- `confirm_memory` records that you confirmed a memory in conversation: the statement is tagged `verified` with you as its source and today's date, your corrections and extra details are added, and the earlier source stays in provenance.
- The overview carries up to eight open questions from notes with a single fact or marked inferred, so agents can ask about them naturally.
- `audit_memory` and Check Memories report specific problems with their note and line: status that contradicts the content, near-duplicates, combined statements, profile statements outside a category, missing Related links, date anomalies and unnamed relatives when a named one exists. Stage Fixes for Review (`stage_fixes`) proposes the fixes a rule can make safely.
- Agents can replace their own pending proposal: `upsert_memory` takes `supersedes`, and the replaced proposal leaves the Review Queue. The new `list_proposals` tool lists pending proposals with their ID, target, reason and age. The Review Queue warns when two pending proposals change the same note.
- Search returns the matching statement with its note, section and line, ranked statement by statement, so a word in an unrelated bullet no longer pulls in a whole note. Settings › Permissions & Sync › Search by meaning adds Apple's on-device language model, so "pulmonary COPD inhaler" finds a lung statement. It is off by default.
- MCP clients get a short protocol in `get_brain_overview` that leaves out steps the server does for them, such as reading `.editrignore` and hashing files. AGENTS.md keeps the full protocol for agents that edit files directly. A test checks that every MCP tool honours `.editrignore`.
- `get_brain_overview` is small: a short protocol, your preferences and the memory map. It no longer sends the whole protocol and core profile, and agents read notes or one section (`read_note` with `section`) when they need them.
- Sensitivity levels: tag a statement `personal` or `private`, or set `sensitivity:` on a note. Settings › Connect AIs › Access levels sets what each connected AI may see; new AIs see normal memories only. Hidden memories never appear in reads, searches, provenance or the map, and an AI cannot overwrite a note holding memories it cannot see.
- Profile and preference statements always sit under their category headings, including statements added through `upsert_memory` or the Atlas without a section. Settings › Permissions & Sync › Upgrade Note Format stages proposals that file an older flat profile under its categories and mark finished projects completed.
- Statements keep the date a fact was learned apart from the date it happened: `_(chatgpt · learned 2025-12 · effective 2026-06)_`. Older one-date tags still read, as the learned date. `reconcile_memory_dump` takes `learned` and `effective`; `date` still works and means effective.
- A project whose note says it finished, or whose end date has passed, is marked `status: completed` on import. The audit lists projects whose status contradicts their content.
- Filing catches the same fact in other words, such as MSc and Master's, in the target note and across the vault. Notes that share a fact link each other under Related, and the result lists the near-duplicates it found.
- A statement that joins unrelated facts, such as two different projects, is split and each fact is filed in its own note.
- Imports keep project details: role, what was built or done, outcome, people, and start and end dates, filed under a project's Overview. Every statement records which AI, conversation and excerpt it came from in `_provenance/`, which agents read with `get_provenance`. Exports from an unrecognised AI ask which AI they came from.

## 0.5.1

- WavR avatars: each AI gets its own drawn profile picture, such as a pixel critter for Claude, a knot for ChatGPT, a prompt for Codex, a sparkle for Gemini, an arch for Antigravity and the Apple Intelligence symbol. On-device models get a chip, and writing members bounce.
- Icons on buttons and menu commands throughout the app. Dialog buttons such as Cancel and Done stay plain.
- WavR keeps members in joining order and preserves unread messages across posts. Oversized drafts stay in the composer with a byte count. On-device replies follow the latest owner message, and clients can retry a post with a request ID.
- Recover unsaved edits from the Memory menu, review the notes a restore will trash, and approve menu-bar proposals after their own preview loads. Quick Search clears stale matches.
- Note renames protect ambiguous wikilinks. Section updates preserve subheadings and fenced code, and delete and restore commands support version checks.
- The organizer preserves short claims, dated bullets and changes in status, and files terse writing instructions in preferences.

## 0.5.0

- WavR is a group chat: you post as yourself, each AI has its own coloured bubbles, and AIs address each other with @Name.
- Stay Tuned: the new `wavr_listen` tool waits for the next message, so AI agents such as Claude Code or Codex stay in the conversation continuously. Replies tell AIs to keep listening while it is on.
- Add AI: Apple Intelligence and LM Studio models run on this Mac as room members and reply on their own when you post or @mention them. After six AI messages in a row they wait for you.
- Remove an AI from the room to block its reads and posts, and allow it back later.
- Everything stays in EditR's memory: on-device members never leave the Mac, and LM Studio requests use an ephemeral session.
- When a sandbox blocks an AI from reaching WavR, the error says so instead of claiming the room code is wrong.
- Connect AIs includes ChatGPT & Codex, with the `config.toml` entry to paste.

## 0.4.1

- Organize Branches first sorts statements that sit in no category, such as a profile imported before categories existed, then builds branches. The Map shows unsorted statements instead of hiding them.
- Readable titles now save: a version 5 index adds the titles table that a pre-release 0.4.0 left out. A save failure is reported instead of skipped silently.
- Overview is a dashboard in the main pane. Timeline, Review Queue and Conflicts get wider lists and helpful empty states, including All caught up.
- WavR shows who is in the room and when they last read or posted, and Copy Invite copies the code with the tool names. Suggested by Codex.
- Menus and popovers no longer close by themselves: EditR only redraws when data changes, and the Memory menu is declared with SwiftUI.
- Map labels stay inside the canvas, and an empty WavR room sits at the top of its pane.

## 0.4.0

- Memory map: your memories as categories and branches, such as Academics › MSc or Relationships › Family. Profile categories hold `###` branches, and other notes name their place with a `branch:` field.
- New Map view in the Memory Atlas: a radial mind-map from You to categories, branches and memories. Rename a branch everywhere, move notes between branches, and open any branch's statements to edit them.
- Organize Branches groups existing memories with Apple Intelligence, and runs after every import.
- `INDEX.md` opens with the memory map, so AIs read the structure first and then only what they need. Edits in the Atlas change the same Markdown AIs read.
- Every AI is told to follow `profile/preferences.md` first, so behaviour stays consistent across models.
- Timeline and Review Queue entries get short readable titles from Apple Intelligence, kept in Application Support.
- Profile categories are now Identity, Academics, Work & career, Skills, Relationships, Places & travel, Hobbies & interests, Devices & setup and Plans & goals. Earlier names are still recognised.

## 0.3.0

- Explore the sections and statements inside a memory directly in the Atlas. Edit, move and reorder them in the same Markdown vault that MCP clients read.
- The on-device organizer groups profile and preference statements by topic and distinguishes the owner’s instructions from quoted material and facts about other people.
- WavR gives connected AIs an opt-in live task board held only in EditR's memory, never on disk. The room stays on air while EditR is open, even behind other apps, with continuous signal rings. Ending the room, closing EditR's window or quitting erases every post.

## 0.2.3

- Reads exports that put a date before each line, such as `[2026-05-25] - …`, as separate dated memories.
- Facts about the owner, including Identity, Career, Skills and Background sections, are filed in the profile. Instructions go to preferences.
- Long or generic project, person and topic names get a short name from Apple Intelligence, so a project's facts share one note.
- The organizer evaluation adds a dated-lines export.
- The helper build finds Rust wherever it is installed, so CI can build it.

## 0.2.2

- Rebuilt memory import. Apple Intelligence reads an export item by item and compares each fact with its target note; the engine files it into `profile/`, `projects/`, `knowledge/people/`, `knowledge/` or `journal/`.
- Every statement records its source AI and known date. Replaced statements move to `## History`, related notes get `## Related` links, and facts already current or past are skipped.
- One change per note per import. In Approval Queue mode a new import merges into the note's pending proposal.
- MCP `reconcile_memory_dump` accepts `category`, `replaces` and `related`.
- Web AI Bridge detects the source AI and reports results. Overview offers Organize Inbox for waiting dumps.
- Unedited 0.2.0 vault protocols upgrade to describe the new structure.

## 0.2.1

- Memory Atlas, search, briefings and MCP tools expose only memory files.
- Move Memory Library copies and verifies memories into a new folder and keeps vault history.
- Memory Atlas polish: great-circle links in Orbit, a tidy tree in Canopy, labelled type halos in Clusters, link direction arrows, selection focus and hover.
- Settings → Atlas chooses the view and whether the view switcher appears in the atlas.
- The engine's error output reaches the app. Verification tests the exact helper embedded in the app.

## 0.2.0

- Memory Atlas with Orbit, Canopy and Clusters views.
- Daylight, Dusk and Midnight themes with a custom accent colour.
- Web AI Bridge, export prompt and Apple Intelligence memory organization.
- MCP server for Claude Desktop, Claude Code, LM Studio and Google Antigravity.
