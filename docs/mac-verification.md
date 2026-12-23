# Mac release checklist

Use the isolated fixtures in the handoff's TESTING.md. A passing component check covers only the named behaviour. Keep Android and Windows on hold through Mac acceptance.

"Seen in the app" means a Release build with its own preferences and sample data (`scripts/fixture-app.sh`), with Apple Intelligence as the only AI that replied.

| Phase | Feature | Status | Evidence or outstanding check |
| --- | --- | --- | --- |
| 1 | Slash commands, mentions, keyboard picker, snippets and variables | Implemented but awaiting verification | `/` and `@` pickers seen in the app with the keyboard. Unicode cursor, duplicates and VoiceOver outstanding |
| 1 | Claude, Codex and Gemini discovery and restrictions | Partially implemented | Fixture commands only. Codex uses labelled context, no live provider sign-in |
| 1B | Questions, multiple choices, Other, Back, Skip and routing | Implemented but awaiting verification | Card asked, answered and followed by a second card in the app; answers were still there after relaunch. Other, Back and Skip not clicked |
| 1B | Clean up and Tune in place, undo, model choice, guides, on every send | Implemented but awaiting verification | Regression checks cover undo, newer typing, recipients and failed rewrites on send. Dictation, Claude or Codex as the model, and shortening a long system card outstanding |
| 2 | Palette, global shortcuts, capture, Dock and Focus | Implemented but awaiting verification | Palette and Focus seen in the app. Occupied hotkeys, capture, Dock delivery and queue release need desktop checks |
| 3 | Saved full-text search, branch journal and closed-chat pinning | Complete and verified | Rust history fixtures cover search, exclusion, edits, branch switching and pin preservation |
| 3 | Message pins, group order, pop-outs and rewind UI | Implemented but awaiting verification | Edit and Branch, branch switching and the pop-out window seen in the app. Rewind, pins and group order outstanding |
| 4 | Per-member read, ask, automatic edits, approval cards and restore | Implemented but awaiting verification | Exercise revocation during a pending edit |
| 4 | Full access and native provider approvals | Partially implemented | Full is still limited to eligible text replacements. No unrestricted shell |
| 5 | Hand-off editing, attachment selection and continuity | Implemented but awaiting verification | Check selected files, fresh session and persistence |
| 5 | Tokens, cost and plan usage | Partially implemented | Requires provider reporting. Council totals can be incomplete |
| 6 | Easy, Standard, Hard, fallback, local models and offline | Implemented but awaiting verification | Check ranking, cancellation, offline transitions and waiting drafts |
| 6 | Extra providers | Blocked | No verified headless sandbox that disables inherited tools and hooks |
| 7 | Helper trees and live progress | Implemented but awaiting verification | Fixture streams cover Claude and new or resumed Codex turns. No live provider run |
| 7 | Council Debate, judge and disagreements | Implemented but awaiting verification | Verify budgets and failure fallback |
| 8 | Companion, signed controls, approvals, invitations and notifications | Implemented but awaiting verification | Loopback test passes (`scripts/companion-e2e.sh`). Real paired phone outstanding |
| 8 | Public endpoint and closed-app push | Blocked | Owner approval and push infrastructure unavailable |
| 9 | Jobs, triggers, project memory | Implemented but awaiting verification | Check wake coalescing, burst writes and Focus |
| 9 | Workflow recording and replay, push-to-talk, speech | Implemented but awaiting verification | Check Accessibility permission, cancellation and spoken output |
| 10 | Declarative installation, removal, prompts, workflows and jobs | Implemented but awaiting verification | Exercise Settings and stale commands |
| 10 | MCP permissions and isolation | Partially implemented | Built-in static lookup only. No external processes |
| 11 | Worktree creation, diff, cleanup and publish refusal | Complete and verified | Disposable local Git test exercises dirty and clean trees and changed origin |
| 11 | Opt-in UI, viewer, revert, preview and per-chat grants | Implemented but awaiting verification | Check disable during use and external edits |
| 11 | Embedded read-only terminal | Implemented but awaiting verification | Sandbox covered by regression checks. Not used in the app |
| 11 | Commit, push and pull request | Blocked | UI exists. Live publishing has no authorization |
| All | Native, Folio, Bloom, Retro, keyboard, VoiceOver, Reduce Motion | Implemented but awaiting verification | Chat seen in all four styles; question cards also rendered light and dark. VoiceOver and Reduce Motion outstanding |
| All | Idle CPU, memory, disk writes and responsiveness | Implemented but awaiting verification | Idle Release build: about 0.2% CPU and 132 MB over 15 seconds. Disk writes and sustained use not measured |
