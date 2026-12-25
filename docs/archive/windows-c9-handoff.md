> **Archived on 25 December 2026.** This describes a past state. For where Windows stands now, see [the parity checklist](../windows-parity.md).

# EditR for Windows | Engineering handoff through C9

**Snapshot dated 14 December 2026, Australia/Sydney.** Audience is the next AI or engineer working with the owner on this PC. Read sections 1–3 before editing. The last request was for this handoff. No new feature, commit, push, merge or installation is authorized by the document itself.

## 1. Read this before touching Git

**The owner has C9 installed. The Windows branch has commits through C4. The only working source for C5–C9 in this checkout is the local working tree.** The app package still says **0.5.7**. The number 0.6.5 refers to the Mac behavior being ported. The phase numbers are project milestones, not app versions.

| Purpose | Location | State at handoff |
|---|---|---|
| Windows implementation | `C:\Projects\EditR-codex` | `codex/windows-0.6.5`, HEAD `056c7cf5536f251824f00a110579ee5f9b46de37`. Local tracking ref `origin/codex/windows-0.6.5` at the same commit. 28 tracked modifications and 9 untracked source files before this document. |
| Original checkout | `C:\Projects\EditR` | `feature/windows` at `a4669d0`. This is a common default shell location. Switch to the implementation worktree first. |
| Mac design documentation | `C:\Users\karav\.codex\worktrees\mac-design-guides\EditR` | Separate local branch `codex/mac-design-guides` at `3e9df9f`. No upstream shown. |
| Installed program | `C:\Users\karav\AppData\Local\Programs\EditR\editr-app.exe` | C9, 16,980,992 bytes. Verified against release output including the expected NSIS marker adjustment. The running copy was also checked at that path. |
| Installed engine | `C:\Users\karav\AppData\Local\Programs\EditR\editr-engine.exe` | Hash matched the release engine after installation. |
| Reference repo | https://github.com/navithperera/EditR | Compare the Mac tag `v0.6.5` at `3d4d92a`. Do not merge the branches as a shortcut. |

### First five minutes

1. Open PowerShell in the Windows worktree. Run the following read-only checks.
2. Compare the output with section 12. A new file for this document is expected. Investigate differences since the snapshot before assuming anything is missing or belongs to you.
3. If an AI is on a different computer, give it the working source too. A fresh clone at C4 lacks all C5–C9 changes. The installed binary and this document cannot reconstruct them. A plain `git diff` leaves out the nine new files.
4. Preserve the working tree. Avoid reset, clean, checkout over changes, automatic formatting across the repo, blanket staging or copying the original checkout on top of this one. Before any future commit, inspect both the staged diff and the new files. Ask for commit approval and separately for push approval.
5. Read `docs/windows-parity.md` for measured outcomes, `docs/archive/windows-0.6.5-plan.md` for intended scope, `CHANGELOG.md` for user-facing changes, `CONTRIBUTING.md` for build rules and `git show v0.6.5:docs/computer-use-validation.md` for the reference validation plan. The original plan's “only this plan has changed” was true when it was written. Several of its goals remain open.

```powershell
Set-Location -LiteralPath 'C:\Projects\EditR-codex'
git worktree list
git status --short --branch --untracked-files=all
git log -7 --oneline --decorate
git diff --stat HEAD
git diff --check
git ls-files --others --exclude-standard
Get-PSDrive C
```

The owner's original brief on this PC was `C:\Users\karav\.codex\attachments\320d535a-fa7e-4b6b-aeb3-9f7e9b4510da\Pasted text.txt`. The subsequent chat authorized the individual implementation phases, early pushes and installs and finally the C9 installation. The owner chose to check C9 personally. Keep future actions within the latest request. The owner wants plain explanations and step-by-step directions, and cares about disk space and preserving existing design.

## 2. What the owner can use today

The biggest source of confusion was the difference between talking to an AI and letting an AI act on a window. **Go Live currently sends transcribed messages to a group chat. Computer Use currently runs a separately reviewed task against one eligible Notepad editor.** Joining a Live session does not start a computer turn. The phone's Control permission also does not grant arbitrary desktop access.

### First test without a paid AI or downloaded vision model

1. Open a single Notepad window with one blank, disposable tab. Close sensitive tabs, because a screenshot covers the entire window, including tab names.
2. In EditR press **Ctrl+,**. Under **AIs and devices** choose **Computer Use**, between Models and Voice. Another route is the laptop icon in the chat header titled **Computer Use for this chat**. It opens the same settings pane.
3. Press **Check Again**. Check Windows capture and UI Automation availability. If the button for starting a task stays disabled, check that exactly one eligible Notepad window is available. Leave background mode off for typing.
4. In **On-Device**, choose **Windows controls and text** for Find targets. If Local planner is present choose **Use my steps**. Enter `Type "Hello", then press Enter`.
5. Choose **Review Steps…**. Inspect the parsed actions and which window is being shared. Cancel here for a review-only check. With permission to run the disposable test, choose **Allow and Start** and review each prompt.
6. Use **Ctrl+Alt+Esc** to stop. Foreground user input can also end the turn. Afterward inspect the actual text. A changed screenshot alone cannot establish that the requested edit was correct.

### First task with an AI

1. Add an eligible Claude Code, Codex or Gemini seat to the current chat. Model availability depends on the provider and local configuration. Haiku can be the Claude seat if offered. No live GPT‑5.5 or Haiku inference was verified.
2. Open Computer Use, choose **Check Again**, scroll to **Work with a driver**, choose **Direct** and select the seat. Use **Test Stop Without an AI** before a real run.
3. Give a narrow instruction such as “Type a short greeting into the blank Notepad document.” Choose **Review Task…**. Read the disclosure. The selected driver can receive the whole approved window and normal charges may apply.
4. **Share and Start** begins the turn. Check the preview and action before approving. High-impact edits require fresh consent. Stop if anything unexpected happens. This handoff gives no permission to run a real paid session.
5. To try voice separately, open a Group chat, add a participant, choose **Go Live → Start Listening**. Settings → Voice controls playback. It starts silent. The app needs local speech recognition and microphone access for listening. Council does not expose this panel.

### Scope by mode

| Choice | Who plans and sees the task | Who receives window images | Actual scope |
|---|---|---|---|
| Preview | Local one-use request | Owner on this PC | Kingfisher sample or a single eligible Notepad window, no input |
| On-Device | Explicit steps or local draft reviewed first | Local processing | Validated Notepad steps |
| Direct | Current chat driver | Driver | Approved Notepad editor only |
| Hybrid | Planner receives task, reports and label checks | Local executor | Same target, screenshots stay on PC |
| Tandem | Planner delegates to a second AI | Selected cloud executor | Isolated worker per handoff, limited history |
| Crew | Planner assigns named workers | Cloud workers see the window when assigned | Sequential workers on one editor |
| Phone Control | Authorized paired phone can participate in a PC turn | Pending approval image only for Control with posting | Separate PC consent remains necessary |

Opening arbitrary apps, browser automation, full desktop control, independent multi-window workers and spoken approval are outside the shipped scope. Never tell the owner these have been tested or enabled.

## 3. Project decisions and working rules

1. Start from the Windows source at `415e8ad`. The original comparison used shared base `e7b3ec7` and the Mac release tag. Later Mac head `4af2473` already had changes outside the target. Use `git show v0.6.5:<path>` and focused diffs for comparison.
2. Port shared Rust changes one feature at a time. Preserve Windows named pipes, file handling, CLI behavior, existing Windows-only capabilities and other targets' conditional compilation. Keep the ordinary memory MCP surface separate from Computer Use.
3. Windows is Tauri 2 with Rust under `windows/src-tauri/src` and Svelte 5/TypeScript under `windows/src`. `rust/crates/editr-engine` is the shared engine. Rust must enforce every input restriction even when a caller bypasses Svelte.
4. Never use the owner's actual memories, real hooks, personal conversations or documents for validation. Set support, hooks and models directories before invoking the engine. Real AI usage, microphone recording, phone pairing and downloads were outside the automated fixture work. Use explicit authorization for live checks.
5. Make each future phase independently testable. Add Rust and Vitest coverage, run format, Clippy with warnings denied, Svelte checks and the full Windows script. Keep failures and the successful rerun. Update the changelog and parity checklist in the same change. Update CONTRIBUTING when setup or tests change.
6. Use the parity document's conventions. A checked row applies to the specific claim tested. Partial rows identify remaining gaps. `≠` means a platform difference, `+` a Windows addition. A successful build does not establish Mac feature parity.
7. The user requested Mac design references only. No styling change was requested as part of that documentation task. Separately, earlier R1/R2 implemented Windows styling and workspace changes.

## 4. Commit trail and early work

| Step | Windows commit | What it introduced |
|---|---|---|
| R1 | `5e02880` | Retro, Home layout and workspace continuity |
| R2 | `83c649d` | Per-style UI fonts, workspace navigation and review refinements |
| C1 | `95dc35d` | Restricted screenshot preview server |
| C2 | `abd782e` | Direct, approvals, input guard and Stop |
| C3 | `25383dd` | LM Studio inventory, model selection and memory checks |
| C4 | `056c7cf` | Local planning, locating and approved Notepad execution |
| C5–C9 | Local only | Delegation, Live chat, background checks, Crew and paired-phone access |

Use `git show --stat <commit>` to identify the files at each historical milestone. `git diff 415e8ad..056c7cf` shows the committed port. `git diff HEAD` covers tracked edits since C4. New files are listed separately in section 12.

### R1. Retro and Home

1. Added a Retro option alongside the existing styles, with Daylight and Midnight palettes, three-pixel corners, one-pixel rules, a pixel kingfisher, spectrum and bracketed counts.
2. Used Avenir Next where available, bundled Plus Jakarta Sans as fallback and JetBrains Mono for counts. Added activity treatments for waiting, writing and measured progress with reduced-motion and hidden-state handling.
3. Made Home List or Tiles a preference independent of style. Put Review Queue, Conflicts and Timeline before the collections. Consolidated memory operations in Organize. Preserve the open note when changing style.
4. Verified temporary-vault Daylight List, Midnight Tiles, Organize and returning to a one-column review. Live animation and additional DPI checks remain. Start with `windows/src/lib/retro.ts`, `retro.test.ts` and `windows/src/screens/Overview.svelte`.

### R2. Interface fonts and workspace

1. Added per-style family selection and Style default. DirectWrite enumerates installed families. TTF and OTF additions are private copies loaded by WebView2. Editor font and size remain independent. See `windows/src-tauri/src/fonts.rs` and `windows/src/lib/fonts.ts`.
2. Added Ctrl+1/2/3 for Home, Atlas and Chat. Details exposes links and history with the inspector closed. Review shows added and removed lines. Improved action wrapping, countdowns, chat alignment and progress announcements.
3. Added linked-computer load, empty, failure, retry and stale-response handling in `OtherComputer.svelte`. Checked a private Newsreader import with a monospaced editor, Retro navigation, note history and a proposed addition. Screen reader and second-computer checks remain open.

### Mac-only documentation side task

1. In the separate Mac worktree added `Design/CONSTITUTION.md`, `Design/BLOOM.md`, `Design/FOLIO.md` and `Design/NATIVE.md` from the owner's files. Native is Mac-specific.
2. Left existing `Design/RETRO.md` unchanged. Commit `3e9df9f` contains only the four documents. At handoff the branch was clean with no upstream shown. Do not copy the files into Windows or assume they are published.

## 5. C1–C4 | Committed implementation

Paths below use **shell** for `windows/src-tauri/src` and **UI** for `windows/src`. Use the symbol names to navigate because line numbers have changed since C4.

### C1. Preview a window with the separate computer server

1. The shared engine dispatches `editr-engine computer` separately from ordinary memory MCP. Inspect `rust/crates/editr-engine/src/main.rs` and `computer.rs`. Session mode filters the tool router. A preview has only `screenshot`. Ordinary MCP retains 14 tools.
2. In shell `computer.rs`, `computer_permissions` reports capability, `computer_preview` begins a request and `computer_stop` disarms it. Follow `session`, `request` and the turn handler through the same-user pipe. One-use UUIDs, bounded message sizes including JSON/base64 overhead, timeouts and cancellation prevent a preview from turning into an input session.
3. Shell `computer/capture.rs` uses Windows Graphics Capture on the selected window. Capture is not a desktop crop. Moving or resizing invalidates the selected geometry. Passing an image to a model is a separate consent decision.
4. UI `screens/settings/ComputerSettings.svelte` presents the sample or an eligible Notepad window and clears the preview on leaving. The owner clicked Allow Once during the early check. The Kingfisher sample showed 420 × 180 physical pixels, 280 × 120 logical pixels at 144 DPI. Clear removed the image and dimensions.
5. A generated overlapping black window did not change the sample JPEG. Tests also exercised stale requests, invalid frames, negative origins, size checks and MCP round trips. Physical multi-monitor coverage and real Notepad denials are still incomplete.

### C2. Direct driver, input guard, approval and stop

1. UI `screens/chat/ChatView.svelte` opens the Computer Use pane. `direct_info` reads the shown room and offers eligible configured command seats. `ai/tools.rs` prepares temporary CLI configuration. Claude Code, Codex and Gemini were exercised with stand-ins. A conflicting Antigravity registration must survive.
2. `direct_start` checks the main window, room, seat, target and active state. Shell `computer/direct.rs` owns the Direct state, active Run, Session, answer channel and StopKey. Follow `Session::route` into `execute` or the delegation handler. A preview and a driver use different tool lists.
3. Direct advertises `open_app`, `list_apps`, `screenshot`, `click`, `type_text`, `key`, `drag` and `scroll`. Open activates the already-approved Notepad window. Names in the tool list do not grant unrestricted access. Shell `computer/guard.rs` parses actions, bounds keys and coordinates and checks the target, foreground, editor and eligible UI Automation control.
4. A fresh screenshot supplies the coordinate frame. An action consumes that frame. `guard::perform` first checks the candidate, then the UI asks for approval. The code checks the target and controls again before SendInput. Preserve both checks when refactoring. Reject changed geometry or focus and never silently redirect.
5. UI `DirectBubble.svelte` displays the request and location. A grant is associated with the room, target and permission scope. Text, deletion, undo/redo, Enter, drag and non-left clicks require another confirmation. C9 hardened the desktop and phone answer path so a confirmation cannot be escalated to Allow for Chat. Paste, submission, payment, terminals and other applications are not exposed.
6. Ctrl+Alt+Esc is registered exclusively. Failure to register prevents the run. The last-input clock helps detect takeover. The synthetic input suppression flag is distinct from a phone pause. Shell `computer/trail.rs` bounds `ComputerUse.log` to 256 KiB and writes fixed event metadata, not images or task text. Settings can reveal the file.
7. Direct Lab verified the chat shortcut, changing stand-in drivers, hiding EditR, showing the stop window and returning via Ctrl+Alt+Esc with log entries. Automated cases included 500 cancelled approvals, stale IDs, 1,000 malformed-coordinate rounds and stop registration/release. No paid live driver or real document editing was established.

### C3. LM Studio, model choices and memory

1. Inspect shell `ai/studio.rs` and `ai/lmstudio.rs`, UI `lib/studio.svelte.ts`, `lib/models.ts`, `screens/settings/ModelsSettings.svelte` and `ModelEffort.svelte`. Settings → Models lists local models and loaded instances, controls loading/unloading, startup selection and Fast/Medium configuration. Driver effort has separate per-model preferences.
2. The local server uses port 1234. Inventory and unload distinguish instance IDs. Default startup selection is None. Prevent overlapping cold loads and automatic Medium substitution. The checks use the smaller of available physical memory and commit headroom. The documented cold-load estimate is max(file size, 3 GiB) plus 2 GiB. There is a 1 GiB floor. Refuse oversized Direct frames under pressure to keep coordinates accurate.
3. Fast and Medium selection accounts for 0.8B, 4B, quantization, vision capability, legacy preferences and model-specific effort. Windows uses GGUF through LM Studio. Model removal has narrow eligibility rules including confirmation, unloaded state and one verified file. Do not delete projector files, split models, directories or links to recover build space.
4. Models Lab used a temporary server. Startup None, Skip for Now, a rejected second load, Fast unloading and the cold-load warning at 3.7 GiB were checked. The earlier machine inspection found no Holo Fast among the eight GGUF files inspected in the default location and the server was offline. That is a historical observation, not a complete current inventory.
5. No Holo download, inference benchmark, actual hardware-pressure run or real model removal was performed. Never cite the OCR numbers as Holo accuracy.

### C4. On-Device plans and targeting

1. UI `lib/plan.ts` describes the review steps. Rust `computer/steps.rs` parses numbered or chained actions, quoted punctuation, waits and completion conditions. See `Plan::read`, `validate` and `local_plan`. Reject unsupported commands before input, including unsafe shortcuts and ambiguous instructions.
2. `computer/locate.rs` combines eligible controls, Windows OCR and an optional vision finder. Inspect `point`, `snap`, `unique`, `controls`, `ocr` and `find`. Verify coordinate normalization, the Fast correction, scale and uniqueness before snapping. Ambiguous targets must produce no click.
3. `local_start` and `Session::local` run reviewed actions under the same target guard and confirmation logic as Direct. Comparing frames is a signal of change, not a semantic success check. Arbitrary navigation, close/quit and clipboard access remain outside the implementation.
4. `seeded_ocr` used seed 6513, 56 generated nine-button images, light and dark appearances, Segoe UI, Arial and Calibri, 96–192 DPI. **486/500 inside target (97.2%), 14 misses, zero wrong controls, median 15 ms and p95 31 ms per image.** Offscreen recognition only. Model and full input accuracy remain unmeasured.
5. C4 was committed, pushed and installed. The remote commit was checked at the time. Later C9 replaced that installation. An interrupted live run led the owner to defer the remaining checks until after C9.

## 6. C5–C9 | Installed from local, uncommitted source

These changes overlap, especially in `computer/direct.rs`, `ComputerSettings.svelte` and `lib.rs`. There are no individual Git checkpoints for these five phases. Treat the following as a logical map, not a series of recoverable diffs.

### C5. Hybrid, Tandem and pace

1. UI `lib/delegation.ts` builds the mode-specific payload and sharing disclosure. `ComputerSettings.svelte` gathers the driver, worker, model, pace and consent. Rust `computer/direct/delegate.rs` defines Delegation, resolves workers and handles planner requests. The engine's `routes` must match the shell allowlist.
2. The planner sees `open_app`, `list_apps`, `usr_do` and `usr_look`. It has no raw input or screenshot tools. Hybrid runs delegated steps on the PC and reports outcomes and label presence. Tandem creates a distinct short-lived cloud executor pipe, gives that executor delegated instructions and screenshots, and returns reports to the planner. Limit carried history to the current turn.
3. Local Phi or LM Studio drafting produces a structured proposal for review. Look at `draft_steps` and `validate_draft`. A model response is untrusted text until validated. It cannot directly invoke an input tool.
4. The five pace levels map to the following limits in `Pace::level`. These values apply to delegated work. Review the Rust default separately for Direct.

| Pace | Batch | Limit | Seconds | Settle ms |
|---|---:|---:|---:|---:|
| Careful | 1 | 6 | 45 | 500 |
| Steady | 3 | 12 | 75 | 400 |
| Balanced | 8 | 25 | 120 | 300 |
| Quick | 20 | 40 | 200 | 220 |
| Fast | 50 | 60 | 300 | 150 |

5. Tests covered planner boundaries, pacing, malformed local drafts and isolated driver calls. A Gemini stand-in made an additional MCP list call. The test needed to distinguish that call from the driver invocation. See the failure history in section 8. Live provider handoffs remain unverified.

### C6. Voice in group chat

1. UI `screens/Overview.svelte` and `screens/chat/ChatView.svelte` expose Go Live. `lib/chats.svelte.ts` carries the intent. `components/chat/LiveChat.svelte` binds the panel to the shown room. The user starts muted and must press Start Listening. Require a current visible group, members and an idle turn.
2. Each listen attempt has a fresh target ID. Shell `dictation.rs` uses local Whisper with a silence boundary of roughly 1.1 seconds after speech. Validate the target, room and participant list before using a transcript. Hiding the window, changing the audience or opening Settings can mute the session.
3. `lib/voice.ts` recognizes “stop” and “end live” as ending **voice chat**, and “pause” or “mute” as muting it. These commands are not the computer emergency stop. Other speech posts through `chat_action` with `action = say` and `spoken = true`. See `ai/app.rs`, `ai/room.rs` and `components/chat/Bubble.svelte`. Older posts default to unspoken.
4. Wait for replies and avoid listening during playback. Excerpts are bounded to 320 characters with filtering. The panel uses installed WebView voices marked localService, with speed bounded between 0.6 and 1.6. No selected voice means silent playback. Preferences and the new pane are in `lib/prefs.svelte.ts`, `screens/Settings.svelte` and `screens/settings/VoiceSettings.svelte`. The composer can grow to 20 lines.
5. Tests cover silence, stale targets, old and spoken posts, warnings and reply excerpts. The full saved-chat metadata migration envisioned for engine `chats.rs` did not land in this change. Verify reopening, microphone, playback and real interruptions separately. There is no continuous computer-driving voice session.

### C7. Background work

1. UI options **Work in the background** and **Borrow the screen for foreground steps** are on the On-Device form. Inspect `lib/plan.ts`, `plan.test.ts` and shell `computer/direct/background.rs`.
2. Classify the entire plan before the first action. Background support is limited to waiting, checking labels and vertical UI Automation scrolling in the approved editor. Recheck target validity, control eligibility and foreground ownership. Stop if the scroll cannot be safely performed.
3. A foreground action requires explicit borrowing before starting. The choice resets after use. Never fall through to foreground SendInput following a failed background attempt. On uninterrupted foreground success the code attempts pointer restoration and returns to EditR.
4. The plan classification and refusal behavior have test coverage. Two-window focus preservation, real background scrolling and background editing have not been demonstrated.

### C8. Crew

1. Configure one to six uniquely named workers with individual effort choices. UI validation trims names, checks duplicates and restricts allowed characters and UTF-8 size. Worker choices include local, Claude Haiku, Claude Sonnet, Codex and Gemini. Rust `fit` and `resolve` apply validation and memory checks. The initial estimate reserves 1 GiB plus 128 MiB per worker before model-specific checks.
2. The Crew planner gets `crew_start`, `crew_wait`, `list_apps` and `usr_look`. In `delegate.rs`, `crew_start` selects a worker, updates its visible marker, awaits execution, restores the driver label and returns a report ID. `crew_wait` consumes that ID exactly once. Six pending reports are allowed.
3. Workers run serially against the same approved editor. Each cloud worker can see the approved screenshot. Failures stop the session. There is no parallel multi-app scheduler, partial recovery or Crew voice steering.
4. Tests cover memory, worker names, limits and tool boundaries. The initial Windows compiler crash and successful single-job recovery are documented below.

### C9. Paired-phone protocol

1. UI `screens/settings/DevicesSettings.svelte` adds Computer Use to each phone. `lib/bridge.ts` invokes `companion_computer`. `lib/computer.ts` normalizes displayed access. Shell `lib.rs` restricts changes to the main window. `companion/devices.rs` defaults older records to off. A linked computer cannot acquire phone controls.
2. `companion/mod.rs` updates device settings and broadcasts changes. Reducing posting access clears Control. Restoring posting alone does not restore Control. Follow and stop is spelled **watch** on the wire. On the Mac tag, see `macos/EditR/Views/Phones.swift` and `macos/EditR/App/Companion.swift`. Compare Android `AppModel.kt` and `data/Models.kt` under `android/app/src/main/java/com/editr/android`.
3. `companion/phone.rs` checks the current session, paired ID and TLS fingerprint against the current device record under the state lock. Match only allowed methods. `ai/phone.rs` implements Bridge. Shell `computer/direct.rs` owns the active state, hold, pending selection and answer. The device's public answer key is separate from the TLS identity.

| Device setting | Methods | Data and restrictions |
|---|---|---|
| Off or unknown | None of the computer methods | Default for new and old records |
| Follow and stop (`watch`) | `computer.state`, `computer.stop` | Generic progress and stop, no screenshot or typed step content |
| Control (`control`) with chat `post` | Above plus `computer.mode`, `computer.pause`, `computer.resume`, `computer.say`, `computer.answer` | Current action and pending approval picture, subject to live state and answer verification |

4. `computer.state` and the `computer` event expose access, busy, acting, paused, steps and active state. Control can receive an approval containing id, title, step, message, picture and once. The shell checks a lightweight state stamp around every 300 ms and broadcasts when changed. Per-device filtering is essential. Do not send the full internal view to a watch device.
5. `computer.answer` requires a current request ID, either `once`, `chat` or `deny`, and a base64 DER ECDSA P-256/SHA-256 signature over the exact UTF-8 bytes of `editr-computer|<id>|<answer>`. Use the paired answer key. Reject missing, altered, stale, reused and disallowed responses. `Run::decide` checks the visible approval and consumes a single sender. The desktop and phone share this decision path. A one-time confirmation cannot be broadened to a chat grant.
6. `computer.pause` sets the separate `hold` flag. `checkpoint` checks for cancellation while waiting between actions. `Run::paused` has a different internal purpose around approvals and synthesized input. Keep the emergency stop active. A hold is not a guarantee of mid-action interruption.
7. `computer.mode` accepts direct, hybrid, tandem, crew or off for the current group while idle. It queues a choice for `direct_info` on the PC. Choosing off clears the phone selection. This does not start a task or replace PC review. `computer.say` posts typed or spoken text to the shown live group via `say_as` and stops the current turn so revised instructions require fresh review. It does not edit a running plan in place.
8. `windows/src-tauri/tests/companion_e2e.rs` uses a simulated phone, a real test signing key and a stand-in bridge. Unit tests separately cover the real Direct approval state. Check grant/downgrade, watch redaction, signature mutation, stale IDs, replay, settings events and pairing/revocation paths. The UI permission helper has Vitest coverage. Windows identification in discovery/QR/pairing/hello predated this phase. No Android client code was shipped here. Biometrics, notifications, speech capture, playback and real device behavior remain unverified.

## 7. Debugging map

| Symptom | Inspect first | Next check |
|---|---|---|
| Cannot see Computer Use | Running executable path and hash, UI `screens/Settings.svelte` | Scroll AIs and devices, use the chat laptop shortcut. Devices is for phone permissions. |
| No driver | `direct_info` and the shown room's command members | Check Connected AIs and the installed command type. A local finder is not a command seat. |
| Review disabled | `ComputerSettings.svelte` button conditions | Capture availability, UI Automation, one eligible target, nonempty task, driver, active run, finder and Crew validation |
| No local model | `ai/studio.rs` and Models refresh | Distinguish unavailable server, missing GGUF, not loaded, unsupported vision model and low memory. Use Windows controls and text for a simple local test. |
| Stopped after approval | `Run::ready`, `guard::perform`, `capture.rs` | Focus change, moved window, user input, expired frame, room change, permission level or hotkey conflict |
| Phone cannot answer | `Device::access`, `Inner::computer`, `Run::decide` | Recheck chat posting, current pair, current approval ID, answer choice and signed bytes. Never bypass the signature. |
| Live has no sound | `LiveChat.svelte`, `lib/voice.ts`, `dictation.rs` | Separate microphone, transcription, transcript delivery and playback. Verify an installed local voice and selected voice URI. |
| Live speech becomes a chat post | `LiveChat.svelte` → `chat_action` → `say_as` | Expected today. Computer Use has no Live routing path. |
| Build says modules are missing | Section 12 and `git status -uall` | Confirm both new Rust module files and seven frontend files made it to the checkout. |

## 8. Verification evidence and failures

Local logs are rebuildable files outside Git under `rust/target/cN-verification/`. Read `full.log` except **C5 uses `final.log`** for the successful rerun. Numbers are summed successful Rust test results in each final log and the Vitest totals. Each phase repeats earlier tests, so do not add the rows together.

| Phase | Rust passed | Vitest passed | Final Windows script |
|---|---:|---:|---|
| C1 | 192 | 65 | Passed |
| C2 | 202 | 67 | Passed |
| C3 | 205 | 72 | Passed |
| C4 | 210 | 73 | Passed |
| C5 | 213 | 75 | Passed on rerun |
| C6 | 215 | 78 | Passed |
| C7 | 216 | 79 | Passed |
| C8 | 217 | 80 | Passed on rerun |
| C9 | 218 | 81 | Passed, release executable built |

- C9 completed **218 Rust tests, 81 Vitest tests in 18 files and 4 Python checks**. One Rust test, `dictation::tests::heard_speech_is_read`, was ignored because it needs an audio fixture. Svelte reported zero errors and zero warnings. Clippy ran with warnings denied. MCP smoke covered initialize, 14 tools, review, live vault switching and JSON-only stdout. Atlas warm dashboard plus graph measured 89 ms median over five runs on 1,000 fixture notes. This is not a Computer Use latency measurement.
- C5 initial failure in `ai::tools::isolated_direct_turns` was `assertion failed: direct["args"].to_string().contains("editr_computer")`. The Gemini registration/list sequence produced an extra invocation. The check was corrected to distinguish separate calls. The final suite retained the driver assertion. Do not cite the failed full.log as the final run.
- C8 initially failed compiling the app test executable with `0xc0000409, STATUS_STACK_BUFFER_OVERRUN` and exit code 101. The full run passed after limiting Cargo to one job. No root cause was proven. Keep this distinction if investigating another crash.
- Tauri emitted its existing advisory about `com.editr.app` ending in `.app`, relevant to macOS bundling. The Windows release succeeded. The identifier and package version were not changed.
- Early UI checks covered R1, R2, C1, C2 and a C3 fixture. C4–C9 did not receive a completed combined interactive pass. The isolated Parity Lab dev app launched. Physical Escape stopped the Computer Use tool before the final walkthrough. The owner then asked for installation and said they would check it. Do not report a successful voice or end-to-end desktop demonstration.
- Historical disk cleanup reclaimed 2.93 GiB from obsolete pre-C4 compiler artifacts and test executables, taking free space from 1.43 to 4.35 GiB at that point. Source, active outputs, logs and installers were retained. Check current space again. Cleanup is not part of this handoff.

## 9. Reproduce validation in isolation

These commands are a recipe for future authorized work. No tests need to run merely to read this document. Use a fresh PowerShell session on an unlocked Windows test desktop. Close the **test** dev server before the full script because npm ci replaces node_modules. Do not close the owner's installed app without checking for unsaved work. Verify prerequisites in CONTRIBUTING, including Rust MSVC, Visual Studio C++ tools, CMake, Node/npm, Python, WebView2 and the Windows SDK.

### A. Create fresh directories before any engine call

```powershell
Set-Location -LiteralPath 'C:\Projects\EditR-codex'
$ErrorActionPreference = 'Stop'
Get-PSDrive C
$base = Join-Path $env:TEMP ('editr-lab-' + [guid]::NewGuid().ToString())
$env:EDITR_SUPPORT_DIR = Join-Path $base 'support'
$env:EDITR_HOOKS_HOME = Join-Path $base 'home'
$env:EDITR_MODELS_DIR = Join-Path $base 'models'
$fake = Join-Path $base 'fake'
New-Item -ItemType Directory -Force -Path $fake,$env:EDITR_SUPPORT_DIR,$env:EDITR_HOOKS_HOME,$env:EDITR_MODELS_DIR | Out-Null
$env:CARGO_BUILD_JOBS = '1'
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_INCREMENTAL = '0'
$cmake = 'C:\Program Files\Microsoft Visual Studio\2022\Community\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
if (Test-Path -LiteralPath $cmake) {
    $env:CMAKE = $cmake
    $env:PATH = "$(Split-Path $cmake);$env:PATH"
}
```

The support directory alone does not isolate model storage or hooks. Never point the temporary profile at the owner's vault. If the machine has changed, verify paths before running anything.

### B. Build the opt-in test binaries and run focused checks

```powershell
cargo build --manifest-path rust\Cargo.toml --locked -p editr-engine --bin editr-engine
if ($LASTEXITCODE) { throw 'Test engine build failed' }
$env:EDITR_PREVIEW_TEST_ENGINE = (Resolve-Path rust\target\debug\editr-engine.exe).Path
cargo build --manifest-path windows\src-tauri\Cargo.toml --locked --example fake_ai
if ($LASTEXITCODE) { throw 'AI fixture build failed' }
$env:EDITR_TEST_DIRECT_FAKE = (Resolve-Path windows\src-tauri\target\debug\examples\fake_ai.exe).Path
cargo test --manifest-path windows\src-tauri\Cargo.toml --locked --lib computer:: -- --test-threads=1
if ($LASTEXITCODE) { throw 'Computer tests failed' }
cargo test --manifest-path windows\src-tauri\Cargo.toml --locked --lib isolated_direct_turns
if ($LASTEXITCODE) { throw 'Driver isolation tests failed' }
cargo test --manifest-path windows\src-tauri\Cargo.toml --locked --test companion_e2e
if ($LASTEXITCODE) { throw 'Simulated phone tests failed' }
```

The opt-in environment variables matter. Without them some interactive paths can return without exercising the sample window or fake driver. These checks may briefly register Ctrl+Alt+Esc. Run them serially with no active Computer Use turn.

### C. Run the full gate and keep a new log

```powershell
$log = Join-Path $base 'verification.log'
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\verify-windows.ps1 2>&1 |
    Tee-Object -FilePath $log
if ($LASTEXITCODE) { throw "Verification failed. See $log" }
Get-Content -LiteralPath $log -Tail 8
git diff --check
git status --short --untracked-files=all
```

The script builds and tests the engine, runs format, Clippy, Python and smoke checks, installs app dependencies, checks Svelte, runs Vitest and app Rust checks, builds Tauri with `--no-bundle` and compares the shipped engine with the tested engine. Expect the final line `Verified the app on Windows`. This does not install anything. Keep failed logs separately so a retry does not erase evidence.

### D. Start a throwaway dev app when a live check is authorized

Continue in the isolated session after the gate. Verify all three executables resolve to the local fixture before launching. The following setup is for testing the app only. Do not use the altered PATH for unrelated work.

```powershell
$env:PATH = "$fake;$env:PATH"
foreach ($name in 'claude.exe','codex.exe','agy.exe') {
    $dest = Join-Path $fake $name
    Copy-Item -LiteralPath $env:EDITR_TEST_DIRECT_FAKE -Destination $dest
    if ((Get-Command $name).Source -ne $dest) { throw 'Wrong AI executable' }
    if ((Get-FileHash $dest).Hash -ne (Get-FileHash $env:EDITR_TEST_DIRECT_FAKE).Hash) { throw 'Wrong fixture' }
}
$lab = Join-Path $base 'Lab'
& $env:EDITR_PREVIEW_TEST_ENGINE vault init --path $lab --name 'Parity Lab' --json
if ($LASTEXITCODE -or !(Test-Path "$env:EDITR_SUPPORT_DIR\config.json")) { throw 'Lab was not initialized' }
$env:EDITR_ENGINE = (Resolve-Path rust\target\release\editr-engine.exe).Path
Set-Location windows
npm.cmd run tauri dev
```

Confirm the temporary lab's name before interacting. Stop if the owner's workspace appears. Avoid screenshots of other windows, personal chats, phone pairing, cloud model calls, real speech and model downloads without explicit scope. Honor an Escape interruption immediately. Close only the temporary window on normal completion. Start a fresh shell for any packaging step.

## 10. Installation record and how to identify the correct copy

1. The C9 Windows script ended with a successful optimized app build. The Tauri app reports package version 0.5.7. C9 is the local development milestone.
2. From `C:\Projects\EditR-codex\windows` the packaging command was `npm.cmd run tauri -- bundle --bundles nsis`. It produced `src-tauri\target\release\bundle\nsis\EditR_0.5.7_x64-setup.exe`, approximately 6.92 MiB. A future build may overwrite that same filename.
3. The temporary dev window was closed. The updater used `/S` and `/UPDATE` with the existing install directory as the final `/D=` argument. The owner expressly authorized that install. There is no outstanding install request. Do not run the installer again merely to verify it.
4. The helper hash matched. For the main program the only byte difference was the three-byte marker `UNK` in the release binary becoming `NSS` in the installed binary at zero-based offset 12,995,451. After allowing only this marker, the entire byte arrays were equal. An unrelated mismatch is not acceptable. Recalculate offsets on any future build.
5. The owner later asked if the wrong app was running. The process path and executable were rechecked. The current path was the installed copy, and Settings contained Computer Use between Models and Voice.

### Read-only verification on this PC

```powershell
Set-Location -LiteralPath 'C:\Projects\EditR-codex'
$install = 'C:\Users\karav\AppData\Local\Programs\EditR'
$release = 'C:\Projects\EditR-codex\windows\src-tauri\target\release'
Get-Process editr-app -ErrorAction SilentlyContinue | Select-Object Path,StartTime
Get-FileHash "$install\editr-app.exe","$install\editr-engine.exe","$release\editr-app.exe","$release\editr-engine.exe" |
    Format-List Path,Hash
```

Sandboxed processes can see a redirected LOCALAPPDATA or an incomplete process list. Verify the explicit path before concluding the install is missing. The following SHA-256 values were re-read while preparing this handoff. They identify this exact build only.

| Artifact | SHA-256 |
|---|---|
| Installed app | `DCF44A8039B83D16B48EEC401B6AFE745C1FDB69F2400CE2ABE82D08C7B39989` |
| Release app | `03F15BEE9B84C9CDEE818606843CEDDF52A99FDE65939FA1D3D9E9E55A4DCCEE` |
| Both engines | `F244EF1475260598E5B3E036ECEE41EA9E19E2BE48A34D0458D3B15549166512` |

## 11. Remaining work and the owner's most recent questions

### User intent

The owner wants to speak naturally in Go Live and have EditR perform computer tasks. They asked about Haiku and “5.5”. The earlier exchange did not establish a unique provider/model ID or a specific assignment of conversational model, planner and executor. Do not invent a model called “Haiku 5.5”. Resolve available seats from the provider configuration. The examples discussed included GPT‑5.5 for conversation and Claude Haiku for computer work. These were examples, not saved defaults.

The owner also had difficulty finding the entry point. The laptop shortcut currently opens Settings. A programmatic transition to Settings will mute the existing Live panel. Merely adding another shortcut will not solve the integration problem. A voice command that currently ends Live also does not stop a separate Direct turn. Preserve the global emergency shortcut.

### Suggested future sequence, pending user direction

These are proposals from the conversation. None of C10–C13 was implemented or approved as a development task. The owner asked to preserve the existing visual design. Reuse the existing components and styles.

1. **C10 — route a reviewed Live task to Computer Use.** Start with a narrow explicit switch in Group Live. Keep the conversational participant, driver and executor choices separate. Show the actual current room, target, recipients of images and selected provider/model. Reuse the form and validation from ComputerSettings in a shared component. Keep the existing Direct and local Rust checks. If a saved seat is unavailable, ask the user to choose again. Never silently change to a paid provider. A transcript should create an editable proposal, never grant input. Test stale rooms, missing providers, duplicate transcripts, cancellation and disclosure changes.
2. **C11 — interruption and steering.** Define a single source of truth for listening, speaking, reviewing, running, held, cancelled and restored states. Tie each intent to a room ID and run ID. Keep the physical stop independent of speech recognition. Prevent playback echoes from issuing commands. Stop and review replacement instructions before execution. Test lost focus, device disconnect, stale callback, hotkey collision and a user taking over while input is pending.
3. **C12 — spoken progress and review prompts.** Prefer brief, non-sensitive status summaries. Keep screenshots, typed text and secrets out of narration and logs. An audible prompt can request the owner's attention. Preserve explicit desktop approval and authenticated phone decisions. Do not treat an overheard “yes” as permission.
4. **C13 — floating controls and handback.** Reuse the existing bubble and Stop controls. Review the main-window hide/restore behavior alongside Live's visibility handler. Test moving between monitors, scaling, tray modes, explicit quit and a pending approval. Avoid approval or control windows obscuring the target.
5. **Separate desktop expansion.** The Notepad restriction is a real Rust boundary. Extending to browsers or other apps requires an application-specific target policy, capture disclosure, fresh validation before each input and negative tests. An expanded tool list alone would be unsafe. Keep this separate from voice integration.

### Validation still owed before claiming parity

- Repeat the local review with a blank disposable document. Check Allow Once, Deny, a stale prompt, moving the window, changing focus and stopping mid-turn. Exercise tray on/off, explicit quit, window restoration and no input after cancellation.
- With fixtures, compare the actual images and reports reaching Hybrid, Tandem and Crew. Verify worker identity on the approval bubble, invalid names, report replay, rolling history limits and failed-worker cancellation. Test two-window background focus preservation without typing into a second app.
- If the user authorizes real audio, test permission denial, long silence, ambient noise, muted start, playback feedback, room changes, speaker selection and reopening saved spoken messages. Record whether the ignored fixture test now runs.
- For a real phone test use a designated test device and disposable room. Verify off, watch, control, downgrade, re-pair, revocation while pending and signature replay. Review permission persistence on save failures, monitor lock ordering when posting, and stale pending mode choices after a device change. These are review items, not confirmed bugs.
- For Holo, capture reproducible labeled fixtures with at least 90 matched targets per model and no automatic fallback. Compare UIA, OCR, raw Fast, corrected Fast, snap, Medium and the full pipeline. Separate misses, wrong controls, retries, horizontal error and latency. Record hardware, context, DPI and seed. Do not compare synthetic OCR scores directly with Mac model scores.
- The original plan calls for benign one-hour and two-hour soak runs, memory and latency tracking, stable process identity and checking Windows events after failures. These remain outstanding. Unexpected exits or input after cancellation should block wider release.
- Later planned P1–P5 work remains outside this handoff's implementation scope. P1 concerns Atlas, search and wording. P2 covers safe Markdown and message sizes. P3 covers saved-chat continuity. P4 covers attachments and scoped file access. P5 covers folder references and read-only access. Re-read the plan for detailed compatibility and security requirements. Some UI pieces already exist. Audit the gaps first.

## 12. Source inventory for the next AI

The following tables were generated from `git status --porcelain=v1 --untracked-files=all` in the implementation worktree before writing this file. They cover all 37 local source and documentation changes on top of C4. SHA-256 is over the exact working file bytes. A line-ending conversion can change the hash. Compare content before overwriting anything. The handoff itself is additional and deliberately excluded from its own inventory.

### New files required for C5–C9

| File | SHA-256 |
|---|---|
| `windows/src-tauri/src/computer/direct/background.rs` | `49fa622988f1363c3387a59fd6d84249e46ff3c1f28e2c3b8338e810edbcd98a` |
| `windows/src-tauri/src/computer/direct/delegate.rs` | `13831972e0c1573a133ce68f9ab76a188bbfe37b63589f8154ef58f6a0595488` |
| `windows/src/components/chat/LiveChat.svelte` | `bc26f3b00d4cd9a7e2189918d020601a35fbb7d02b219b4db862b43b8f4bb39c` |
| `windows/src/lib/delegation.test.ts` | `79e1a485d814f76d132fd30927cabc296475b514aaebe62524b5a49c8e262980` |
| `windows/src/lib/delegation.ts` | `9378590173fefeee59cb17a18ed11acfc8226046e3421be9ab89561ce3e4f8e4` |
| `windows/src/lib/phoneAccess.test.ts` | `5b3cdfe948569ef4157e98a5b1a66a1b569d733e791f4d687d6a9a07dd8dc2b8` |
| `windows/src/lib/voice.test.ts` | `5d34a999cdb8f9915a9aa3938753eb7a383cc662ef883b47d5edb512988fcaba` |
| `windows/src/lib/voice.ts` | `48745c0790a1b64d5df92c8a3e1dd31d9253a09c397374a181fc017129288b78` |
| `windows/src/screens/settings/VoiceSettings.svelte` | `fe56baf4f1335e5fa5cef39d01ca527c6d5b6a7bc81dd0ce81f5f07a80561e5d` |

### Modified tracked files

| File | SHA-256 |
|---|---|
| `CHANGELOG.md` | `a9d31a33d7928280bdffa804eef6503f2fb1b8202a6051cf63828f8aebfd85d2` |
| `docs/windows-parity.md` | `1fce63920cf3f960e584e44dacaf93025111b8d25768b8a9fc0cbfe5f17c9aa5` |
| `rust/crates/editr-engine/src/computer.rs` | `daf33dd5a0882bdd64ec2075c611a1e862af61c0c7fbbb8a61516a715b8b003b` |
| `windows/src-tauri/src/ai/app.rs` | `046180ca41ae7f676a917393be5fba7e4e3551ac4d0dc39f70d041cabdd97243` |
| `windows/src-tauri/src/ai/phone.rs` | `b1a6b84e59ba371cd4d6453632902a0239ee7babbee39f1095797d34b25f97fd` |
| `windows/src-tauri/src/ai/room.rs` | `2d3b5a2751d0eee22018564621bd64d5e82464b7ea5c0324ca371d3238c70164` |
| `windows/src-tauri/src/ai/studio.rs` | `2ac410cc0af77877964bd723d061ef4871c57876d273e6208eb2db15954d5e61` |
| `windows/src-tauri/src/ai/tools.rs` | `417e14625ec8bbc396dc32371020c65fe6ffa2c360f2d41a0c8b1092235948f8` |
| `windows/src-tauri/src/companion/devices.rs` | `f0778de66cc672863b89292a892b52964b7ac50596dcf94d65f34e5225406973` |
| `windows/src-tauri/src/companion/mod.rs` | `b015f2e2f597d9a13e71eee579628d11dbfc6c317cbd48dea575ef19519cde10` |
| `windows/src-tauri/src/companion/phone.rs` | `11674f0383249380c16e3303ee0e0fb11de3bb04a7b7d1714ddbc10a90a47720` |
| `windows/src-tauri/src/computer/direct.rs` | `e1a9c9bcfaf9515a192542d3e8d1da823e4e03fbd0d9b41d1998312d29256949` |
| `windows/src-tauri/src/dictation.rs` | `5a61439647a1f9c463116983bffbda9e735bdd8d5dfb2bf4b7824191f91297ff` |
| `windows/src-tauri/src/lib.rs` | `9a09149d1a0e11948b42f56ec1be05e1211f0c1fa2539f1226d447d15c2041b0` |
| `windows/src-tauri/tests/companion_e2e.rs` | `5a6f3249db8337a1717e15925be9b52c07ff5d7e603d6a23599f42c2d09a4a9e` |
| `windows/src/DirectBubble.svelte` | `63de31b8e6f815af5ee01238fb0d01e4e382f51c5452f20681681303c688b734` |
| `windows/src/components/chat/Bubble.svelte` | `90d03ad4cc2a14b8b246ac4ece20d7e119fadca0926d81b667c6de594bd8a8bc` |
| `windows/src/lib/bridge.ts` | `d3ade00c3901abf3476ebc7b17fb6ecc1c7c42950172900667e7417486f98f22` |
| `windows/src/lib/chats.svelte.ts` | `d97b2f91e516da0de8e82c9f2fb0093506c8c0043b76e66bf6571eb74a20a25e` |
| `windows/src/lib/computer.ts` | `a1e777a7bb67f65f7d06b1e63ac084592c896ce0c2f664717f38fdd89c39c145` |
| `windows/src/lib/plan.test.ts` | `9fd338add8f31a136747c9cf229051e0e832c471c9431f2abe82e3f25d5b09d0` |
| `windows/src/lib/plan.ts` | `f65f9927749957ec28e24abce943f53116434bf2069369247c3331f0a474f6d0` |
| `windows/src/lib/prefs.svelte.ts` | `55f69952055b30d186d49de1300da819f5fa716fdbc997898137d88d2cf4c011` |
| `windows/src/screens/Overview.svelte` | `246eca8d497d6d998e225f55833e3144663f00bf187483ddefec5c0ad5e9573d` |
| `windows/src/screens/Settings.svelte` | `172314bd8e17481b8abc0ef4b4d0cd986722aaed6b8797cac6cbe900815ffd55` |
| `windows/src/screens/chat/ChatView.svelte` | `c8f175c903e48c478539be75b43389724f21348c54149b5dfd27f268eb9b1f08` |
| `windows/src/screens/settings/ComputerSettings.svelte` | `4f8518353095bf45586ad2fa73f0692884e09f57fd1308301afd9988b8a1b50d` |
| `windows/src/screens/settings/DevicesSettings.svelte` | `bce1f508437baeaef96c6060ee695cc7b43cdcad75eef18806a36d631cd724f2` |

## 13. Resume checklist

1. Confirm the correct worktree, C4 base and all local files above.
2. Ask what the owner observed in C9 if the next request depends on their test. Do not presume a Live integration was implemented.
3. If asked to preserve or publish the changes, review every file, confirm the desired commit scope, and obtain separate push authorization. Keep the Mac design branch separate.
4. If asked to develop further, agree on the next narrow milestone, protect the existing working source, reproduce the baseline in isolation, then test and document the result.
5. Report the actual branch, installed build, test results, failures and remaining gaps separately.
