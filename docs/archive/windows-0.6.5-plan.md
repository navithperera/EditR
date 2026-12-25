> **Archived on 25 December 2026.** This describes a past state. For where Windows stands now, see [the parity checklist](../windows-parity.md).

# EditR for Windows — Mac 0.6.5 parity plan

**For approval.** Only this plan has changed. No implementation, builds, live sessions or Windows accuracy measurements yet.

Windows starts at `415e8ad` on `codex/windows-0.6.5` in `C:\Projects\EditR-codex`. Compare the shared base `e7b3ec7` with **`v0.6.5` (`3d4d92a`)**. The fetched Mac branch (`4af2473`) is four commits ahead. Leave its later pointer, in-memory diagnostics and Accessibility press changes out. Where releases supersede one another, use the tagged behavior. The release adds Retro and Computer Use alongside existing Windows features.

## Integration decision

**Port the six engine files by hand in their owning phases.** A branch merge would bring later behavior plus Apple builds, Android, release metadata and unrelated scripts. Even a tag merge would expose tools before their Windows handlers exist. Review the base-to-tag hunks individually and preserve both platform paths. No merge is proposed.

| Shared file under `rust/crates/editr-engine/src` | Change and integration check |
| --- | --- |
| `main.rs` | C1 adds the separate `computer` dispatch before ordinary MCP. Keep Windows CLI handling and stderr-only diagnostics. |
| `computer.rs` | C1 ports the new server, schemas, UUID check, text/JPEG responses and tests. Its tagged relay is macOS-only. Enable Windows through existing `wavr::send_open` and `editr-channel`. Preserve other targets' fallback. |
| `chats.rs` | C6 brings the compatible saved format together so the first spoken save preserves all metadata. Default absent fields, validate up to 12 members, five folder references, ten attachments per post and spoken flags. Keep Windows `platform::remove_file` on moves. Round-trip old and new files, including literal paperclip lines. Preserve inactive metadata through later phases. |
| `outline.rs` | P1 changes edit, move and rename history wording to Atlas. No storage change. |
| `wavr.rs` | P1 adapts chat and On Air errors on both transports. Preserve Windows live-pipe checks, owner checks, timeouts and unsupported-platform cfgs. |
| `mcp.rs` | P1 updates descriptions without renaming tools. P4 adds `wavr_file` with the room handler and changes `scripts/mcp-smoke.py` from 14 to 15 ordinary tools together. Computer tools stay separate. |

Both sides touched `main.rs`, `chats.rs`, `wavr.rs`, CHANGELOG, CONTRIBUTING and README. Expect the most reconciliation around WavR's platform branches and overlapping docs. The CLI and removal edits look separable. This is a diff assessment, not a trial merge. Keep Windows build instructions and release history. Use Mac design checks, Swift regressions, Android protocol and phone test changes as references. Leave Xcode, Makefile, Apple signing/install and Android releases alone. **≠** Local Mac signing preserves Apple grants. Windows needs capability checks and separate Authenticode arrangements.

## Order and working checkpoints

Each numbered row below is a separate phase with the full gate at the end of this document. Ship only usable choices. Disable unsupported tools in Rust even if a caller bypasses the UI. Keep operational state in Tauri Rust alongside `ai/hub.rs`, `room.rs`, `app.rs` and `job.rs`. Svelte displays state and sends typed requests through the existing bridge.

| Phase | What can be tried at the end | Specific check |
| --- | --- | --- |
| R1 | Switch to Retro and choose Home lists or tiles | Switch styles mid-edit and during review, then reopen |
| R2 | Pick or import fonts and use the revised workspace | Test bad fonts, keyboard navigation and layout at multiple scales |
| C1 | Approve and preview a filtered screenshot through the computer server, with input disabled | Prove excluded windows disappear and expired calls fail |
| C2 | Run Direct with a driver, grants, Stop and the event log | Exercise every denial, takeover and stale approval |
| C3 | Set up and manage LM Studio models independently | Simulate offline, missing, low-memory and concurrent requests |
| C4 | Run On-Device with Fast or Medium | Replay tagged parsing and targeting tests, measure Windows hits |
| C5 | Pair a planner and executor in Hybrid or Tandem | Inspect tool scopes, screenshot disclosure and hand-off limits |
| C6 | Use Live in chat, then start Go Live from Home | Test interruption, approval, silence and window restoration |
| C7 | Work in a supported background app | Verify focus stays put or screen borrowing is explicit |
| C8 | Run Crew with separate workers | Verify isolation, capacity limits and cancellation |
| C9 | Follow, stop or control from an authorised phone | Test signed answers, revocation and older clients |
| P1 | Use the updated Atlas, Search and chat wording | Compare full and tray List with the tag |
| P2 | Read, copy and receive formatted long replies | Check unsafe links, Unicode, code splits and turn counts |
| P3 | Reopen any chat from one list | Restore seats across restart without duplicate rooms or grants |
| P4 | Attach files and let invited AIs read them | Test limits, missing copies, room isolation and provider scope |
| P5 | Grant read-only folders and opt back in after reopen | Test path escapes, warnings, refusal and revocation |

## R1–R2 · Retro and the shared workspace (0.6.1)

Follow `Design/RETRO.md`, `Views/{Retro,Theme,Appearance,VaultHome}.swift`, `docs/macos-design.md` and `scripts/DesignChecks.swift` at the tag.

**R1.** Extend `windows/src/lib/theme.ts`, settings types and persistence, GeneralSettings, Overview, shared controls, tray and companion style payload. Give Retro its own branch before Bloom's fallback. Keep Native, Folio and Bloom. Style, System/Daylight/Midnight, Home layout (list by default) and editor choices are independent. Keep routes, editor selection, drafts, split panes, tasks, sheets and permission controls mounted. Match Collections, aligned actions, real bracketed counts, first run, sidebar and selected states.

- Use one-pixel rules, three-pixel corners and the tag's surface, on-colour, kind, link and success tokens. Daylight uses #F7F6F2, #191919 and #AD3016. Midnight uses #15151B, #F2F0E9 and #FFB642.
- Port the 21 × 18 kingfisher and notebook at integer device-pixel scales, six discrete spectrum colours, eight-tick waiting chase and writing crest. Only fill measured progress and announce the percentage. Hide decorative art from screen readers. Freeze under reduced motion or in background, stop when idle. Keep errors, editor and approvals quiet.
- Compare synthetic galleries for all four styles, Daylight lists and Midnight tiles plus reverse combinations. Check 100%, 125%, 150% and 200% DPI, narrow windows, keyboard focus, high contrast and reduced motion. Exercise real work separately from the gallery.

**R2.** Per-style system font selection, reset and validated TTF/OTF import into support/Fonts, reloaded privately in WebView2. **≠** Prefer installed Avenir Next, otherwise bundled Plus Jakarta Sans, with JetBrains Mono metadata. Keep Windows chrome, Fluent icons and Native Mica. Test fallback after a missing font and separate editor preferences. Match accent reset and readable contrast. Carry the spacing, type, progress and accessibility changes through note actions and Details, backlinks/history, Review, permissions, Dream summaries, Reorganize, imports, Council, sheets, connected devices and linked-computer loading, empty, failure and retry states. Keep Settings in the main window.

## C1–C9 · Computer Use (0.5.8–0.6.5)

Use `App/UsR{Execution,Guard,Screen,Session,Tree}.swift`, `App/HandsFree.swift`, `Intelligence/UsR{Driver,LocalDriver}.swift`, `AICommands.swift` and `Views/UsRViews.swift` as the behavior contract. The Driver decides what to do. The Executor looks and acts. Show Use This PC, Driver and Executor in chat, with independent new-chat and Go Live defaults, per-model effort and clear local/cloud disclosure. Start off for chats. End access when a chat closes. Reopened chats use current defaults and fresh grants.

### C1 · Read-only session

- Open a random per-turn `EDITR_USR_PORT` UUID on the existing same-user pipe. Bind it to the room, role and allowed tools. Relay start/status/cancel, poll every 250 ms, bound calls at 15 minutes and tear down on stop, exit or disconnect. Test missing, stale and cross-turn IDs, malformed JSON, clean stdout, timeouts and the 16,384-byte request / 3,000,000-byte reply limits including base64. No normal memory client gains desktop access.
- Put Permissions first in Settings › Computer Use. **≠** Show actual Windows Graphics Capture and UI Automation availability, consent or remediation, including denied and unsupported states. No imitation Apple switches or elevation. Ask before viewing. Start with approved window capture. For desktop views compose allowed windows with excluded regions masked, or refuse if safe filtering cannot be guaranteed. Apply filtering before preview, OCR, model, phone or approval use. Test overlapping, moving and excluded windows with synthetic markers.
- Track physical image pixels, logical units, monitor origin, DPI, bounds, process and frame generation. Invalidate on move, resize or display change. Test secondary displays and negative origins. Keep frames in memory only.

### C2 · Direct and the common guard

- Claude Code, Codex or Gemini can drive. Default to the first eligible seat and allow selection. Restrict Claude's tools and Codex's per-run MCP config. For Antigravity use its settings registration with an inert server outside token-bearing runs, preserve existing settings and test only in temporary homes. Keep other AI runs isolated. Support app listing/opening, screenshot, click variants, key chords, Unicode typing, scroll and drag via guarded foreground SendInput. Add delegated look/do when C4 is ready.
- Resolve app identity, window, UIA control and keyboard focus in Rust. Deny unknown or stale targets. Exclude EditR and its overlays, AI and permission windows, credential/security UI, password managers, sensitive Settings, secure desktops and inaccessible elevated windows. Terminals and code editors are look-only. Never type, paste or send keys into passwords or unverified fields. Enforce this for all modes, both drag endpoints, launches, shortcuts and phone requests.
- After screen consent ask per app for click/scroll or also keys/typing, once or for this chat. Serialize approvals in the top bubble with a filtered picture. Recheck identity, geometry, focus and cancellation after every wait and immediately before action. **≠ Send, Pay, Delete and equivalent committing actions always require a fresh yes**, including keyboard equivalents. Omit the Mac override. Optional skip-asking applies only to ordinary grants. A denial gives the executor a reason and never retries the denied input automatically.
- Step aside without quitting. Show current step, optional named orange pointer, four Stop display choices and an always-active global **Ctrl+Alt+Esc**. Block start if unavailable. Stop on genuine user typing or pointer takeover, distinguishing EditR input and approval interaction. Cancel queued work, model calls, worker jobs and pending approvals. Await cancellation before replacement. Restore windows and respect tray/explicit quit behavior.
- Reveal support/ComputerUse.log from Settings. Match the tag's 256 KiB truncation, fixed lifecycle, retry and inference events, time, PID, run ID, elapsed ms and working set. Never log titles, prompts, replies, text or images. Test bounds and privacy.

### C3 · Models (0.5.9–0.6.1)

Extend `ai/lmstudio.rs` and Settings › Models alongside Windows On-Device AI and Ollama. Match LocalModels and its views. Show inventory, loaded state in Add AI and each seat, refresh, load/unload, load on joining, optional startup, missing model disabled, server errors, skippable first setup, choose existing or recommended download with progress, and confirmed Recycle Bin removal limited to verified model paths. Test with fixtures and disposable files. No real downloads or removal as part of validation.

Fast is Holo 3.1 0.8B, Medium Holo 3.1 4B. Distinguish model size from 4-bit quantization. Accept custom vision models, preserve legacy Quick/Thorough and Mage choices where present. Only non-Holo Medium may use “This model reasons” and the legacy computer_use action format with its 1920 × 1080 mapping. Preserve aspect ratio for Holo. Persist effort per model, including cloud, local reasoning and crew.

Default to one LM Studio model, skip startup loads, serialize requests and disable Medium fallback. Use Windows available memory and pressure checks. Start with the Mac estimates of max(file size, 3 GiB) plus 2 GiB before cold load, refuse below 1 GiB for inference, shrink capture limits under pressure. Validate with Windows measurements before claiming equivalent behavior.

### C4 · On-Device and targeting

Run a message directly through the local executor, without a cloud driver or shell. Port the tagged parser, prompt and regression fixtures once for all planners.

- Preserve quoted punctuation, addresses and typed text. Split numbered lines, commas, periods, “then” and “and” at action boundaries. Handle polite prefixes, trailing punctuation and “Open the Notes app.” Ignore goal and constraint headings, return “Done when” for verification. Stop on ambiguous, conditional, negated or unsupported steps. Never execute the remaining chain after a failure.
- Cover click/on, double/right click, type/write/enter in a field, press, select all, copy/paste/undo, bounded waits, wait for a label, scroll down by default, up/down in a region, top/bottom and scroll until. Open or switch apps by verified identity, visit web addresses, search in the foreground browser, back/forward, refresh, new/close tab. Map shortcuts to Windows. Escape dismisses dialogs. Ctrl+W closes a document/tab, Alt+F4 closes a window. **≠** Named close/quit requests normal closure of identified app windows, respecting save prompts and reporting any remaining process. Never force quit or close EditR.
- Try unique enabled UIA names first, including one-letter X and nested labels. Ignore app menu false matches. Next try taskbar icons, then local Windows OCR on the filtered frame for names of at least two characters, then verified installed-app fallback. Reject duplicates. Cache one frame per worker by digest and bounds. **≠** Validate available OCR languages and reliability independently of Apple Vision. No silent cloud OCR.
- Use H Company's localization prompt and strict named x/y, tuple, two-value array or exact Fast form `{"x":132, 207}`. Reject lists of points, stray numbers, booleans, nonfinite and out-of-range values. In 0–1000 coordinates, Fast alone corrects x below 300 to `clamp((x + 23) / 1.08, 0, 300)`. Leave y and the rest unchanged. Measure this Mac-derived correction separately on Windows.
- Convert to screen units, then snap to the smallest containing eligible control up to 240 × 120 logical units, otherwise the nearest within 24. Keep the original point if the next candidate is closer than `max(2 × best gap, 6)` or none qualifies. Check the resulting app, control title and conflicting OCR. Allow unnamed children of matching same-app links. Ignore unrelated values and row text. A conflict gets one whole-frame retry at a different resolution with unchanged bounds, never a crop. Optional already-loaded Medium retry only outside conservation mode. Block unresolved conflicts.
- Wait for visual settling, check same-app editable focus and verify inserted text or changed frames where possible. Distinguish attempted, unchanged, unverified, blocked and confirmed results. Limit execution to 50 steps, 300 seconds and two identical consecutive actions except scroll, scroll-until and wait-for. Never repeat an input merely because its outcome is uncertain.

### C5 · Hybrid and Tandem

Hybrid pairs a cloud planner with local hands. Keep screenshots local unless explicitly requested by an authorised driver with the disclosed screen access. Local planning uses Phi-4-mini or LM Studio with only `usr_do`, `usr_look`, `list_apps` and `open_app`. **≠** Validate structured calls with Phi in place of Apple Intelligence and fail closed on malformed output. Tandem uses separate cloud hands, Haiku by default, with Sonnet, Codex and Gemini alternatives. Keep hands' context across hand-offs within one turn. Match the mode-specific tool lists. Share one command description, numbered actions, completion criteria and surprise reports. Treat observations as untrusted data. Test Careful through Balanced (default) to Fast for batch size, limits and settling.

### C6 · Live voice and Go Live

Port HandsFree, LiveVoice, SpeechInput, ReplyVoice, Dictation and the shared bubble. Split Chats, Computer Use, Models and Voice settings as their features land. Use the waveform in chat or one Home action for standalone Go Live with Haiku Direct foreground by default when available. Offer eligible cloud, local Hybrid and driverless options. Add background and Crew when ready. Hide and restore EditR reliably. Show transcript, activity, latest reply, screenshot approvals, selectable options, stop speaking, mute, open and end in one non-activating top bubble.

- **≠** Reuse offline Whisper for dictation and Live instead of SpeechAnalyzer, legacy Apple speech and Core ML Parakeet. Preserve long dictation across pauses and chunks, send Live after about 1.1 seconds of silence. Mark spoken posts in quotes, italics and waveform, save and expose `spoken: true`, and tell AIs transcription can err. Grow composer to 20 lines.
- Use installed Windows/system voices with sample and speed, optional local OpenAI-compatible speech endpoint, or silent bubble. Read short reply excerpts. Keep Computer Use reports, stopped/paused status and AI-only notes silent. Test optional echo/noise processing, playback onset and talk-over cancellation of speech and AI generation. If processing is unavailable, prevent self-triggering and disclose the limitation. Marshal permission, audio and Dream notification callbacks safely.
- Route steering to driver or executor at the next step, return undelivered words to chat, handle pause/continue/stop immediately and accept spoken option or allow/always/deny only for the current prompt. Never extend a one-time confirmation. Test silence, stale answers, denied microphone and ending during playback.

### C7–C9 · Background, Crew and phone

**C7.** Scope capture and UIA patterns to one approved app. **≠** SendInput is foreground-only. Unsupported actions such as dragging require the Borrow the screen option and an explicit foreground transition or must stop. Restore the former app and pointer unless the owner intervenes. Verify against two dummy apps with focus changes.

**C8.** Add Crew to chat and Go Live. Implement `crew_start` and `crew_wait`, named workers, counts, effort, This PC executor, cloud choices, coloured pointers and per-app isolation. Fit workers to available memory before starting. Serialize foreground work, approvals and constrained local inference. Test partial failure, queued replacements, shared stop and reports.

**C9.** Extend `companion/`, `ai/phone.rs`, Devices and `tests/companion_e2e.rs`. Default off. Follow and stop gets state/events and stop only. Control plus chat posting adds mode, pause, resume, say and answer. Only Control gets pending approval pictures. Validate current ID and answer-key signature over `editr-computer|<id>|<answer>`. Reject stale, replayed, unsigned, forged, downgraded and revoked requests. Support typed steering and phone Live spoken posts. Android owns biometric prompts, notifications, recognition and playback. Check PC identity in discovery, QR, pairing and hello, already present on Windows. Test with a simulated phone and report real-device coverage separately.

## P1–P5 · Remaining parity, lower risk first

**P1 · Atlas and wording.** Windows already has `AtlasList.svelte`. Persist the selected kind as on Mac, check All/Profile/Projects/Knowledge/Journal newest first, expandable categories, recursive counts, section opening and empty states. Compare compact tray List without category cards, start view, hint, Add Memory, link counts and selection. Combine Search & Atlas and migrate remembered panes. Match Quick Search commands, old aliases, progress, errors and no matches. Align Atlas, Dream, chat, On Air, invitations, AI import prompts and tool descriptions. Retain wire names. Remove obsolete **+** for List after testing. Retain **+** Orbit direction, GPU selection and connected-AI filing, and **≠** Windows model and speech choices.

**P2 · Messages.** Port ChatMarkdown and ChatMessageBody into Bubble and shared saved/Council views. Render headings, ordered, bullet and task lists, quotes, aligned tables, rules, emphasis, strike, inline code, safe web/mail and wiki links. Escape HTML. Preserve typed owner text except fences. Add labelled, highlighted, horizontally scrolling code with Copy, plus timestamp and context-menu Copy and Copy as Plain Text. Test hostile markup and links. In `ai/room.rs` split generated replies into at most four 16,384-byte UTF-8 posts at blank lines or balanced fences. Count once toward the six-answer chain. Bound transcript excerpts. Keep owner and external `wavr_post` at 4,096 bytes. Test multibyte limits, truncation and history budgets.

**P3 · Continuity.** Combine open and saved chats newest first in the sidebar. Closing retains the saved row. Open directly into editable history or focus the existing room. Replace the read-only/Continue flow while keeping project operations and phone compatibility. Restore members, model, effort, search, council settings and resumable per-seat sessions, falling back to recent context. Test old records, missing providers, autosave and restart.

**P4 · Attachments.** Paperclip, drop and paste files or screenshots, thumbnails, chips, remove and open, including attachment-only messages. Enforce ten per message, 20 MiB each, 50 MiB per chat. Store hash-verified copies in support/ChatFiles outside the vault. Save metadata and readable lines, show “Not on this PC” when absent. Stage only the current message in a disposable directory. Earlier history names files only. Claude gets scoped Read, Gemini an added directory, Codex images and read-only documents. Phi, LM Studio and Council get bounded text including PDF, Word, RTF and text files. Vision-capable LM Studio also gets scaled pictures. Test malformed formats and cleanup. Restrict `wavr_file` to owner attachments listed in that live room by SHA-256, return bounded text or image and mark contents untrusted. Test wrong room, offline and oversized replies.

**P5 · Folders.** Header picker, drop and removable chips, five maximum. Resolve Windows paths case-insensitively and check final targets including junctions and reparse points. Refuse drive/share roots, profile, Windows, system, AppData, key/config stores and vault exposure including ancestors. Warn before accepting likely secrets such as .env or .pem. Revalidate each turn. Limit Claude to Read/Glob/Grep, Gemini to scoped read access and Codex to read-only access. If a runner cannot enforce scope, provide a bounded listing as for local models and Council. Save references only. Reopen disabled until Let AIs Read Again. Test write refusal, symlink escapes, missing folders and removal mid-chat.

## Evidence required before advancing

1. **Isolation.** Check free space before large builds. Use a fresh temporary `EDITR_SUPPORT_DIR` and `EDITR_HOOKS_HOME` before any engine, test or dev process. Use dummy notes, a separate test desktop/account for capture and fake_ai.exe as claude.exe, codex.exe and agy.exe first on PATH for chats, Reorganize and DreamR. Verify stand-ins resolve. No owner's data or paid calls. Only installed models for real local tests. Remove only rebuildable output if essential and report it.
2. **Every phase.** Add Rust tests and Vitest under `windows/src/**/*.test.ts` for applicable logic. Run cargo test in affected crates, cargo fmt and project formatting scoped to changed work. No whole-file default Prettier. Close dev before `powershell -ExecutionPolicy Bypass -File scripts\verify-windows.ps1`. Require zero warnings through engine, SQL, Clippy, fmt, smoke, Svelte, Vitest, Tauri tests, release build and helper hash. Then run `npm run tauri dev` from windows and exercise the checkpoint in the actual window. Record checks, output on failure and anything unverified. Prove a suspected pre-existing failure by rerunning at the phase starting commit with changes stashed. Never weaken checks or advance on failure.
3. **Computer regression suite.** Port `scripts/SwiftRegressions.swift` and `docs/computer-use-validation.md` cases alongside their phases. Run 500 queued cancellations, 200 rapid replacements, 100 interruptions with two approval waiters, 1,000 malformed coordinate replies and 1,000 invalid point strings. Test guards and parser tables without desktop input.
4. **Windows hit rates.** Build a seeded nine-button Windows fixture with known physical rectangles. Vary positions, crowding, DPI, fonts, appearance and monitor. Run 500 OCR cases and replay the same 90 or more labelled Windows targets per installed Holo model with automatic fallback off. Separate UIA, OCR, raw Fast, corrected Fast, corrected plus snap, Medium and full pipeline. Count inside intended rectangle / all trials, valid replies, wrong controls, refusals, retries, horizontal error by region and median/p95 latency. Record model, context, resolution, hardware and seed. Keep misses in the denominator. Compare paired outcomes before enabling retries. Report missing models as unmeasured. Mac scores are reference only.
5. **Live matrix.** As modes land, repeat click/type/wait with exact punctuation in foreground, background and Go Live with tray on/off. Check idle close, explicit quit, stable PID through hide/approval/restore, moved windows, changed focus, stalled service, malformed response, cancellation and replacement. Before leaving Computer Use run benign one-hour then two-hour sessions. Record peak/steady working set, latencies, verified results, wrong targets and exits. Correlate log times/PIDs with Windows events. Stop at unintended input. Unexpected exit or input after cancellation blocks release.
6. **Handoff.** Update CHANGELOG and `docs/windows-parity.md` with each change, using [x] only for tested behavior, [~] for partial, **+** and **≠** as appropriate. Change CONTRIBUTING only for build/test changes. Summarise evidence and gaps, ask before committing with a reason, and ask separately before pushing. No merge, branch deletion, install or PR without express approval.

**Next decision:** approve the plan to start R1 only.
