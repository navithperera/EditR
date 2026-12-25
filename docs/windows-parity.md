# EditR for Windows: parity checklist

Every feature, screen, setting and behaviour of EditR for Mac (Windows baseline through 0.5.7, with 0.6.5 work tracked in [the parity plan](windows-0.6.5-plan.md)), and how EditR for Windows does it. This is the list to check parity against. It is updated as each phase lands.

- `[ ]` not started, `[~]` in progress, `[x]` done and tested on Windows.
- **≠** marks something that can't match exactly, with the reason.
- **+** marks something the Windows app adds that the Mac app doesn't have.
- Phase numbers refer to the plan at the end.

## 1. What changes under the hood

| Mac | Windows | Phase |
| --- | --- | --- |
| SwiftUI app | Tauri 2 app: Rust backend, web UI in WebView2 (already on Windows 11) | 2 |
| `editr-engine` bundled in `EditR.app/Contents/Helpers/` | `editr-engine.exe` beside `EditR.exe` in `%LOCALAPPDATA%\Programs\EditR\` | 1 |
| Support folder `~/Library/Application Support/EditR` | `%APPDATA%\EditR` (settings, `Companion\`, `VaultData\<uuid>\` index and history) | 1 |
| `UserDefaults` (`@AppStorage` keys) | `%APPDATA%\EditR\app-settings.json`, same key names | 2 |
| CFMessagePort `com.editr.wavr.<room>`, `com.editr.permissions`, `com.editr.linked` | Named pipes `\\.\pipe\editr-<user SID hash>-wavr-<room>`, `…-permissions`, `…-linked`. DACL grants only the current user; the server pipe is created with `FILE_FLAG_FIRST_PIPE_INSTANCE`, and the client checks the server process runs as the same user. Same JSON request/reply, same 16 KB request and 3 MB reply limits | 1 |
| WavR's "live pipe or socket on both MCP streams" check (`S_ISFIFO`/`S_ISSOCK`) | `GetFileType` is `FILE_TYPE_PIPE` for stdin and stdout | 1 |
| Keychain and `identity.p12` + `identity.secret` made with `/usr/bin/openssl` | P-256 key made with CNG in the Microsoft Software Key Storage Provider, per user, **not exportable**; self-signed certificate (CN=EditR, 20 years, SHA-256) made with `rcgen` and saved as `Companion\identity.cer`. rustls signs through CNG, so the private key never enters EditR's memory. **≠** stronger than the Mac, which loads the key into memory | 4 |
| Network.framework TLS 1.3 + WebSocket listener on TCP 47820 | `rustls` with the `ring` provider (TLS 1.3 only, client certificate required, custom verifiers that pin SHA-256 of the certificate DER) + `tokio-rustls` + `tokio-tungstenite` on a small tokio runtime of its own, 4 MB message limit, auto ping replies. The pairing QR code is SVG made with the `qrcode` crate | 4 |
| Bonjour `_editr._tcp` with TXT `v`, `fp` | Windows' own DNS-SD API (`DnsServiceRegister`, `DnsServiceBrowse`, Windows 10 1809+), so EditR doesn't fight the system's mDNS responder on port 5353. Fallback: `mdns-sd` crate | 4 |
| Windows Firewall | **≠** no installer rule: the first time phones can connect, Windows asks once whether EditR may use the network (chosen in Phase 4, so the installer needs no admin rights). Settings › Devices says to choose Allow for private networks, and warns when Windows treats the current network as Public and its firewall has no rule letting EditR in there. Tests listen on 127.0.0.1 only, so they never make Windows ask | 4 |
| `/usr/bin/git` for history | `git.exe` from `PATH` or `C:\Program Files\Git\cmd`; `GIT_CONFIG_GLOBAL=NUL`, `core.hooksPath=NUL`, `core.autocrlf=false`, `core.longpaths=true`. The installer bundles MinGit (about 50 MB) so history works without Git installed | 1 |
| POSIX modes (0o644, 0o600, 0o444 for the read-only guard) | Read-only attribute for the guard; `%APPDATA%` ACLs (owner, SYSTEM, Administrators) for secrets. **≠** Windows has no per-file 0o600; files in the user profile are already private to the user | 1 |
| Trash via `NSFileManager` | Recycle Bin via the `trash` crate | 1 |
| Apple `NLContextualEmbedding` for search by meaning | See section 9 | 6 |
| Apple Intelligence (Foundation Models) | See section 13 | 6 |
| Speech framework dictation | See section 16 | 6 |
| SF Symbols | Fluent UI System Icons (Microsoft, MIT), regular and filled pairs; table in section 25 | 2 |
| `MenuBarExtra` | Tray icon with a flyout panel (section 21) | 2 |
| FSEvents watcher | `ReadDirectoryChangesW` through the `notify` crate, coalesced the same way | 2 |
| `tailscale status --json` from Tailscale.app with `TAILSCALE_BE_CLI=1` | `C:\Program Files\Tailscale\tailscale.exe status --json --peers=false` (or on `PATH`) | 4 |
| Interfaces from `getifaddrs`, Tailscale on `utun*` | `GetAdaptersAddresses`; Tailscale is the adapter named "Tailscale" with an address in 100.64.0.0/10; other VPNs are tunnel adapters (`IF_TYPE_PROP_VIRTUAL`/`TUNNEL`) | 4 |
| `Host.current().localizedName` | The PC's name (`GetComputerNameExW(ComputerNamePhysicalDnsHostname)`) | 4 |
| Idle time for DreamR (`CGEventSource`) | `GetLastInputInfo` | 5 |
| macOS notifications | Windows toast notifications | 5 |
| AI apps found through the login shell's `PATH` | User and system `PATH` from the registry, plus known places: `%APPDATA%\npm`, `%USERPROFILE%\.local\bin`, `%USERPROFILE%\.gemini\bin`. `.cmd` shims are resolved to the real script so prompts never pass through `cmd.exe` argument parsing (prompts go on stdin) | 5 |
| Hardened Runtime and signing | **≠** Authenticode signing needs a code-signing certificate you'd buy; without one SmartScreen warns on first run. Everything else (AIs in empty folders, no tools) is the same | 6 |
| `make verify` | `scripts\verify-windows.ps1`, also run by `.\make.ps1 verify` | 1 onwards |

## 2. Engine on Windows (`rust/crates`)

- [x] `cargo test --workspace` passes on Windows (MSVC target).
- [x] `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` pass on Windows, with zero warnings, and still on macOS. *Both checked: locally on Windows and by CI on macOS and Windows.*
- [x] `editr-engine/src/lib.rs`: support folder is `%APPDATA%\EditR` on Windows; `EDITR_SUPPORT_DIR` still wins.
- [x] `editr-core/src/storage.rs`: `std::os::unix` imports behind `cfg(unix)`; file modes become the read-only attribute on Windows; modification time and size from `std::fs::Metadata` (100 ns precision) for the change check.
- [~] Vault paths stay `/`-separated in everything the engine writes or returns (index, `INDEX.md`, proposals, provenance, history titles, JSON replies), so one vault and one phone protocol work on both. A test checks that no reply contains `\`. *The index stores `/` paths on Windows (`paths::slash_path`); the reply test is still to add.*
- [x] Case-insensitive file names on NTFS: renames that change only case, and two notes differing only in case, are handled and tested. *`notes rename` allows a change of capitals alone and refuses a name another note holds in other capitals, on every system (`renames_that_change_only_capitals`).*
- [x] Shadow Git (`storage.rs` `git`, `commit_paths`): Windows Git location and null device; command-line length groups sized for Windows' 32,767-character limit.
- [x] `storage.rs` `cloud()`: matches Windows paths (`\OneDrive\`, `\Dropbox\`, `\Google Drive\`, `\iCloudDrive\`, `My Drive`), case-insensitively, with either separator.
- [~] `storage.rs` `to_trash`: Recycle Bin. *Uses the Recycle Bin through the `trash` crate, and the app's Move to Recycle Bin… goes through it; not yet exercised by a Windows test.*
- [x] `paths.rs` tests: symlink test uses `std::os::windows::fs::symlink_dir` when allowed (Developer Mode), else skips with a message; junctions are refused like symlinks.
- [x] `editr-core/tests/vault.rs`: Unix permission checks behind `cfg(unix)`, Windows read-only attribute checks added.
- [x] `embed.rs`: Windows embedding back end (section 9), behind the same `vectors()` function.
- [x] `editr-engine/src/wavr.rs`: named-pipe `send` and `send_open` for Windows, with clear errors ("No live WavR room has that code…"); a test that runs a pipe server and checks request, reply, size limits and a refused other-user client.
- [x] `linked.rs`: the CFMessagePort test gets a named-pipe twin.
- [x] `permission_hook.rs`: works unchanged over the pipe. *Uses the same `send` as WavR; the app's tests run the real hook against its request centre end to end (`EDITR_PERMISSIONS_PORT` moves the pipe for tests).*
- [~] `permissions.rs`: hook command quoted for Windows. Claude Code on Windows is expected to run hooks through Git Bash (to confirm), so the command is a double-quoted forward-slash path (`"C:/Users/…/editr-engine.exe" permission-hook --app claude`); Codex and Antigravity get the quoting their Windows builds expect (checked against each app). Home is `%USERPROFILE%`; `EDITR_HOOKS_HOME` still wins for tests. *Claude Code quoting done and tested; Codex and Antigravity still to check against their Windows builds.*
- [x] `commands.rs` `hooks *`: `HOME` falls back to `USERPROFILE`.
- [x] Engine strings that say "Mac" where a Windows PC can be meant say "PC" and "computer" on Windows: `THIS_KIND` and `OTHER_KIND` in `lib.rs`, used by `linked.rs`, `mcp.rs` and `transfer.rs` ("the other computer", "this PC"). The Mac build keeps "Mac". **≠** see section 19 for what the Mac app shows.
- [x] `scripts/mcp-smoke.py` and `scripts/atlas-smoke.py` run against `editr-engine.exe` (they use `py`).
- [x] CI: a `windows-latest` job runs the engine checks beside the macOS job. *It runs `scripts\verify-windows.ps1`; passing on `feature/windows`.*
- [x] Paths the engine returns have no `\\?\` prefix: `platform::canonicalize` drops it when the path is an ordinary one, so the app shows and stores `C:\…` paths. Windows test `canonical_paths_drop_the_verbatim_prefix`.
- [x] `editr-engine mcp` writes only JSON-RPC to stdout on Windows too (smoke test checks stdout is clean; stdout is set to binary mode so no `\r\n` rewriting).

## 3. Window and navigation

- [x] One main window, default 1120 × 720, title "EditR", remembers size and position. *Size and place kept in `%APPDATA%\EditR\window.json`; a place that's off every screen is dropped (tested).*
- [x] **Home / Atlas / Chat switch** at the top centre of the window, in the title bar, staying put whatever the sidebar or side panel does. Plain titles, a light pill behind the chosen place, a glass capsule around them.
- [x] Click a place, or press and slide across the switch: the pill follows the pointer, holds at the ends, and the place under it opens on release once the pill has arrived. Dragging on the switch never moves the window.
- [~] One sidebar with the list for where you are: recent memories on Home, every memory in Atlas ("Find a memory" filter), chats in Chat; Review Queue, Conflicts, Profile, Projects, Knowledge, Journal and Timeline lists when opened from Home. **‹ Home** at the top of the sidebar goes back; **Approve All** sits there in the Review Queue. *Done: Home lists, the Atlas list with its filter, and the Chat list.*
- [x] Sidebar keeps the folder menu, status line ("Up to date as of …"), the AI changes mode and Settings.
- [x] Toolbar: the same buttons everywhere: sidebar toggle, New Note, Search, Share with Other AIs, and one panel button at the right that shows a chat's AIs in Chat and an open note's details elsewhere. Every icon button has a tooltip.
- [x] Wide pane says what to do when nothing is selected, specific to each area.
- [x] First run: "Your second brain" with **Create New Second Brain** and **Open Existing Folder / Obsidian Vault**; "Loading your memories" until the first load, so the choose-a-folder screen never flashes.
- [x] Closing the last window quits, unless Keep EditR in the tray is on. Quitting with unsaved drafts saves them first, and stops if saving fails. *Tested: with the tray off, closing quits; with it on, the window hides and Quit in the tray panel exits. A draft that can't be saved stops the quit and is offered for recovery.*
- [~] Single instance: opening EditR again brings the window back. *Built in (`tauri-plugin-single-instance`); not yet tried with a second launch.*
- [x] Mica behind the sidebar and title bar in Native; Folio, Bloom and Retro draw their own opaque surfaces as on the Mac.
- [~] **≠** Title bar: Windows has minimize, maximize and close at the right instead of traffic lights at the left; EditR draws its own title bar (Tauri `decorations: false` with the Windows caption buttons and snap layouts kept via the Windows 11 caption API) so the switch can sit in it. *EditR's own title bar with Windows-style caption buttons (Segoe Fluent Icons), drag and double-click to maximize. Windows 11's snap layouts flyout on the maximize button isn't shown yet; Win+Z works.*
- [x] Another computer's window ("Other Mac" window on the Mac): its own window, default 900 × 600, one per linked computer. *Settings › Devices › Open opens it (`open_other_computer`, labelled `other-<id>`), or brings it forward when it is open; closing it stops letting AIs see those memories.*

## 4. Look

### Styles, appearances and colour
- [x] **Retro** (R1). Daylight and Midnight, three-pixel corners, one-pixel rules, fixed palette, bracketed counts, original kingfisher and spectrum. **≠** Avenir Next when installed, otherwise bundled Plus Jakarta Sans. JetBrains Mono for counts.
- [~] **Retro activity** (R1). Waiting chase, writing crest and measured segments. Pause hidden work and respect reduced motion. Check live motion and display scaling separately.
- [x] Settings › General › Look has one preview button per style (Native, Folio, Bloom and Retro).
- [x] **Interface font** (R2). Choose a Windows family per style or reset to Style default. Add Font… accepts TTF and OTF. **≠** DirectWrite lists installed fonts. WebView2 loads private copies from EditR’s support folder without installing them on the PC. The Markdown editor keeps its own settings. Tested a private Newsreader import and a monospaced editor together.
- [~] Missing and corrupt private files are covered by automated tests. A live OTF import and checks on a second display remain open.
- [x] **Workspace** (R2). Ctrl+1, Ctrl+2 and Ctrl+3 open Home, Atlas and Chat. Home lists recent notes with icons. Details shows links and earlier versions when the inspector is closed. Review marks insertions and deletions. Checked Home, Atlas, Chat, a note with history and a proposed addition in Retro.
- [~] Review can retry a failed preview. A live preview failure remains to test.
- [~] **Progress and layout** (R2). Wrapping sheet and permission actions, a labelled countdown, aligned chat columns, status announcements for Council, Reorganize and imports, and a one-line Dream summary. Full live AI and screen reader checks remain open.
- [x] **Native**: **≠** on Windows, "native" means Windows 11's own look: Segoe UI Variable, Fluent controls, Mica, rounded 4–8 px corners and the Windows accent colour, with EditR's layout and spacing unchanged. Copying macOS's look on Windows would look out of place. *Decided (3 Dec 2026).*
- [x] **Folio**: parchment `#FAF9F5` / dark `#1C1B18`, surfaces `#F5F4ED`/`#252420`, `#EFEEE6`/`#2E2D28`, text `#141413`/`#F0EEE6`, secondary `#5E5D59`/`#A8A59C`, hairlines `#E5E4DF`/`#3A3934`, terracotta `#9B432B`/`#F1AD70`, tertiary `#6A9BCC`, positive `#788C5D`; Newsreader headings (or Plus Jakarta Sans with Headings › Sans), Plus Jakarta Sans text, JetBrains Mono labels, line height about 1.6, hairlines instead of shadows, radii 6 / 8 / 16, `easeOut 0.16 s`. Same values as `Theme.swift`.
- [x] **Bloom**: Material You tones from the seed colour in OKLCH, same tone numbers as `Theme.swift` (`canvas` neutral 98/6, `surface` 94/13, `primary` 40/80 …), pill buttons, radii 14 / 16 / 28, spring motion (response 0.35, damping 0.72).
- [x] Memory kind colours per style (Native: pink, orange, blue, purple; Folio and Bloom palettes as in `Theme.kind`).
- [x] **Appearance**: System, Daylight, Midnight (segmented). System follows Windows' light or dark app mode and switches live. "Dusk" in old settings becomes Midnight.
- [x] **Accent colour** in Native and **Seed colour** in Bloom. Use System Colour follows Windows. Folio and Retro have fixed colours. Action label contrast tested at 4.5:1 or higher across 64 combinations.
- [x] Buttons: Native bordered; Folio flat blocks with hairlines; Bloom pills with tonal fills and state layers. Fields, chips, raised panels and eyebrow labels as in `Theme.swift`.
- [x] Fonts: Newsreader, Plus Jakarta Sans and JetBrains Mono bundled under the OFL (same files as `macos/EditR/Fonts`). Native mono: Cascadia Mono (ships with Windows 11) in place of SF Mono. **≠** system font is Segoe UI Variable instead of SF Pro.
- [x] No gradients anywhere (as in 0.5.5).
- [~] Reduce Motion: follows Windows' Settings › Accessibility › Visual effects › Animation effects (`prefers-reduced-motion`), turning off Orbit spin, slider sparks and sheen, and springy motion. *Transitions follow it; Orbit and the effort slider follow it when they arrive (Phases 3 and 5).*
- [~] Screen-by-screen match: checked against your Mac screenshots, light and dark, for every screen below (I'll ask for them per phase). *Phase 2 screens checked in light and dark against the Mac's design; waiting for your Mac screenshots for the side-by-side check.*

### App icon
- [x] `scripts/make-icons.py` (or a Rust `make-icons` tool) draws the logo from the same three shapes in `scripts/make-icons.swift`: diagonal stroke and two corner brackets, white on `#232321`, and writes `windows/icons/EditR.ico` (16, 20, 24, 32, 40, 48, 64, 256 px), the tray icons and the toast icon. **≠** Windows icons aren't rounded by the system, so the tile gets an 8 % corner radius like Windows 11's own app icons. *Made by `windows/scripts/make-icons.mjs` (`npm run icons`) from the same three shapes, drawn with resvg.*

## 5. Memory folder (vault)

- [x] Create a new second brain in a chosen folder; open an existing folder or Obsidian vault (an existing unmanaged `INDEX.md` kept as `pre-editr-index.md`).
- [x] Only `profile/`, `projects/`, `knowledge/`, `journal/`, `_inbox/` and the protocol files are shown to the atlas, search, summaries and AIs; other files stay as they are.
- [x] No `.git` or `.sqlite` ever created in a vault; index and history in `%APPDATA%\EditR\VaultData\<uuid>\`.
- [~] Settings › Memory Folder: Location (selectable), cloud note ("This folder syncs with a cloud service…") for OneDrive, Dropbox, Google Drive and iCloud for Windows; **Show in File Explorer**; **Open Another Folder…**; **Move…** (copy to an empty folder, verify hashes, use the copy, keep the original; the "Memory Library Moved" message with **Show New Folder**). *All there; Move… not yet tried on Windows.*
- [~] "Open Folder in Google Drive" button on the first-run screen: opens the folder picker at the Google Drive for desktop folder (`G:\My Drive` or `%USERPROFILE%\My Drive`) when present. **≠** Windows has no single `CloudStorage` folder. *Button there; not yet tried with Google Drive for desktop installed.*
- [~] Private files and folders (`.editrignore`) editor with **Save Private List**. *Editor there; not yet tried on Windows.*
- [~] Watcher notices changes made outside EditR while the window is open; **Check Now** and **Sync Now** (Memory menu). *Watches with `notify` while the window is open; Sync Now in the ⋯ menu. Not yet tried with an outside edit.*
- [x] One vault works on both Mac and Windows: line endings preserved as found (LF written for new files), UTF-8 without BOM, `/` paths, file names valid on both (the engine refuses `<>:"|?*`, trailing dots and spaces, and reserved names such as `CON`, so a note made on either side opens on the other). *Saving keeps a note's CRLF or LF, never writes a byte-order mark and reads past one, and a new note or rename with a name either system can't store is refused on both (`notes_stay_readable_on_windows_and_the_mac`).*

## 6. Home

- [x] **Home layout** (R1). Settings › General remembers List (default) or Tiles independently of the style. Review Queue, Conflicts and Timeline come first, then Collections with Profile, Projects, Knowledge and Journal. Pending changes stand out. Verified with a temporary vault in Daylight List and Midnight Tiles, including the Organize menu and returning to a one-column review.
- [~] **Organize** on Home offers Add Memories from an AI, Reorganize with AI, Check Memories, Tidy Up Notes and Copy AI Briefing. The memory count opens Atlas. Keep New Note, Start a Chat, Organize Inbox (when dumps wait) and the folder button for File Explorer. *Organize Inbox files them with Phi-4-mini, and offers the download when it isn't there; tested end to end with a stand-in model on the real engine, still to try with Phi-4-mini itself.*
- [x] Memory check: findings with note and line, **Suggest Fixes** (stage fixes for review), "No problems found."
- [x] "Projects not updated in a month" / "Every active project was updated recently."
- [x] DreamR card: "DreamR is reorganizing your memories…" with progress, or "A dream is ready to review" with **Review…**.

## 7. Notes

- [x] Note editor: Edit, Edit and preview side by side (Split), Preview; default from Settings › Editor; Split keeps both columns readable.
- [x] Markdown editor with fixed-width or system font and size 10–30 pt; preview rendering matching the Mac's.
- [x] Debounced save with the loaded content hash and vault id; conflicts reported; **Ctrl+S** saves; **Recover Unsaved Draft** (Memory menu and note menu).
- [x] Note details panel ("About this note"): Title, Status (active, completed or archived), How sure (verified or inferred), Tags, Came from; **Save Details**; "Linked from"; "Earlier versions" with **Restore This Version**.
- [x] Note menu: Rename… (with "Also update links to it in other notes"), Reorganize with AI…, Show File in File Explorer, Move to Recycle Bin… (confirmation).
- [x] New Note (Ctrl+N): name, kind of note, and where it will be saved.

## 8. Search

- [x] Quick Search palette (Ctrl+K): "Search memories or commands", statement-level hits with note, section and line.
- [x] Settings › Search › **Search by meaning** (off by default) with the same explanation; on Windows the switch turns on once the model is downloaded, with **Download** beside it.

## 9. Search by meaning on Windows

The Mac uses Apple's built-in contextual embedding (no download). Windows has no built-in equivalent on most PCs. **Decided (3 Dec 2026): option 1**, a small model on this PC. The options were:

1. **A small embedding model run with ONNX Runtime** (`ort` crate), such as multilingual-e5-small (about 120 MB, 100 languages) or all-MiniLM-L6-v2 (about 90 MB, English). Downloaded once with your OK, kept in `%LOCALAPPDATA%\EditR\Models`. Fully on this PC. *Chosen.*
2. **Windows AI APIs** (on-device, built into Windows): only on Copilot+ PCs with an NPU. This PC (Core i7-12700H) isn't one.
3. **LM Studio or Ollama's embedding endpoint**, when one is running.

- [x] multilingual-e5-small (int8, 118 MB, plus its 17 MB tokenizer) behind `embed::vectors()` on Windows, run by the engine through ONNX Runtime (`ort`, loaded at run time from the shared runtime folder), with "query: " prefixes, mean pooling and L2 normalisation; `related_meanings_are_closer` passes with the real model. Without the download, search uses words only.
- **≠** vectors differ from the Mac's, which doesn't matter: the index lives on each computer, not in the vault.

## 10. AI changes, Review Queue, conflicts and history

- [x] Settings › AI Changes: **Ask me first** / **Apply at once** with explanations; compact segmented picker elsewhere.
- [x] Safety: Keep a history of every change; Protect note files from other apps (read-only attribute; disabled for cloud folders with the same reason).
- [x] Maintenance: **Tidy Up…** (stages the note-format upgrade and date re-filing for review) and **Check Now**.
- [x] Review Queue: each change with a readable title, source AI, target, reason, age; warning when two proposals change the same note; diff "Before and after" or "In one column"; **Approve** (after looking), **Reject**; **Approve All** (oldest first, confirmation, summary of changes left because their note changed).
- [x] Conflicts: **Keep What I Have**, **Use the New Version**, or write your own merge.
- [x] Timeline: history entries with readable titles, "Today 14:05" dates, filter "Only this note", preview, **Restore** one note or all visible notes to a revision (confirmation).
- [~] Readable titles for changes made by the on-device model in the background while the window is open (section 13). *Built as on the Mac, a few changes at a time, stopped when you ask Phi-4-mini for something else; tested with a stand-in model, still to try with Phi-4-mini.*

## 11. Memory Atlas

- [x] Views: **Orbit**, **Canopy**, **Clusters**, **Map**, with the hint line for each; view buttons above the atlas (setting); zoom in/out/reset (Ctrl+=, Ctrl+−, Ctrl+0); Add Memory (Ctrl+Alt+N). *Drawn on a canvas from a port of `AtlasGeometry`, `AtlasCamera` and the drawing in `AtlasPlot.swift`, with the same sizes, colours and label rules.*
- [x] Orbit: a globe of memories grouped by kind, halo and title per kind, drag to rotate, pinch (touchpad) or wheel to zoom, click to select and bring to front.
- [x] Orbit **momentum**: flick and it carries on turning under friction (`OrbitCoast`: same speed caps and fade), grab or click to stop; Settings › Atlas: **Keep Orbit spinning after a drag** and **Momentum** Light–Heavy (0.1–1); never spins with Reduce Motion.
- [x] **+** Orbit **direction** ("Follows your finger" / "Moves the other way"): the Mac doesn't have this setting today; the Android app does. *Decided (3 Dec 2026): Windows adds it; you'll add it to the Mac later.*
- [x] Canopy: each branch grows from the memory it links to.
- [x] Clusters: grouped by memory type; **Show folder lines** (dotted lines join memories in the same folder, in Orbit and Clusters); "Not yet linked" shelf.
- [~] Map: radial mind map (owner at the centre, then categories, branches, memories), distinct hues per category; Rename branch (renames everywhere), Move to Branch… with existing-branch suggestions, Open, Edit; Organize Branches with the on-device model. *Organize Branches uses Phi-4-mini, and offers the download when it isn't there; still to try with Phi-4-mini itself.*
- [x] **+** **List** view: the Mac has no List view today (the Android app has one, a page per kind). *Decided (3 Dec 2026): Windows adds it; you'll add it to the Mac later. Done as on Android: All, Profile, Projects, Knowledge and Journal chips; under All the map's categories (open one for its branches) and then every memory, newest first. Clicking a memory selects it for the inspector.*
- [x] Links: curved links with direction; Connect / Edit Connections… (add, redirect, remove a link), Add Branch…, Remove Memory…, Edit Markdown…, Reveal in File Explorer, "From vault" / "Same folder" link kinds.
- [~] Contents (outline): statements under each heading with sources (`ProvenanceLine`: AI, learned, effective, verified, Sources popover with conversation and excerpt); Add Section…, Add Statement…, Edit Statement…, Move Up/Down, Move to Section, Remove Statement…, Rename heading, Remove Heading… (keep statements in Overview), Suggest Sections…, Reload; pending edits shown with Cancel Change. *Suggest Sections uses Phi-4-mini and lists the moves to apply or stage, as on the Mac; still to try with Phi-4-mini itself. Move to Section is a list of "Move to …" items in the statement's menu, as Windows menus here have no submenus.*
- [x] Empty atlas message.
- [x] Inspector under the atlas for the selected memory: path (shows the file in File Explorer), Connect, Contents, More (Edit Markdown…, Add Branch…, Edit Connections…, Show in File Explorer, Remove Memory…), Links to / Linked from, and the statements preview. Removing a memory moves its file to the Recycle Bin.

## 12. Share with Other AIs (Ctrl+Shift+B)

- [~] **Bring in memories from an AI**: copy the export prompt, paste the reply, From (detected AI or chosen), conversation title or ID, **Add to My Memories** (organizer) or **Save for Later** (inbox). *Add to My Memories files the export with Phi-4-mini (the Mac's organizer ported to Rust in `local/organizer.rs`), or keeps it in the Inbox without it; tested end to end with a stand-in model on the real engine, still to try with Phi-4-mini itself.*
- [x] **Ask connected AIs**: tick AIs in the chat, optional focus, **Ask N AIs**, each AI shows whether it replied and how many changes wait (`AskForMemories`); Go on Air / Copy Invitation when off air. *Uses the chat other features use: the one shown when AIs are in it, else any chat with AIs.*
- [x] **Give an AI your memories**: choose folders, Shorter–Longer with word estimate, **Copy Summary**.
- [x] Settings › Connected AIs › AIs on the web: **Copy Prompt**.

## 13. On-device intelligence on Windows

The Mac uses Apple Intelligence (Foundation Models, on device) for: filing memory exports (`MemoryOrganizerService`, about 1,000 lines of prompts and guards), readable titles for changes, Organize Branches, Suggest Sections, explaining permission requests, an "Apple Intelligence" member in chats and councils, and as a Reorganize and DreamR choice. Windows has no built-in model on this PC. **Decided (3 Dec 2026):** EditR runs Phi-4-mini on this PC wherever the Mac uses Apple Intelligence, and, exactly as on the Mac, you can also choose LM Studio or Ollama, or your Claude Code, Codex or Gemini, in each place the Mac offers a choice of AI. The options were:

1. **A local model run by EditR** with ONNX Runtime GenAI and DirectML (uses the GPU): Phi-4-mini-instruct (about 2.5 GB) or Phi-3.5-mini (about 2.2 GB), downloaded once. Closest to Apple Intelligence: private, offline, similar size. Slow on CPU-only PCs.
2. **Windows AI APIs (Phi Silica)**: built into Windows, but only on Copilot+ PCs. Used automatically where present.
3. **LM Studio or Ollama** that you run yourself: EditR already supports LM Studio models on the Mac.
4. **Your installed Claude Code, Codex or Gemini**: best quality, but memories leave the PC, unlike Apple Intelligence. Only with your explicit choice.

- [~] Phi-4-mini-instruct (GPU int4, 3.4 GB, ONNX Runtime GenAI 0.14.1 with DirectML 1.15.4, falling back to the processor), downloaded once with your OK, named "Phi-4-mini" in every place the Mac says "Apple Intelligence": filing exports, change titles, Organize Branches, Suggest Sections, explaining requests, the chat and council member, Reorganize and DreamR. *All wired; replies follow a JSON schema through GenAI's guidance, as Apple's guided generation does. Still to run with the real model.*
- [x] LM Studio and Ollama models as chat members and AI choices, as LM Studio is on the Mac (Ollama added beside it); Claude Code, Codex and Gemini as on the Mac.
- [x] Settings › On-Device AI: each model's size, **Download** (with what it needs first), progress, **Stop** and **Remove**; every file checked against a pinned SHA-256, interrupted downloads resume. **+** the Mac needs no download.
- [x] **+** **Run Phi-4-mini on**: with a separate graphics card, Automatic (Windows' high-performance card), each card by name, or the processor. DirectML would otherwise take the first card Windows lists, often the processor's graphics. *Chosen through GenAI's `luid` option; a card that fails falls back to the processor until the choice changes, and a failed reply reloads the model.* **≠** the name and the model differ; organizer prompts are tuned for Apple's model and need re-scoring with the chosen one (`make eval` equivalent).
- [x] **+** **File imports with**: Add to My Memories and Organize Inbox can use a connected AI (Claude, Codex, Gemini, LM Studio, Ollama or the MixR council, picked as in DreamR) instead of Phi-4-mini, saying that the imports are sent to it. *The organizer's `Brain` is `local::Asked` around Reorganize's `ask`: the schema goes in the prompt, a reply is checked against all of it and asked for once more when it falls short; Stop closes the AI app.* The Mac files imports only with Apple Intelligence.
- [x] With no model available, exports go to the inbox and **Organize Inbox** files them later, as the Mac does when Apple Intelligence is unavailable.
- **≠** The organizer's prompts are the Mac's, tuned for Apple's model; they still need scoring with Phi-4-mini (the Mac's `make eval`).
- **≠** Microsoft's Windows builds of ONNX Runtime can log usage events through Windows' own diagnostic data (ETW), following Windows' setting for optional diagnostic data. The engine turns this off (`with_telemetry(false)`); ONNX Runtime GenAI, which runs Phi-4-mini, has no call to turn it off. No memory text is in those events, and nothing EditR sends goes anywhere else.

## 14. Reorganize with AI (Ctrl+Shift+R)

- [~] Choose memories (filter, "N chosen"), instruction (typed or spoken), AI choice (Claude Sonnet default, Codex at medium effort without Claude Code, **More**: another AI, model and effort, the on-device model, LM Studio or the MixR council), **Use the Recommended AI**. *Speak uses Whisper (section 16) and Phi-4-mini is a choice. Tested with stand-in apps and the real engine; still to try with the real Claude Code, Codex and Antigravity.*
- [x] Preview: each change with a line diff (unchanged runs over six lines shortened), skipped notes listed; **Apply N changes**, **Discard**, **Try Again**, **Reorganize More**, **Hide** (keeps working in the background), **Stop**.
- [x] Backups for a day; Recent reorganizations with **Revert** (and **Revert Anyway** when notes changed) and **Keep Changes**.

## 15. DreamR

- [~] Settings › DreamR: how often (off, daily, weekly, monthly), with which AI (including the council and the on-device model), **Dream Now**, Dreams list with **Revert** for 7 days. *Phi-4-mini is a choice once downloaded.*
- [x] Scheduled dreams once the PC has been idle 15 minutes while EditR runs (window or tray), checked every 5 minutes. *Idle time from `GetLastInputInfo`; the schedule lives in the app's Rust side, so it keeps going with the window closed.*
- [x] Dream progress ("done of total · time"), DreamR's moon mark with twinkling stars, **Stop**.
- [x] Review Dream: change by change, **Apply N changes**, **Discard Dream**, **Later**; batches that didn't finish and private notes left out are reported.
- [~] Toast notification when a dream is ready. *Sent through WinRT with the installer's app ID (`com.editr.app`); Windows shows it only for the installed app, so it's still to see once Phase 5 is installed.*
- [x] Memory menu: Dream Now, Review Dream….

## 16. Dictation

The Mac uses Apple's Speech framework, on device where the language allows. **Decided (3 Dec 2026): option 2**, Whisper on this PC; **changed (15 Dec 2026)** to Parakeet on this PC, English only, with option 3 as an opt-in. The options were:

1. **Windows voice typing** (Win+H): the microphone button opens it in the message field. No code to maintain and all languages Windows supports, but it uses Microsoft's online recognition on most PCs.
2. **Whisper on this PC** (`whisper.cpp`): fully offline, base model about 150 MB, small about 470 MB.
3. **Windows.Media.SpeechRecognition**: free-form dictation needs Windows' online speech setting.

- [~] NVIDIA's Parakeet TDT 0.6B v2 (English), its 8-bit ONNX export (about 660 MB) downloaded once with your OK and run on the processor with the ONNX Runtime EditR already downloads, fully offline. About 0.3 seconds to read 5 seconds of speech on a 12th-gen Core i7. What has been heard is read again every second, so text fills in as you speak; dictation longer than 25 seconds is read in parts. The old Whisper download is deleted.
- [~] **Settings › Voice › Speech to text**: Windows speech recognition instead, quick and streaming, labelled as sent to Microsoft; it needs Windows' Online speech recognition on and says so when it's off.
- [~] Microphone button in chats and **Speak** in Reorganize; microphone used only while dictating (WASAPI, converted by Windows to 16 kHz mono), stopped after five minutes, when the chat or sheet closes, or when Reorganize starts. **≠** whichever option, not Apple's recogniser.

## 17. Connected AIs

- [x] Settings › Connected AIs › Connect an AI app: picker (Claude Desktop, Claude Code, ChatGPT & Codex, Cursor, Google Antigravity, LM Studio), instructions, setup code with the helper's Windows path (backslashes escaped in JSON, TOML literal string for Codex), **Copy Setup Code**, notice to paste and restart.
- [~] Windows locations named in the instructions: Claude Desktop `%APPDATA%\Claude\claude_desktop_config.json`; Claude Code `.mcp.json` or `claude mcp add`; Codex `%USERPROFILE%\.codex\config.toml`; Cursor `%USERPROFILE%\.cursor\mcp.json`; Antigravity's MCP settings; LM Studio `%USERPROFILE%\.lmstudio\mcp.json`. Each checked against the app on Windows. *Written in the instructions; each still to check against the app on Windows.*
- [x] `.mcp.json` in the repository stays Mac-only; a note in CONTRIBUTING for Windows.
- [x] Each AI: Can see (Everyday memories / Everyday and personal / Everything, including private) and Detail (Brief / Standard / Full), plus "New AIs" defaults; AIs appear after they first connect.
- [x] Chats: **Web search on for new AIs**, **Start new chats on air**.
- [x] 14 MCP tools unchanged (they're in the engine).

## 18. Chat (WavR and MixR)

- [x] Chat tab list: open chats (mode, on air, working, ✕ to close) and saved chats by project; **New Chat** (shown only while in a started chat; an empty chat is reused).
- [x] Several chats at once, each with its own room code, AIs and council; each keeps its unsent draft.
- [x] Modes **Group** and **Council**, switched any time; Council answers as **MixR** with **How the council worked** (lead, time, steps folded away) while the chat is open.
- [~] AIs EditR runs: counts with − and + per AI (Claude, Codex, Gemini, the on-device model, each LM Studio model; "Start LM Studio's local server to add its models"), **Add AI with a Model…** (on Windows a model picker beside each AI instead, Claude's in the order Opus, Sonnet, Fable, Haiku, with − and + counting that model's AIs), per AI model (renames it and starts a new conversation), effort, **Web search**, − to remove; **Lead the Council** (right-click); **Set Up AIs…** (models, effort and which AIs new chats start with, and the AIs DreamR and Reorganize use). *Phi-4-mini is one of the local models once downloaded.*
- [~] Claude Code (`claude -p --tools ""`, or only `WebSearch,WebFetch`), Codex (`codex exec --sandbox read-only --ephemeral -c web_search=…`), Gemini through Antigravity (`agy --sandbox -p`), in an empty folder, with `EDITR_EXPLAINING`; one conversation per chat resumed with only the new posts (`--session-id`/`--resume`, Codex thread, `--conversation`), new conversation if resuming fails, folder deleted when the member leaves. **≠** each app's Windows build must support the same flags (Codex's read-only sandbox and Antigravity's sandbox on Windows are checked before this item is ticked). *Built as on the Mac. Tested with stand-in apps and the real engine; still to try with the real Claude Code, Codex and Antigravity.*
- [x] Group mode: each AI answers in turn; @Name to hear only from that AI; up to six AI messages in a row; "Name is writing…"; message byte limit shown.
- [x] Council: lead drafts, others review in parallel, lead changes after `inertia` reviews with `cooldown` rounds; **Quick ↔ Thorough** effort slider (detents with a pop, icon bounce, sparks and "Full effort" at Thorough, sweeping light; Native white knob, Folio ink dot, Bloom slim handle that narrows while held); **More**: budget by rounds, time or usage, cooldown, inertia; **Stop**. **≠** no trackpad haptic tap on Windows (no API for it).
- [x] **On Air** toggle (top of chat and beside it), **Copy Invite** (goes on air if needed), **Stay Tuned**, **Save History**, **Name…** (title and project); invited AIs listed with − to remove and **Allow** to let back in; off air, invited AIs are refused and EditR's AIs carry on.
- [x] `wavr_read`, `wavr_post`, `wavr_listen` over the named pipe; last 100 posts served; room open while the window is open (in front or behind), ended by closing the chat, the window or quitting.
- [x] Autosave a second after the latest message, through `chats save`; saved chats in `_chats/<project>/`; open, **Continue This Chat**, rename, move to project, new project, rename project, Show in File Explorer, delete to Recycle Bin.
- [~] Avatars drawn in code (pixel critter for Claude, knot for ChatGPT, prompt for Codex, sparkle for Gemini, arch for Antigravity); **≠** the Apple Intelligence avatar uses Apple's logo, which can't be used on Windows; the on-device model gets the on-device mark local models have.
- [x] Toolbar: hide or show the chat list (sidebar) and the AIs beside the chat (panel).

### Computer Use · C1

- [x] Separate `editr-engine computer` server with just `screenshot` for preview sessions. The local preview starts a child with a one-use UUID on the same-user pipe. Changing rooms, cancelling, disconnecting or timing out ends the request. Preview sessions cannot drive or send input. Ordinary memory MCP keeps its 14 tools.
- [x] **≠** Windows Graphics Capture targets one window. No desktop capture or desktop crop. A generated 420 × 180 sample produced identical JPEGs with and without an overlapping black window. Moving and resizing invalidated the original selection. Tests cover request and encoded reply limits, stale IDs and negative screen origins.
- [x] Settings › Computer Use shows capture and UI Automation availability and asks before capture. Verified the sample prompt in the Windows app. The automated local MCP round trip returned a JPEG.
- [x] Allow Once displayed only the Kingfisher sample at 420 × 180 physical pixels, 280 × 120 logical pixels and 144 DPI. Clear removed the image and dimensions.
- [~] Local preview in Settings. **≠** Only the generated sample or one eligible Notepad window is selectable. Check Notepad with disposable content, denied access and multiple physical displays separately.
### Computer Use · C2

- [x] Separate Direct tool list and one-turn settings for Claude Code, Codex and Gemini. The preview retains just `screenshot`. Checked expired MCP sessions and temporary stand-ins for all three drivers, including preserving a conflicting Antigravity registration. **≠** Registration uses the installed CLI only when starting a Gemini turn.
- [~] Choose an eligible seat in the current chat. Share a window for a task, then review pointer or keyboard requests in the top window. The orange marker shows the requested location on the approval preview. **≠** The Windows allowlist currently covers only one open Notepad window. List and Open expose and activate that window. Other apps, including terminals and code editors, remain inaccessible. Launching arbitrary programs is blocked.
- [~] Windows UI Automation checks the control and foreground window before and after approval. Pointer clicks, scroll, drag, Unicode typing and a limited set of editing keys use SendInput. Text, deletion, undo, redo, Enter, drag and non-left clicks always ask again. Paste, external submission and payment controls are unavailable. Live AI usage and input into real documents remain untested.
- [x] Exclusive Ctrl+Alt+Esc registration and release, four stop displays, last-input clock changes, 500 cancelled approval cases, stale IDs, 1,000 rounds of malformed coordinates and a 256 KiB bounded event log. Only fixed events, timestamps, process and run IDs, elapsed time and working set enter the log.
- [x] In Direct Lab, the chat shortcut opened Computer Use with the first eligible seat selected. Selecting a second stand-in changed the driver. Test Stop Without an AI hid EditR, showed the Stop window, and Ctrl+Alt+Esc returned to Settings with a Start and Stopped entry in the log.
- [~] Verify on additional displays, with real CLI versions, physical takeover during input and full tray/quit scenarios. Broader app permissions, a travelling pointer and look-only windows are outstanding.

### Computer Use · C3

- [x] Models Lab window check with a temporary server. Skip for Now dismissed setup, startup defaulted to None, a second load was refused, unloading Fast updated Settings and Chat, and 3.7 GiB available triggered the cold-load warning.
- [x] LM Studio model inventory, load, recheck and unload by instance ID against a loopback fixture. One model at a time, no automatic Medium fallback and no startup load unless selected. **+** Windows uses the smaller of available physical memory and commit headroom. Tests cover the 1 GiB floor, max(file size, 3 GiB) plus 2 GiB for cold loads and reduced capture limits. **≠** Oversized Direct frames are refused under pressure to preserve exact pointer coordinates.
- [x] Fast and Medium distinguish 0.8B, 4B and 4-bit quantization. Vision-only choices, legacy Quick, Thorough and Mage preferences, per-model Computer Use effort and the custom Medium reasoning option have fixture coverage. Finder proportions and the legacy 1920 × 1080 canvas are tested separately. Local execution and Crew use these settings in later phases.
- [~] **≠** Windows recommends GGUF via LM Studio instead of MLX. Progress parsing and path checks use fixtures. Removal requires confirmation, an unloaded model and a single verified GGUF in the default model folder. Shared projectors, split weights, directories and reparse points are excluded. Real downloads, recycling, startup loading, inference and hardware pressure under actual model load still need validation.

### Computer Use · C4

- [x] Review local steps without sending input. The parser handles numbered actions, quoted punctuation, typed text and completion criteria. Invalid chains, unknown shortcuts and ambiguous targets are rejected. Tests include 1,000 malformed coordinates and checks for Fast correction and ambiguous snapping.
- [x] Windows OCR on 56 generated nine-button images, seed 6513, light and dark, Segoe UI, Arial and Calibri at 96–192 DPI. 486/500 inside the target, 14 misses, no wrong controls, median 15 ms and p95 31 ms per image. This measures recognition on offscreen fixtures only.
- [~] **≠** Only the approved Notepad editor is actionable. Windows UI Automation, local OCR and optional LM Studio vision finder share the Direct guard. No clipboard access, other apps, navigation, closing windows or model retry. Frames are compared after input and cannot prove the intended edit. Real finder accuracy, reasoning models, multi-monitor input and full end-to-end execution remain unverified.

### Computer Use · C5

- [x] Separate planner and executor tool lists. The planner pipe refuses raw input and screenshots. Hybrid returns label presence and step reports. The local draft parser rejects unknown tools and malformed plans. Five pace settings bound actions, hand-off time and settling.
- [~] **≠** Only one approved Notepad editor. Tandem starts an isolated executor per hand-off and carries a bounded history of this turn. Local planning with Phi or LM Studio drafts one structured call for review. Live model compatibility, real input and multi-app execution remain unverified.

### Computer Use · C6

- [x] Unit tests cover silence after speech, old and spoken posts, transcript warnings, stale turn filtering and short reply excerpts. The composer grows to 20 lines.
- [~] **≠** Go Live opens a group chat panel and starts muted. Whisper runs on this PC. Only installed local WebView voices are offered. Listening pauses during replies. A real microphone, playback and saved chat reopening remain unverified. Standalone Computer Use voice driving, a floating voice panel, talk-over, spoken approval, steering and an external voice endpoint are outstanding.

### Computer Use · C7

- [x] The entire local plan is checked for foreground actions before the first step. Borrow the screen is opt-in and resets after use. A failed UI Automation call cannot fall through to foreground SendInput.
- [~] **≠** Background mode supports label checks, waiting and vertical UI Automation scroll in one approved Notepad window. Foreground plans return to EditR and attempt to restore the pointer on uninterrupted success. Background editing, other applications and two-window focus tests remain unverified.

### Computer Use · C8

- [x] Crew tool list is separate from Direct and Hybrid. Tests check the worker count, duplicate names, memory threshold and planner tool boundaries.
- [~] **≠** Up to six named workers share one approved Notepad editor in sequence. Each worker has an effort setting and approval marker. The memory estimate reserves 1 GiB plus 128 MiB per worker before model-specific checks. Jobs run on crew_start and return a one-use report ID for crew_wait. Failure stops the session. Parallel applications, Crew voice control, partial recovery and live workers are unverified.

### Computer Use · C9

- [x] Per-phone Off, Follow and stop, and Control. Control needs chat posting. Reducing chat access clears Control. Windows checks the paired session, answer key, action and one-use request ID. PC identity remains in discovery, pairing, QR and hello.
- [~] **≠** Follow shows generic progress only. Control may select a planner for the next Settings refresh. Starting input still needs review on the PC. Pause takes effect between actions. Typed or spoken instructions post to the current live group and stop the turn for fresh review. Android handles biometrics, speech and notifications. Simulated phone coverage only.

### Computer Use · W1 (whole screen)

- [x] Whole-screen target: the monitor EditR is on, captured with Windows Graphics Capture and scaled to a 1280-pixel longest side, as the Mac's `look()`. EditR's bubble is excluded from capture, and visible windows of never-allowed apps are blanked before the image leaves the capture code. An opt-in test captured this PC's screen.
- [x] App policy ported from `UsRGuard`: never-allowed, look-only and committing words, per-chat grants by executable at click or full level, password fields refused for typing, and **Allow Computer Use without asking** (`usrAllowWithoutAsking`). Rust unit tests cover grants, protected apps, passwords and committing buttons.
- [~] **≠** Windows additions to the policy: Task Manager, Registry Editor, MMC, Start search and Windows Security are never allowed; File Explorer is click-only because its address bar runs typed commands; Settings is look-only because Windows gives no per-page window title. The Windows key and paste (Ctrl+V, Shift+Insert) are refused, Ctrl+Alt combinations stay reserved, and Alt+F4 asks every time. Elevated apps are refused.
- [~] Every screen action is checked twice: before the approval and again before SendInput, which requires the same app, the same controls under the pointer or focus, the same window in front and no owner input since. A screenshot older than 90 seconds, or taken with another window in front, must be retaken. Store apps are judged by the app inside ApplicationFrameHost.
- [~] `open_app` brings a running app forward, launches a Start menu shortcut or built-in app, or opens a web address in the default browser, after the policy and the owner allow that app. `list_apps` names open apps, front first. Live end-to-end use with a real driver, multi-monitor input and Store app launching remain unverified.
- [~] **≠** Background work stays Notepad-only. On the screen, `usr_look` and local steps find text with Windows OCR (and the optional vision finder) instead of Notepad's control walk.

### Computer Use · W2 (Go Live, hands-free)

- [x] Home's Go Live opens a chat titled Hands-free in the Go Live project with the chosen driver seat (`handsFreeKind`, `handsFreeModel`, `handsFreeMode`; Claude Haiku in Direct by default), hides EditR and shows the bubble. Settings › Computer Use › Go Live, hands-free lists Claude's models and Codex's and Gemini's from their catalogs for the apps set up, and Direct, Hybrid or Tandem.
- [x] Each thing said is recorded as a spoken owner post without prompting the room, then runs as a whole-screen Direct turn with the session's last six exchanges as context. Said during a turn, it is appended to the driver's next tool reply; words no turn took become the next task, and a stop drops them. Replies are recorded as the driver's post and read aloud; "Stopped." and refusals are shown, not read.
- [x] Options in a reply that asks a question (numbered, lettered or bulleted, two to six) become buttons, ported from `HandsFree.choices(in:)`; an option can be said by name or number. Rust and Vitest cover options, history, steering, spoken commands and the request built from Settings.
- [~] **≠** Voice answers: “allow” and “always” answer app requests; Send, Pay, Delete and Alt+F4 confirmations need a click (the Mac accepts a spoken answer). “deny” always works. Rust enforces this for spoken answers.
- [~] Listening uses local Whisper dictation in the bubble and pauses while a reply is read. Clicks on the bubble give the keyboard back to the app the AI was working in and don't count as a takeover once the pointer is on the bubble; moving the pointer there across the screen does. A real microphone, playback, Hybrid and Tandem under Go Live, and a full spoken session remain unverified. Go Live history in Settings › History, push to talk and room-noise rejection are later phases.

### Live voice · V1 (0.6.8 listening)

- [x] `dictation.rs` ports `VoiceActivity` and its `Gate` (usual and near, the Mac's 0 to 1 level scale, ±5 dB and ±0.1 s sensitivity, room floor followed while quiet, body check that drops short bursts). Live dictation reads only from 0.3 s before speech starts, and ends empty instead of failing when nothing was said. Rust tests cover silence, a steady room, a voice across the room, a close voice, the pause, dropped bursts and sensitivity.
- [x] Settings › Voice › Listen: Hands-free, Hold Right Ctrl, Hold Right Alt (**≠** the Mac's Right Option, Right Command and Fn; Windows has no Fn key event, and Alt can open menus, which the footer says). The key is read with `GetAsyncKeyState`, so it works in any app without a keyboard hook. Listen only to the voice nearest the PC, Microphone sensitivity and Pause before sending (0.5 to 3 s) match the Mac's keys `liveTalkKey`, `liveNearVoiceOnly`, `micSensitivity` and `livePause`.
- [x] Quieter Live: `excerpt` ports `LiveVoice.forSpeech` and `withoutAINotes`; Computer Use reports, “Stopped.” and “Paused.” are not read. Go Live's spoken words are the Mac's `approvalAnswer` and `command` lists; the short-burst rule is `tooShort`. Vitest covers them.
- [~] **≠** Sensitivity applies to Live only: Windows dictation into the message box records until you stop it, with no gate. Listening still pauses while a reply is read hands-free (the Mac keeps a harder gate open to hear the owner talk over EditR); with push to talk the key can interrupt. Not verified with a real microphone, a noisy room or a held key in another app.

### Models and Computer Use · M1 (versions, More Models, Driver and Executor, AI pointer)

- [x] `ai/claude_models.rs` ports `ClaudeVersions` (parse, newer, learn, older, titles; fallbacks Fable 5.2, Opus 5.5, Sonnet 5.5, Haiku 5.5) and `ClaudeCatalog` (newest `-cc.json` in `%USERPROFILE%\.claude\cache\model-catalog`, read at most every 30 s; main models by family, the rest as More Models, notes and effort levels) and `MixRCatalog.newestFirst` for Codex. Versions are kept in `claude-versions.json` in the support folder. Claude Code now runs with `--output-format json`; plain text is still accepted. Checked that this PC's Claude Code list parses (4 main, 9 more); tests use built-in versions only.
- [x] Model menus (seat controls, Add AI, Reorganize) put older models under More Models after a divider and show Claude Code's notes. Seat names carry versions, and mentions and copy numbers work with them (“@Claude Haiku 5.5 #2”).
- [x] Settings › Computer Use asks Driver and Executor over the existing modes (`executorOf`, `fromExecutor`); Go Live adds `handsFreeWorker` for its cloud executor. Find targets names Holo Fast and Holo Medium.
- [~] Show AI Pointer: a click-through, non-activating, capture-excluded window placed 2 px past the target on screen actions, named after the driver in its worker colour, removed at the end of the turn. **≠** Not shown for Notepad-only targets or local steps, and it jumps rather than travels. Not yet seen on a real screen or a second monitor.
- [~] **≠** No per-chat Computer Use menu (Use This PC, Driver, Executor) yet; the choice is in Settings.

### Chats · C10 (Solo, the 0.6.7 chat list, History)

- [x] Solo, Group and Council in the chat's switch; `chat_action` `mode` takes `{mode}` (old phones' `{council}` still works) and `level` moves Solo's slider. `ai/levels.rs` ports `ChatLevels`: `chatLevels` (at most 5 stops, kind+model+effort), `chatLevelStart` (default 1), `chatDefaultMode` (default Solo), and the Mac's defaults (Claude Haiku, Sonnet/medium, Opus/high, else Codex low/medium/high, else Gemini). Room keeps `solo`, `solo_level`, `group_members` and a `swapping` flag as `WavR` does: a new Solo chat's AI joins with the first message (`settle_solo` in `say_as`), a single AI keeps its seat, several step aside and come back on leaving Solo, and a second AI turns Solo into Group.
- [x] Solo chip under the message box with the effort slider and its words; the window sends the stop 450 ms after the slider settles. Settings › Connected AIs › Chats: mode for new chats, stops with AI, model (More Models), effort, Start, Move Up/Down, Remove, Add Stop, Use the Usual Stops. **≠** Move Up/Down buttons instead of dragging rows.
- [x] Chat list: New Chat, Search, Recents (open then saved, newest first), projects; untouched new chats hidden; ⋯ menu and × per row; Go Live (`Go Live` project) left out (`lib/chatList.ts`).
- [x] Settings › History: Chats / Go Live lists with search, Open, Delete; Delete History by span and kind, to the Recycle Bin, closing open copies.

### 0.6.8 polish · P6

- [x] Composer row (`--composer-row: 30px`): message box, microphone, Live, Solo chip and Send one height; the chip in the row beside Send.
- [x] `ThinkingMark.svelte` ports `ThinkingMark` (Folio nib line and Bloom seven-lobed scallop on a canvas at 30 fps while shown, one still pose under Reduce Motion; Native dots; Retro `PixelActivity`). Used for "is writing…" and, in Folio and Bloom, by `Activity`.
- [x] `LiveMark.svelte` ports `LiveMark` in CSS (Retro tally with pixel ring at eight ticks a second, Folio rust pill with swelling dot and ink ring, Bloom springing pill with three level bars and a voice glow, Native waveform). The composer's Live button toggles Live. **≠** Fluent's pulse icon stands in for SF Symbols' waveform.
- [x] `DictationMark.svelte` ports `DictationMark`: five level bars while listening. `dictation.rs` sends `dictation-level` `{target, level}` ten times a second from the last 0.1 s of audio.
- [x] Retro sliders: every `input[type=range]` in Retro draws the spectrum tray and fader cap (`app.css`), its fill kept in `--fill-n` by `lib/sliders.ts`. **≠** WebView2 (Chromium) styling only; no travelling dim cell while work runs.
- [x] Connect AI apps: the engine gains `connect status|add|remove` (`connections.rs` from the Mac's engine, with `editr-engine.exe`, case-insensitive paths, `%APPDATA%\Claude` for Claude Desktop and `;` PATH). `ai_connectable` finds the apps; `ConnectSetup` is offered once after a folder opens (`connectAIsSeen`) or when an app runs an older copy; Settings › Connected AIs › Connect an AI app above the setup codes. **≠** Claude Desktop from the Microsoft Store keeps its settings elsewhere and isn't found.
- [x] Settings › Usage: `ai/usage.rs` ports `UsageLimits` (Claude `rate_limit_event`, Codex `app-server` `account/rateLimits/read`, `agy usage --json`), kept in `usage-limits.json`. Claude Code now runs with `--output-format stream-json --verbose`, and `claude_models::reply` reads either form. Plans in `usagePlans`. **≠** Codex and Antigravity are refreshed when the page opens, not after each answer.
- [x] `bloomRGB` apart from `accentRGB`, seeded from it once; phones get Bloom's colour in Bloom.

## 19. Permission requests

- [~] Settings › Connected AIs › Permission requests: Claude Code, Codex (ChatGPT), Antigravity toggles with their explanations; **Wait for my answer** (30 s, 1, 2, 5 min); **Explain requests with** (the on-device model / your AI apps / the AI in the chat); **Explain every request automatically**. *Done; EditR's AI on this PC explains with Phi-4-mini once downloaded, and the AI apps explain until then.*
- [x] Hook installs into each app's own file keeping a `.before-editr` copy; removing takes out only EditR's entry.
- [x] Requests over the `permissions` pipe: submit, status polling, withdraw; nothing answered in time or EditR closed → the app asks itself (Antigravity: `ask`).
- [x] Request cards on top of every screen and in the tray panel: who is asking, countdown ring, the exact command (Show All for long ones), folder, **Explain** ("Explaining in plain words…", "Written by an AI. Check the exact command before you decide."), **Dismiss**, **Deny** with optional note ("Tell Name why"), **Allow**. Native: Windows notification look (Acrylic); Folio and Bloom: raised cards.
- [x] Dismissed requests become a red badge beside that AI in the chat and in titles; click to Allow, Deny or Dismiss.
- [x] Explain runs the AI apps with no tools in an empty folder and `EDITR_EXPLAINING` set.
- [x] Tray icon turns into a shield while a request waits.

## 20. Devices: phones and other computers

### Phones
- [x] Settings › Devices: **Let paired phones connect** with status (Off / Starting… / On, N connected), problems shown, **Pair a Phone or Computer…**.
- [x] Pairing sheet: QR code of `editr://pair?v=&n=&h=&p=47820&fp=&c=` (same fields as the Mac; `h` lists the PC's `.local` name, its IPv4 addresses, then VPN and Tailscale addresses and name), "Or enter this code" (8 digits, 5 minutes, 10 wrong codes close it), then "Pair “name”?" with the six-digit number from `SHA-256("editr-pair|<pc fp>|<phone fp>")`, **Pair** / **Don't Pair**.
- [x] New phone: Can see Normal and personal, Standard detail, Suggest.
- [x] Each phone: online, Memory changes (Read only / Suggest, for my review / Full access, no review), Can see, Approve and reject changes from this phone, Chats (Off / Read / Read and post), AI permission requests (Off / See them / See and answer), **Remove Phone…** (phone deletes its offline copy).
- [x] Every protocol method the Mac serves, with the same JSON: `hello`, `home`, `snapshot`, `notes.batch`, `notes.list`, `notes.read`, `search`, `map`, `atlas`, `memory.add`, `note.edit`, `proposals.list`, `proposals.review`, `requests.list`, `requests.answer` (ECDSA P-256 signature over `editr-answer|<id>|allow or deny|<note>`), `requests.explain`, `requests.dismiss`, `chats.list`, `chat.read`, `chat.say`, `chat.new`, `chat.mode`, `chat.members`, `chat.count`, `chat.add`, `chat.remove`, `chat.allow`, `chat.member`, `chat.lead`, `chat.onair`, `chat.close`, `saved.continue`, `saved.list`, `saved.read`, `pair`; events `device`, `requests`, `vault`, `proposals`, `chats`, `chat`, `revoked`; the `style` reply for Match my Mac. *Tested by `tests/companion_e2e.rs` with a made-up phone; chats and requests through a stand-in for the app's side, including answers signed with the phone's key, forged and unsigned answers, and a phone limited to reading chats.*
- [x] Every phone request runs the engine as `device:<id>`; nothing built from vault files by hand.
- [x] `Companion\devices.json` in the same format, so a list could move between computers.
- [~] **≠** "Match my Mac" on the phone follows the PC's style, appearance and accent; the phone's label says "Mac" until the Android app's wording changes. *Android change only with your OK.*
- [x] Your Android phone pairs with the Windows app unchanged (tested with the real phone in Phase 4). *Paired a Galaxy S22 (Android 16) with the debug app on test data, 4 Dec 2026, by QR code and the number check.*

### Away from home
- [x] "Away from home": "Phones can reach this PC from anywhere through Tailscale", "A VPN is on…", or "Phones connect on the same Wi-Fi", with the addresses; Tailscale name from `tailscale status --json`.

### Other computers
- [x] **Connect to Another Computer…**: computers advertising EditR nearby (browsing `_editr._tcp`), or an address (IP or Tailscale name), eight-digit code, the number check; then the link is kept in `Companion\links.json` with its pinned key.
- [~] A Windows PC pairs with a Mac and with another Windows PC, both ways. **≠** the protocol's device kind is `mac` for any linked computer; the Windows app sends `kind: "mac"` plus `os: "windows"` (ignored by the Mac). The Mac app will still call a linked Windows PC a "Mac" in its own screens until its wording is changed. *Mac-side wording change only with your OK. PC to PC is tested by `tests/companion_e2e.rs` (two companions in one process); with your Mac still to try.*
- [~] **Linked computer states** (R2). Connection labels, loading, empty notes, no matches and retry for failed lists, reads and searches. Stale replies are ignored. Search filtering tested locally. Live checks with another computer remain open.
- [x] Linked computer rows: Can see only, **Remove…**; **Forget**.
- [x] **≠** Other computer's memories open in the main window (Open on its row; **Devices** goes back) rather than a window of their own, as Settings do: read live into memory, never written to disk; browse and search; "N memories come from name".
- [x] **Let AIs See These** (on by default): opens the `linked` pipe; AIs here get the other computer's map, search and notes, capped at their level, labelled by device.
- [x] **Add to This PC…**: preview (new memories, changed notes), Apply: Send to the Review Queue (default) or Add now with the "I've checked…" tick (Undo for 7 days).
- [x] **Replace This PC's Memories…**: needs the other side to share everything, the preview, the other computer's name typed, a tick, 30-day backup and **Undo**.

## 21. Tray (menu bar extra on the Mac)

- [x] Settings › General: **Keep EditR in the tray** ("Closing the window keeps EditR running there"); off by default. Removing the icon from the tray isn't possible on Windows, so only the setting turns it off.
- [~] Tray icon: shield while a permission request waits, antenna while a chat is on air (speech bubbles while an AI is writing), full tray while changes wait, otherwise the brain mark. Light and dark tray variants. **≠** monochrome Fluent glyphs instead of SF Symbols. *Every state is done (Fluent's Live, Chat multiple and Mail inbox all glyphs), with a tooltip giving the number of changes to review. The icons are white for a dark taskbar; the near-black mark for a light taskbar is drawn but not yet switched to.*
- [~] Left-click opens the panel (400 px wide, up to 720 px tall, Acrylic in Native) anchored above the tray: vault name and chat status (on air, who's in, talking or listening, Stay Tuned), permission cards, a mini atlas (any of the four views, its own view setting), "Waiting for your review" (three changes with preview, Approve after looking, Reject, "See all N"), Add a memory (Add with the on-device model, Save for Later, Add Memories from Clipboard), search with copy, status line, **Open EditR**, **Copy Summary for an AI**, quit. Right-click: a small menu (Open EditR, Quit). *Done except Add with the on-device model (Phase 6). Tested: fits its content up to 720 px, grows upward from the taskbar, opens notes in the window, closes when you click elsewhere.*
- [x] With the tray on, phones stay connected, permission requests keep coming and DreamR keeps its schedule after the window closes. *The companion, chats, requests and DreamR live in the app's Rust side, not the window.*

## 22. Settings window

One window with a sidebar (190 px), 780 × 560, explanations under every option, a notice line at the bottom. Panes in order: General, Editor, Memory Folder, AI Changes, Search, Connected AIs, Devices, DreamR, Atlas. The last pane opened is remembered. Opened from the sidebar, Ctrl+, and the tray. Every setting listed in sections 4–21 above.

- [x] **≠** Settings open inside the main window with a Back button. The sidebar groups Workspace and AIs and devices, with Atlas beside Search. The last pane is remembered.

## 23. Menus and keyboard shortcuts

**≠** Windows apps have no global menu bar. The Memory menu's commands live in a "⋯" menu in the title bar and in the Quick Search palette (which already searches commands), with the same shortcuts, Ctrl for ⌘ and Alt for ⌥.

| Mac | Windows | Command |
| --- | --- | --- |
| ⌘N | Ctrl+N | New Note |
| ⌘S | Ctrl+S | Save Note |
| ⌘K | Ctrl+K | Quick Search |
| ⇧⌘B | Ctrl+Shift+B | Share with Other AIs |
| ⇧⌘R | Ctrl+Shift+R | Reorganize with AI… |
| ⌥⌘N | Ctrl+Alt+N | Add Memory (Atlas) |
| ⌘= ⌘− ⌘0 | Ctrl+= Ctrl+− Ctrl+0 | Atlas zoom |
| ⌘↩ | Ctrl+Enter | Send in chat |
| ⌘, | Ctrl+, | Settings |
| — | — | Recover Unsaved Draft, Tidy Up Notes, Dream Now, Review Dream…, Sync Now (menu only) |

## 24. Tests and checks

- [x] `scripts\verify-windows.ps1`: Rust tests, SQL resource tests, fmt and clippy with warnings as errors, MCP and Atlas smoke tests against the built `editr-engine.exe`, the web UI's type check and tests, the app build, checks that the bundled helper is byte-identical to the tested one, and zero compiler warnings. *Done: the engine checks, then the app's svelte-check (warnings fail it), Vitest, the Tauri crate's fmt, Clippy and tests, a release build without the installer, and a hash check that the engine beside the app is the one that was tested.*
- [~] `scripts\companion-e2e.ps1`: the Windows twin of `companion-e2e.sh`: a throwaway vault and support folder, one phone pre-paired, the app started in the background, then a phone client that reads, suggests a memory, edits, chats, and answers a Claude Code request with a signed Allow and a Codex request with a signed Deny and note, plus the refusals (unsigned, forged, read-only). Runs `PhoneClient.java` when a JDK is present, so the same client tests both computers. *For now `windows/src-tauri/tests/companion_e2e.rs` does this in `cargo test` (and so in `verify-windows.ps1`): a made-up phone with its own rcgen certificate pairs (wrong code, number check), reads, suggests, gets refused when read-only, is removed and then refused. Chats and AI permission requests (signed Allow, forged and unsigned answers refused, read-only chats) are tested against a stand-in for the app's side; the shared `PhoneClient.java` is still to add.*
- [~] `scripts\computer-link-e2e.ps1`: the twin of `mac-link-e2e.sh`, two app instances with separate support folders linking and an AI reading both. *Covered by the same Rust test: a second companion with its own support folder links, reads, and answers a search through the `linked` pipe.*
- [~] Named-pipe tests (wrong user refused, size limits), CNG key tests (key not exportable, signature verifies), pairing number test vectors shared with the Mac and Android tests. *Named-pipe tests done in `editr-channel` (user-only DACL and owner check, size limits, timeouts, one server per port, concurrent clients). CNG key tests (made, reopened, signs, verifies, deleted) and the pairing number are tested in `companion::identity`; vectors shared with the Mac and Android tests are still to add.*
- [x] CI `windows-latest` job.
- [x] Never run against real memories: every script sets `EDITR_SUPPORT_DIR` to a temporary folder. *`verify-windows.ps1` sets `EDITR_SUPPORT_DIR`, `EDITR_HOOKS_HOME` and `EDITR_MODELS_DIR` to a fresh temporary folder and checks the engine used it; `windows-ocr-fixture.ps1` only draws test images and runs neither the engine nor the app.*

## 25. Icons: SF Symbols to Fluent UI System Icons

One icon set, regular weight by default and filled where the Mac uses `.fill`. Names are Fluent's (`ic_fluent_<name>_20_regular`). Names marked ~ are the nearest match and get checked when the icons are added in Phase 2.

| SF Symbol | Fluent | SF Symbol | Fluent |
| --- | --- | --- | --- |
| antenna.radiowaves.left.and.right | broadcast | antenna…slash | broadcast_off |
| apple.intelligence | sparkle ~ (on-device model) | arrow.clockwise | arrow_clockwise |
| arrow.down | arrow_down | arrow.down.circle | arrow_circle_down |
| arrow.down.doc | document_arrow_down | arrow.left.arrow.right | arrow_swap |
| arrow.right | arrow_right | arrow.triangle.2.circlepath | arrow_sync |
| arrow.triangle.branch | branch_fork | arrow.up | arrow_up |
| arrow.up.circle.fill | arrow_circle_up (filled) | arrow.uturn.backward | arrow_undo |
| bolt.fill | flash (filled) | book.pages | book_open |
| books.vertical(.fill) | library | brain, brain.head.profile | brain_circuit |
| bubble.left.and.bubble.right | chat_multiple | bubble…text.bubble.right.fill | chat_multiple (filled) |
| calendar | calendar | checklist | task_list_ltr |
| checkmark | checkmark | checkmark.circle(.fill) | checkmark_circle |
| checkmark.seal | checkmark_starburst | checkmark.shield | shield_checkmark |
| chevron.backward | chevron_left | circle.fill | circle (filled) |
| circle.hexagongrid | grid_dots ~ | clock | clock |
| clock.arrow.circlepath | history | cpu | developer_board ~ |
| crown(.fill) | crown | doc.on.clipboard | clipboard_paste |
| doc.on.doc | copy | doc.text | document_text |
| ear | ear ~ | editr.maclink (custom) | custom, drawn from the logo |
| ellipsis | more_horizontal | ellipsis.bubble.fill | chat_more ~ (filled) |
| ellipsis.circle | more_circle | exclamationmark.octagon | error_circle |
| exclamationmark.triangle(.fill) | warning | exclamationmark.shield.fill | shield_error (filled) |
| externaldrive | hard_drive ~ | externaldrive.badge.icloud | cloud_archive ~ |
| folder | folder | folder.badge.plus | folder_add |
| gearshape | settings | globe, globe.americas | globe |
| hand.raised(.fill) | hand_left | hare.fill | top_speed ~ |
| icloud | cloud | info.circle | info |
| laptopcomputer | laptop | laptopcomputer.and.arrow.down | laptop + arrow_download ~ |
| laptopcomputer.and.iphone | phone_laptop | link | link |
| link.badge.minus | link_dismiss | link.badge.plus | link_add |
| list.bullet | text_bullet_list_ltr | list.bullet.indent | text_bullet_list_tree |
| list.clipboard | clipboard_text_ltr | lock(.fill) | lock_closed |
| macwindow | window | magnifyingglass | search |
| mic.slash | mic_off | minus.circle | subtract_circle |
| minus.magnifyingglass | zoom_out | moon.fill | weather_moon (filled) |
| moon.stars(.fill) | weather_moon + sparkle ~ | moon.zzz | weather_moon_off ~ |
| network | globe_desktop ~ | paperplane | send |
| pencil | edit | pencil.line | pen |
| person.2.slash | people_prohibited | person.badge.plus | person_add |
| person.fill, person | person | plus | add |
| plus.circle(.fill) | add_circle | plus.magnifyingglass | zoom_in |
| plus.rectangle.on.rectangle | copy_add | plus.square | add_square |
| point.3.connected.trianglepath.dotted | plug_connected | power | power |
| qrcode | qr_code | scalemass.fill | scales (filled) |
| scope | target | sidebar.right | panel_right |
| slider.horizontal.3 | options | smartphone | phone |
| sparkle, sparkles | sparkle | sparkles.rectangle.stack | sparkle + stack ~ |
| square.and.arrow.down | save | square.and.arrow.up.on.square | share |
| square.and.pencil | compose | stop.circle.fill | record_stop (filled) |
| text.badge.plus | text_add | text.bubble | comment_text ~ |
| text.quote | text_quote | trash | delete |
| tray | tray_item ~ | tray.and.arrow.down(.fill) | mail_inbox_arrow_down |
| tray.full(.fill) | mail_inbox_all ~ | wand.and.sparkles, wand.and.stars | wand |
| wifi | wifi_1 | xmark | dismiss |
| xmark.circle(.fill) | dismiss_circle | xmark.shield | shield_dismiss |
| tree (Canopy) | tree_deciduous | house | home |
| tray.full (Review Queue) | mail_inbox_all ~ | person (Profile) | person |

## 26. Can't match exactly (summary)

- **Native style** follows Windows 11's look rather than macOS's (section 4).
- **Apple Intelligence**, **search by meaning** and **dictation** use other models on Windows: Phi-4-mini, a small ONNX embedding model and Whisper, all on this PC (sections 9, 13, 16). The organizer's prompts are tuned for Apple's model and are re-scored with Phi-4-mini.
- **Apple's logo** for the Apple Intelligence avatar isn't used (section 18).
- **Global menu bar**: commands move to a title-bar menu and Quick Search (section 23).
- **Trackpad haptics** on the effort slider: no Windows API (section 18).
- **Title bar controls** are on the right, Windows-style (section 3).
- **Settings** and **another computer's memories** open inside the main window, as in Windows 11's own apps (sections 20 and 22).
- **Code signing**: no Authenticode certificate yet, so SmartScreen warns on first run (section 1).
- **Linked computers** use the protocol's `mac` device kind; the Mac app and Android app call the PC a "Mac" until their wording changes (section 20).
- **Firewall**: Windows asks once whether EditR may use the network, and phones can reach the PC only on networks it allows, normally Private ones (section 1).
- **Per-file 0o600**: replaced by the user profile's ACLs (section 1).
- **List view** comes from the Android app, not the Mac; adding it goes beyond parity (section 11). Orbit direction reached the Mac in 0.7.0.

## 26a. Mac 0.7.0 to bring to Windows

The Mac added these in 0.7.0; the plan is in `docs/0.7.0-plan.md`. The engine parts are shared and already build on Windows. Items marked `[~]` are built and pass their tests under Wine, but haven't been tried on a Windows PC.

- **Crash repair without a log** (engine, shared): bare histories had no reflog, so the Windows repair found nothing to go back to. `git()` now sets `core.logAllRefUpdates=always`, and with no log the repair takes the newest commit no other commit builds on. Windows gets this with the engine; check it on the PC.
- **History waits for disk space** (engine, shared): under 500 MB free, `sync` holds history back and reports `history_waiting`.
- [~] **Check Up** (`checkup.rs`, `lib/checkUp.ts`, `CheckUpSettings.svelte`): engine `doctor` (shared) plus the app's MCP handshake, AI app and LM Studio rows, Fix buttons and Copy Diagnostics.
- [~] **Snapshots** (`lib/snapshots.svelte.ts`, `SnapshotSettings.svelte`; restoring names its new folder in a Save dialog): engine `backup create`, `backup list`, `backup restore` (shared); the app's folder choice, daily run and Restore.
- [~] **Secrets kept out** (`organizer.rs::without_secrets`): engine `secrets check`, the MCP `upsert` refusal and organizer `held_secrets` (shared); the app strips secret lines before the organizer reads an import.
- [~] **File imports with a connected AI** (already in Settings › On-Device AI; a failed import goes to the Inbox rather than falling back): the organizer's steps sent to Claude Code, Codex, Antigravity or LM Studio with each step's JSON schema, falling back to the on-device model.
- [~] **LM Studio server off** with Start Server (`studio.rs::start_server`) and **disk space before downloads** (`disk.rs`).
- [ ] **Solo stands in at a plan's limit**, **where EditR looked for AI apps** with Locate…, **any Holo version**, **cleanup of unused chat files** (engine `chats attachments`, shared).
- **Phone photos**: `chat.say` takes `photos`, posts carry `attachments`, and `chat.thumbnail` returns a small JPEG for a picture in that chat only.

## 27. Phases

- [ ] Port attachment selection and integrity checks, per-chat static plugin references, Auto jobs and guarded retries. Keep chat tools unavailable on Windows until the desktop broker checks grants.

- [ ] Match cursor edits, selected writer context, job workflow suggestions, Focus reply exceptions and chat.finished events.

- [ ] Port the optional Code mode, adapt Git configuration isolation and CLI discovery for Windows, test worktree retention, preview, terminal, publishing and signed chat.edit answers.

- [ ] Add desktop plugin review, digest checks, template drafts and phone command revocation with the shared plugins engine commands.

- [ ] Port the job scheduler, folder change notifications, project context, press-and-hold voice, workflow review and signed phone job challenges.

- [ ] Port signed starts, session-bound watch, prompt drafts, card answers, commands, archive search, usage and approved chat invitations. Mirror PhoneClient checks in companion_e2e.rs.

- [ ] Render helper summaries from chats usage. Port Council debate with per-round snapshots and judge failure handling.

- [ ] Connect route to the Solo selector and INetworkListManager. Filter offline seats and review delayed messages before sending.

- [ ] Wire editable hand-offs and per-model usage to chats handoff and chats usage. Keep raw provider events in memory.

- [ ] Port per-turn document editing with reparse-point protection, independent approvals, hash-checked restore and read-only default argument tests.

- [ ] Read the engine's chat revisions and per-branch pins before writing branched chats. Add chat search, project order and collapse, shared windows, branch editing and rewind.

- [ ] Port the shared palette to Ctrl+K, optional capture and Computer Use shortcuts with a reserved stop chord, file open and Focus.

- [ ] Port the question card and one-press Clean up and Tune of a draft (the Mac no longer has a prompt writer screen). Preserve answer_to and original on desktop round trips. Keep original notes out of phone responses and model prompts.

- [ ] Mac composer additions pending on Windows. Use the shared engine’s `skills list` and `skills prepare` with the chat’s folders, exact @ names and the owner’s Snippets.json. Keep the default launcher flags. Add phone command discovery and posting with the Android pass.

- [ ] Port the sliding Solo / Group / Council and Atlas view switches, drawn for each style (`SlideSwitch.swift`), and hide the AIs panel and its button in Solo, with Web Search, On Air and Copy Invite in the ⋯ menu.

1. **Engine on Windows**: toolchain, `cargo test`, clippy and fmt clean on Windows; paths, Git, files, cloud folders, Recycle Bin, hooks; named pipes for WavR, permissions and linked reads; MCP smoke tests; `verify-windows.ps1` (engine part); CI job. *You can try:* `editr-engine.exe mcp` in Claude Desktop and Claude Code on Windows.
2. **App shell and look**: Tauri app, themes (styles, appearances, accent, fonts, Mica), icons and `.ico`, window, place switch, sidebar, first run, vault open/create/move, Home, note editor, search, Review Queue, Conflicts, Timeline, Settings (General, Editor, Memory Folder, AI Changes, Search, Atlas, Connected AIs setup and access levels), tray panel, installer. *You can try:* daily use of memories with connected AIs. *Done and installed (3 Dec 2026).*
3. **Atlas**: Orbit with momentum and direction, Canopy, Clusters, Map, List, links, Contents outline, mini atlas. *Done and tried on test data (4 Dec 2026); Organize Branches and Suggest Sections wait for Phase 6.*
4. **Devices**: companion server with CNG keys, DNS-SD, pairing, every phone method that doesn't need chats or requests, Away from home, linking computers (see, Add, Replace, AIs reading both), `companion-e2e.ps1` and the link test. *You can try:* pairing your Android phone, and linking with your Mac. *Built and tested on test data (4 Dec 2026), and a real Android phone paired with it; linking with the Mac is next. `companion-e2e.ps1` and the link script are a Rust test for now.*
5. **AIs EditR runs**: AI runner, Chat (Group, Council, seats, models, effort, web search, on air, invites, saved chats), permission requests and Explain, Reorganize, DreamR, Ask connected AIs, and the phone methods for chats and requests. *You can try:* chats and councils with your AI apps, permission requests, Reorganize and DreamR. *Built and tested on test data with stand-in AI apps (4 Dec 2026); the real Claude Code, Codex and Antigravity are next. Dictation and the on-device model wait for Phase 6.*
6. **On-device intelligence and release**: Phi-4-mini (organizer, titles, branches, suggest sections, explain, chat member), Ollama beside LM Studio, search by meaning with a small ONNX model, Whisper dictation, organizer evaluation, installer polish, docs.
