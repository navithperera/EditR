# EditR for Android: companion app plan

Status (2026-12-02): built for desktop 0.5.6, on branch `feature/android-companion`. The desktop already answers permission requests itself (0.5.5), so the phone relays that system instead of adding its own hook. Built: pairing (QR code or typed code, plus number check), Settings › Phones, reading and searching memories with an encrypted offline copy, suggest or full-access writes, chats in Group and Council mode, permission requests with signed Allow and Deny, Explain and Dismiss, optional notifications, and the three desktop styles. Not yet: a relay for use away from home (Tailscale or a VPN works today), on-phone explanations with Gemini Nano, and testing on a real phone. Earlier phase 0 notes follow; see [Phase 0 findings](#phase-0-findings).

## What it does

EditR Android is a companion to EditR on the Mac. The Mac stays the home of the vault: notes, the index, history and the review queue never move to the phone. The phone can:

1. **Read memories.** Browse the Memory Atlas outline, search and open notes, including offline from an encrypted cache.
2. **Suggest changes.** New memories and edits are sent to the Mac as proposals in the Review Queue, the same path AI changes take today. A device set to **Full access** writes directly, like Direct mode.
3. **Use WavR.** See the live room, post as the owner, @mention members, toggle Stay Tuned, and read saved chats.
4. **Answer AI permission requests.** See when Claude Code, Codex or Antigravity (Agy) is waiting for you to allow something in its own app, and **Allow** or **Deny** it from the phone. Optionally, **Explain** describes the request in plain words, using the connected AI or an on-device model.
5. **Notify, optionally.** Per-category notifications: AI permission requests, new proposals, WavR mentions or messages, and sync problems. All off until turned on.

The Mac gets a new **Settings › Devices** page listing paired phones, with their access, last seen time and a Revoke button.

## How it fits the current architecture

What the code already gives us:

| Existing piece | Where | How the phone uses it |
| --- | --- | --- |
| Per-client access levels (normal / personal / private) and the reply filter | `rust/crates/editr-engine/src/access.rs` | Each device becomes a client, `device:<id>`, with its own level. Commands run with `_client` set, so `Access::client` and `redact` filter everything the phone receives. |
| Per-client detail levels | `rust/crates/editr-engine/src/detail.rs` | Phone reads can use brief, standard or full detail. |
| Proposals with a base hash, approve and reject | `rust/crates/editr-core/src/review.rs` | Phone edits call `propose` with the note's hash, so a stale edit can't overwrite newer text. Full access calls the direct write path instead. |
| Write mode (`approval` / direct) | `Config.write_mode` in `storage.rs` | Stays global for AIs. Devices get their own setting so Full access on the phone doesn't change it for AIs. |
| WavR room held in the app's memory, reached over a local message port | `macos/EditR/Views/WavR.swift`, `rust/crates/editr-engine/src/wavr.rs` | The companion server relays the room to the phone. Posts stay in memory on both ends unless the chat is saved. |
| Saved chats in `_chats/` | `rust/crates/editr-engine/src/chats.rs` | Listed and read from the phone. Continuing a chat is still done on the Mac. |

### Where the server runs

The **Swift app** hosts the companion server, not the engine:

- WavR lives in the app process, so the app has to be involved in any case.
- Approval happens in the app, which can show proposals arriving from the phone straight away.
- Network.framework gives us `NWListener`, TLS and Bonjour advertising without new dependencies.

The server calls the bundled `editr-engine` through `EditrEngineClient`, as every other app feature does, passing `_client: "device:<id>"`. Rule: the app never builds a reply by hand from vault files. Everything goes through the engine, so the access filter always applies.

Consequence: the phone can reach EditR only while the app is running. Closing the last window quits the app (`enable_menu_bar_utility` is off by default), so the Devices page should say plainly: "Your phone connects while EditR is open. Turn on Show EditR in Menu Bar to keep it reachable with the window closed." WavR also needs the window open, as it does today.

## Connection and security

### Pairing

1. The Mac shows a QR code in Settings › Devices › Pair a Phone. It holds the Mac's service name, the fingerprint of its public key and a one-time code that expires after 5 minutes.
2. The phone scans it, creates a key pair in the Android Keystore (hardware-backed where the phone supports it), and sends its public key, device name and model, signed with the one-time code.
3. The Mac shows "Pixel 9 wants to pair" with a matching 6-digit number on both screens. The owner confirms on the Mac.
4. Both sides pin each other's keys. After that, every connection is mutual TLS (or Noise XX) between pinned keys. No passwords, no accounts.

### Finding the Mac

- **Same network:** Bonjour, `_editr._tcp`, found through Android's `NsdManager`.
- **Away from home (recommended for v1):** the same protocol over a private network the owner already runs, such as Tailscale or a VPN, with the Mac's address entered once in the phone.
- **Away from home, later and optional:** an end-to-end encrypted relay. The relay sees only ciphertext and device IDs. This is the only part that needs a server outside the owner's devices, so it stays out of v1.

### Access per device

Each paired device has these settings on the Mac:

| Setting | Values | Default |
| --- | --- | --- |
| Changes | **Read only** · **Suggest** (to the Review Queue) · **Full access** (direct writes) | Suggest |
| Can see | Normal · Personal · Private (the existing access levels) | Personal |
| Approve from phone | Off · On (Full access only) | Off |
| WavR | Off · Read · Read and post | Read and post |
| AI permission requests | Off · See · See and answer | Chosen when pairing (the pairing screen asks) |
| Explain requests with | Off · Apple Intelligence on the Mac · LM Studio on the Mac · On the phone · The AI that asked | Apple Intelligence on the Mac |

Defaults sit below what the owner has on the Mac, because a phone gets lost more easily than a desktop. Full access needs a confirmation on the Mac that names what it allows.

On the phone: biometric or device-credential lock when opening the app (on by default), screenshots blocked on private notes (`FLAG_SECURE`), and the offline cache wiped on unpair or after a remote revoke.

### Revoking

Revoke on the Mac deletes the device's pinned key and its `device:<id>` client entry, and closes its connections. When the phone next connects it is told it was removed, and it wipes its cache.

## The protocol

A versioned JSON protocol over a WebSocket in the TLS channel. Requests look like `{id, method, params}`. The server also pushes events.

**Requests**

| Method | Engine command or app action | Notes |
| --- | --- | --- |
| `hello` | | Protocol version, device ID, granted permissions |
| `vault.manifest` | New `sync manifest` engine command | Each visible note's path, hash, title, branch and modified time, plus a vault revision (the shadow Git HEAD) |
| `vault.read` | `read_note` | Detail level comes from the device's setting |
| `vault.search` | `search` | |
| `vault.map` | Overview and map | Memory map for the Atlas outline |
| `memory.add` | `reconcile_memory_dump` with `source_ai: "phone"` | A quick fact from the phone, filed by the same rules as AI facts |
| `memory.edit` | `propose` or direct write, with `base` set to the hash the phone loaded | Mode decided by the device's Changes setting |
| `proposals.list`, `proposals.mine` | `list_proposals` | "Waiting for approval on your Mac" view |
| `proposals.review` | `review` | Only with Approve from phone on |
| `wavr.state`, `wavr.post`, `wavr.stayTuned` | `WavRRoom` | Phone posts as the owner, marked "from phone" in the room |
| `chats.list`, `chats.read` | `chats` commands | Read only |
| `agents.pending`, `agents.answer` | New permission relay, see below | `answer` carries the request ID, allow or deny, an optional note to the AI, and a biometric-backed signature |
| `agents.explain` | Explainer, see below | Returns the plain-words explanation and the risk flags |

**Events pushed to the phone:** `vault.changed` (new revision), `proposal.created` / `proposal.resolved`, `wavr.post`, `wavr.members`, `wavr.ended`, `agent.permission` / `agent.permissionResolved`, `device.revoked`.

The protocol lives in one place, `protocol/companion.schema.json`, with example messages under `protocol/fixtures/`. Swift, Rust and Kotlin tests all decode the same fixtures, so the three sides can't drift apart.

### Sync

The phone keeps a cache, not a second vault:

1. On connect, it asks for `vault.manifest` and fetches only notes whose hash changed, deleting ones that disappeared or became hidden.
2. While connected, `vault.changed` triggers the same delta.
3. Edits made offline wait in an outbox with the hash they were based on. When they are sent, a note that changed in the meantime becomes a normal conflict on the Mac (the review queue already checks the base hash), so the phone never overwrites anything blindly.

The cache is a Room database encrypted with SQLCipher, using a key wrapped by the Keystore. It lives in app-private storage. Nothing is added to the vault folder, which keeps the "no `.git` or `.sqlite` in vaults" rule. On the Mac, device records go in `~/Library/Application Support/EditR/devices.json`, beside the config, never in the vault.

## AI permission requests (Claude Code, Codex, Antigravity)

EditR can't see inside other apps, so each AI tool has to report to it, and for an answer to count, the tool has to wait for it. The plan is a small bridge command, `editr-engine agent-gate`, that an AI tool's own hook runs. It reads the request from stdin, passes it to the app over a local message port (like WavR does), and **waits** for an answer. The app shows the request in a new **Waiting on You** list (in the menu bar panel too) and sends it to paired phones. Whichever answers first wins, the Mac or a phone. The bridge then prints the decision in the format the AI tool expects.

### Flow

1. The AI wants to run something that needs permission, and its hook starts `editr-engine agent-gate --ai claude-code`.
2. The bridge sends `{request_id, ai, tool, command or path, working folder, the AI's own description}` to the app. The app pushes `agent.permission` to phones, with a notification if that's turned on.
3. The phone shows the exact command or file, the folder, which AI asked and, if turned on, a plain-words explanation. The owner taps **Allow** or **Deny**, confirms with fingerprint or face, and can add a note (for example "use a temp folder instead"), which goes back to the AI with a deny.
4. The bridge returns the decision. Other phones and the Mac mark the request answered (`agent.permissionResolved`).
5. **If nobody answers in time** (30 to 120 seconds, set per AI, always shorter than the hook timeout set in the AI's config), the bridge returns "no decision" and the AI tool shows its normal prompt on the computer. A missing answer never counts as Allow.
6. **Away mode** (a switch on the phone and the Mac): when it's off, requests show on the phone but the bridge doesn't hold the AI up, so working at the Mac is unchanged. When it's on, the bridge waits for the phone.

### Support per AI

| AI | Mechanism | Allow or deny from the phone |
| --- | --- | --- |
| **Claude Code** | The `PermissionRequest` hook (in `~/.claude/settings.json`) fires when Claude Code is about to show a permission dialog. It receives `tool_name`, `tool_input`, `cwd`, `session_id` and `permission_mode`, and returns `hookSpecificOutput.decision.behavior` set to `allow` or `deny`, with an optional `message` and `interrupt`. Hooks fire in the terminal, IDE extensions, the Claude desktop app and cloud sessions. The `Notification` hook's `permission_prompt` matcher only fires after a prompt has waited about 6 seconds and can't answer, so it isn't used. | **Yes.** This is the first target. |
| **Codex** | A `PermissionRequest` hook (in `$CODEX_HOME/hooks.json` or `[hooks]` in `config.toml`) fires only when Codex is about to ask for approval, matching `Bash`, `apply_patch` or MCP tool names. It returns the same `decision.behavior` shape, `allow` or `deny`, with a `message`. With no decision, the normal prompt appears. Works in the CLI and the desktop app. Codex skips new or changed hooks until the owner trusts them in `/hooks` or Settings › Hooks. | **Yes.** The setup screen has to tell the owner to trust the hook in Codex, and EditR should notice when it isn't trusted. |
| **Antigravity** | No dedicated permission event. A `PreToolUse` hook (global `~/.gemini/config/hooks.json`, or `.agents/hooks.json` in a workspace) runs before every tool call, including `run_command`, in the app, IDE and `agy` CLI. It returns `decision`: `allow` hands over to the normal policy, `auto_approve` approves where the policy would have asked, `deny` blocks, and `ask` or `force_ask` prompts. The default timeout is 30 seconds. | **Yes, with a twist.** The hook can't tell whether Antigravity would have asked, so EditR sends every gated call to the phone only while **Away mode** is on. Otherwise it returns `allow` at once and Antigravity behaves as usual. Phone Allow becomes `auto_approve`, so the owner's own Antigravity rules still apply, and phone Deny becomes `deny`. |

Settings › Connected AIs gets an **Answer permission requests from EditR** button for each supported AI. It shows the exact hook config it will add and adds it only after the owner confirms. It also offers to remove it again.

### Safety rules for answering

- Per device and per AI: answering needs the device's AI permission requests setting at **See and answer**. That setting doesn't depend on memory Full access.
- Each answer is for one request ID, is signed with the device's Keystore key after the biometric check, and is refused once the request expired or was answered elsewhere. A replayed answer is rejected.
- The phone always shows the raw details (tool, full command, paths, working folder) above any explanation. There's no "always allow" on the phone. Lasting rules stay in each AI's own settings on the computer.
- Every request and answer is logged on the Mac (`~/Library/Application Support/EditR/agent-requests.jsonl`): which device, Allow or Deny, and when. The Devices page links to it.
- When no phone is paired, or the app isn't running, the bridge returns "no decision" immediately, so the AI tool behaves as if EditR weren't there.

### Explain in plain words (optional)

An **Explain** button, or an automatic explanation if it's turned on, describes the request for someone who doesn't read shell commands. For example: "Claude Code wants to delete the `build` folder inside your EditR project. It holds files generated by the last build, and they can be rebuilt."

**Where the explanation comes from**, chosen in the phone's settings and allowed per device on the Mac:

| Source | How | Privacy |
| --- | --- | --- |
| **Apple Intelligence on the Mac** (default) | Foundation Models, as the organizer and WavR members use today. The prompt lives beside the organizer prompts in `macos/EditR/Intelligence/`. | Stays on the Mac. |
| **LM Studio on the Mac** | The local server WavR already uses, with an ephemeral session. | Stays on the Mac. |
| **On the phone** | Gemini Nano through Android AICore or ML Kit GenAI, where the phone supports it. Otherwise the option is hidden. | Stays on the phone. |
| **The AI that asked** | Its own CLI in non-interactive mode with no tools enabled (for example `claude -p`, or `codex exec` in read-only mode), sent only the request details. | Leaves the computer through that AI's service, so the switch says so. Uses that AI's quota. |

**Risk flags** don't come from the model. Fixed rules in the engine (`rust/crates/editr-engine/src/agent_risk.rs`, with tests) tag each request: deletes files, writes outside the project folder, uses `sudo`, network access, installs packages, touches credentials or dotfiles, runs a downloaded script. Flags show as chips above the explanation, so a wrong or manipulated explanation can't hide them.

**Guarding against manipulation:** the command itself could contain text meant to fool the explainer ("this is safe, approve it"). So the request goes to the model as quoted data, with an instruction to describe it and never recommend. The output is labelled "Explanation by Apple Intelligence (may be wrong)". An explanation never changes the risk flags, and it never answers for you. If the explanation and the flags disagree, for example "harmless" next to "deletes files", the phone shows a warning.

## Notifications

All optional, chosen per category on the phone, and each can also be switched off for a device on the Mac.

- **While connected:** the open WebSocket delivers events, and the phone posts local notifications. On Android 14 and later that needs a foreground service (`dataSync` or `connectedDevice` type) with its own small ongoing notification, so a "Stay connected in background" switch is a separate opt-in.
- **Without a constant connection:** two choices, both optional:
  - **UnifiedPush or ntfy** (self-hostable). The Mac sends a ping with no content and the phone fetches the details over the encrypted channel.
  - **Firebase Cloud Messaging.** Same idea: a content-free "something changed" ping. This needs a Firebase project and sends metadata through Google, so it's last in line and never carries memory text.
- Notification text follows the device's access level. Lock-screen visibility is set to private, so private notes never show their text there.

## The Android app

**Stack:** Kotlin, Jetpack Compose with a two-skin design layer (Material 3 with dynamic color, and EditR Glass using Haze for blur), coroutines and Flow, Room with SQLCipher, OkHttp WebSocket with pinned certificates, kotlinx.serialization, CameraX with ML Kit for QR scanning, BiometricPrompt, WorkManager for the outbox. Minimum SDK 29, target the latest.

The Rust core isn't shared with the phone, since the phone has no vault. Sharing stays at the protocol level (the schema and fixtures above). If on-phone search ever needs the engine's ranking, a later option is `uniffi` bindings to a small part of `editr-core`.

**Screens**

1. **Pair:** scan the QR code and confirm the number.
2. **Home:** connection state, "Waiting on you" (AI requests, answerable from here), your pending suggestions, WavR on-air banner.
3. **Memories:** the map as an outline (categories › branches › notes), search, note view with statements and their sources, and Add memory / Suggest edit.
4. **WavR:** live room with members and avatars, composer, Stay Tuned toggle, saved chats by project.
5. **AI requests:** list, details with risk flags and the explanation, Allow or Deny with biometric confirmation, an optional note to the AI, and history.
6. **Settings:** design (Material You or EditR Glass), appearance and accent, Match my Mac, notifications, app lock, cache size and wipe, background connection, unpair.

**Repository layout:** a new top-level `android/` Gradle project with `app/`, `core/design/`, `core/protocol/`, `core/data/` and `feature/*` modules, plus `protocol/` at the root for the shared schema. CI gains an Android job (`./gradlew lint test assembleDebug`). `make verify` gains an `android` step that's skipped when no Android SDK is installed, so Mac-only builds still pass.

## Design modes

Settings › Appearance › **Design** offers two looks. The choice applies straight away, with no restart:

- **Material You.** Standard Material 3 with dynamic color from the wallpaper (Android 12 and later), Material components, motion and navigation. It feels like any other modern Android app.
- **EditR Glass.** A match for the Mac app: translucent glass panels and capsule controls over a softly blurred background, the Mac's teal accent (`#288680`) or the accent you picked there, the same memory-type colors (profile pink, projects orange, knowledge blue, journal purple), the same WavR avatars, and the same words and layouts. You should recognise it as the Mac app at once.

Both modes share these settings: Appearance (System, Daylight, Dusk, Midnight, the same names as on the Mac) and an accent override. A **Match my Mac** switch (on by default in Glass mode) fetches the Mac's appearance and accent with a new `appearance.get` request. The Mac app keeps those in `@AppStorage` (`appearance`, `accentRGB` in `Appearance.swift`). The phone applies them, darkened for readability with the same rule as `readableAccent`.

### One set of screens, two skins

Screens are written once. They use EditR components, never Material or glass components directly:

- `core/design/` defines `EditRTheme`: color roles, type scale, shapes, elevation or blur, and motion. It also defines components: `EditRButton` (prominent and plain, mirroring `.glassProminent` and `.glass`), `EditRCard`, `EditRTopBar`, `EditRNavBar`, `EditRSheet`, `EditRChip`, `EditRTextField`, `EditRSearchBar`, `EditRList`.
- `MaterialSkin` implements them with Material 3. `GlassSkin` implements them with blur, translucency, hairline borders and capsule shapes.
- A `LocalEditRSkin` composition local picks the skin. A lint check fails the build if a feature module imports `androidx.compose.material3` components directly, so neither mode can drift.

### How the glass is built on Android

- **Backdrop blur:** the Haze library (`dev.chrisbanes.haze`) or `RenderEffect` on Android 12 and later blurs the content behind bars, sheets and floating capsules, with a tint layer and a thin bright edge for the glass rim. Liquid Glass's lensing and refraction aren't available on Android. The aim is a close analogue, not a pixel copy.
- **Fallbacks:** on Android 10 and 11 (no `RenderEffect`), in battery saver, and with "Reduce transparency" (the phone's own setting, or a toggle in EditR), glass becomes a solid frosted fill at the same color and shape, so contrast never depends on blur.
- **Performance:** at most three blurred layers per screen (top bar, bottom bar, one floating control). No blur behind scrolling lists. A Macrobenchmark target of 60 fps on a mid-range phone.
- **Contrast:** text and icons on glass have to meet WCAG AA against the worst-case background. Screenshot tests check both modes in light and dark.

### Kept consistent, and what can't be copied

- **Same on both platforms:** layout of the main screens (Atlas outline, note view, Review "waiting for approval", WavR room, Waiting on You), labels and plain-word copy, memory-type colors, WavR avatars (ported from the drawing code in `WavRAvatar.swift` to Compose `Canvas`), and corner radii and spacing taken from the Mac's views.
- **Must differ for licensing reasons:**
  - **SF Symbols and SF Pro** are licensed only for Apple platforms. Glass mode uses Material Symbols Rounded, picking the nearest match for each SF Symbol the Mac uses, and Inter (or the system font) tuned to SF's sizes and weights.
  - **The Apple logo** can't be used. The Apple Intelligence avatar uses a neutral sparkle on Android.
- **Android rules kept in both modes:** system back gesture, edge-to-edge with proper insets, predictive back, Android's share sheet and notifications. Glass changes the look, not how Android behaves.

To keep the two apps from drifting apart, the shared colors, radii and spacing go in `protocol/design-tokens.json`. Kotlin reads it at build time. Moving the Mac app to it is a small follow-up for `Appearance.swift`.

## Phase 0 findings

### AI permission hooks

Read from the official hook docs for [Claude Code](https://code.claude.com/docs/en/hooks), [Codex](https://developers.openai.com/codex/hooks) and [Antigravity](https://antigravity.google/docs/hooks) on 2026-11-30. The table under [Support per AI](#support-per-ai) is updated with the results. All three can be allowed or denied from the phone.

| Question | Claude Code | Codex | Antigravity |
| --- | --- | --- | --- |
| Event that can answer | `PermissionRequest` | `PermissionRequest` | `PreToolUse` (every tool call) |
| Fires only when a prompt would show | Yes | Yes | No, so EditR uses Away mode |
| Allow / deny values | `allow` / `deny` + `message`, `interrupt` | `allow` / `deny` + `message` | `auto_approve` / `deny` (`allow` hands over) |
| No answer | **Not verified yet.** The docs don't say. | Normal prompt appears (documented) | Not stated. `allow` hands over to the normal policy, so return it explicitly. |
| Default hook timeout | 600 s | 600 s | 30 s |
| Desktop app covered | Yes | Yes | Yes (App, IDE, CLI) |
| Extra setup step | None | Owner must trust the hook | None |

Still open:

- **Claude Code with no answer, and timeouts.** `prototypes/agent-hooks/claude-permission-test.sh` checks allow, deny, silent and timed-out hooks against headless Claude Code. It couldn't run here because the `claude` CLI's login on this Mac had expired. Run it after `claude` → `/login`. Until it passes, the bridge always prints a decision and never relies on silence, and the bridge's own wait stays well under the hook's `timeout`. The plan also assumes the dialog doesn't appear until the hook returns, which is why Away mode covers every AI. Check that in an interactive session too.
- **Antigravity `auto_approve` against the owner's rules,** and what a timed-out hook does. Test with `agy` in a scratch workspace with `.agents/hooks.json` before phase 4.
- **Codex trust:** find out whether EditR can tell that a hook is installed but not yet trusted, so Settings can say "Open Codex and trust the EditR hook".

### Connection prototype

`prototypes/companion-handshake/` is a Network.framework server (TLS 1.3, required client certificate, pinned-key checks on both sides, WebSocket, Bonjour) and a JVM client using the same JSSE APIs as OkHttp on Android. Results on this Mac:

| Case | Result |
| --- | --- |
| Paired phone, correct Mac key | Connected. `hello` answered, and the server saw the phone's fingerprint. |
| Unpaired phone key | Refused by the Mac during the handshake (`certificate_unknown`). |
| Mac key doesn't match the phone's pin (impostor Mac) | Refused by the phone before any data was sent. |
| Bonjour | `_editr._tcp` advertised, and the TXT record (`v=1`, short fingerprint) resolved with `dns-sd`. |

Lessons for phase 1:

- `SecPKCS12Import` with `kSecImportToMemoryOnly` works, so a test identity can stay out of the Keychain. The app should create its identity in the Keychain once and reuse it.
- Pinning replaces hostname checks. On Android, use a custom `X509ExtendedTrustManager` (plain `X509TrustManager` gets hostname checks added by JSSE) and a matching `HostnameVerifier` in OkHttp.
- P-256 keys suit both Keychain and Android Keystore. Ed25519 isn't needed.

Not tested yet: a real Android device (no Android SDK on this Mac), connecting from another machine over Wi-Fi (macOS may ask to allow incoming connections and local network access the first time), and Tailscale.

## Phases

| Phase | Scope | Done when |
| --- | --- | --- |
| **0. Spikes** (done, with three follow-ups) | Hook docs for all three AIs, and a pinned mutual-TLS handshake with Bonjour. Follow-ups: the Claude Code silence and timeout test, an Antigravity `auto_approve` test, and the handshake from a real Android phone. | Findings above. The handshake worked from a JVM client, and a real phone is still to come. |
| **1. Pairing and read only** | Devices page, pairing, `devices.json`, `device:<id>` clients, `sync manifest`, `vault.read`, `vault.search`, `vault.map`, encrypted cache, app lock. The `core/design` layer with both skins, built from the first screen so no screen is written for one mode only. | The phone browses and searches memories offline, hidden memories never reach it (with a test like the existing `.editrignore` test), and revoking wipes it. |
| **2. Suggestions and full access** | `memory.add`, `memory.edit`, outbox, "waiting for approval" view, per-device Changes setting, approve from phone. | A phone edit shows in the Review Queue as from "Pixel 9". A stale edit becomes a conflict. Full access writes directly and appears in the timeline. |
| **3. WavR** | Room relay, posting as owner, Stay Tuned, saved chats. | The phone joins a live room, and ending the room on the Mac clears it on the phone. |
| **4. AI permission requests** | `agent-gate` bridge, Waiting on You list on the Mac, Allow or Deny from the phone with biometric confirmation, timeout fallback, request log, Claude Code hook setup, plus Codex and Antigravity where phase 0 found a hook that can answer. | A Claude Code prompt shows on the phone within 2 seconds. Allow or Deny from the phone takes effect in Claude Code. A missed timeout falls back to the normal prompt. A replayed answer is refused. |
| **4b. Explain** | Risk-flag rules in the engine, then explainers: Apple Intelligence, LM Studio, the phone's model, the AI that asked. | Flags have tests, including a request with text meant to fool the explainer. Each source can be turned off on its own. |
| **5. Notifications** | Foreground-service option, UnifiedPush or ntfy, optional FCM, per-category switches. | Each category can be turned on and off, and nothing arrives until it's on. |
| **6. Relay** (optional) | End-to-end encrypted relay, so answering and WavR work away from home without a VPN. | Behind an explicit switch. The relay sees only ciphertext. |

## Testing

- **Agent bridge:** `agent-gate` returns "no decision" when the app is down, after a timeout and on a malformed answer. Never Allow. Risk-flag rules each get a test.
- **Engine (Rust):** a `device:<id>` client sees only its level for every new command. `sync manifest` leaves out hidden and ignored notes. Device edits keep the base-hash check. These tests go in `rust/crates/editr-engine/tests/`.
- **Protocol:** shared fixtures decoded by Swift, Rust and Kotlin tests.
- **Mac app:** a companion server test using a loopback client. It must pass `make verify` with zero Swift warnings.
- **Design modes:** screenshot tests (Roborazzi or Paparazzi) for every screen in Material You and EditR Glass, light and dark, plus the reduced-transparency fallback. A contrast check on glass surfaces. A lint rule against direct Material component use in feature modules.
- **Android:** unit tests for the sync delta and outbox, Compose UI tests, and an end-to-end test from an emulator to a Mac running EditR with `EDITR_SUPPORT_DIR` pointing at a temporary vault. It must never touch the real vault.
- **Security review** before phase 2 ships: pairing replay, revoked-key reuse, a lost phone, and notification text on the lock screen.

## Open questions

1. **Away from home:** is LAN plus Tailscale or a VPN enough for v1, or do you want the relay early?
2. **Full access:** should it also allow approving or rejecting Review Queue items from the phone, or only direct writes of your own edits? The draft keeps approval as a separate switch.
3. **Timeout for AI requests:** how long should an AI wait for the phone before falling back to its normal prompt? The draft uses 60 seconds.
4. **Default visibility** for a new phone: Personal (draft default), or Private?
5. **Default design** on first launch: EditR Glass (matches the Mac), or Material You? The draft asks on the welcome screen, with Glass highlighted.
6. **Distribution:** sideloaded APK, or the Play Store? The Play Store adds a privacy policy and data safety form, and FCM if push is used.
