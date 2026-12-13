# Developing EditR

## Layout

| Path | Contents |
| --- | --- |
| `macos/EditR/` | SwiftUI app: `App/` state, `Bridge/` engine client, `Intelligence/` Apple Intelligence organizer, `Views/` (flat), `Watcher/` |
| `rust/crates/editr-core/` | Vault storage, index, shadow Git, review queue, relocation, vault templates in `resources/` |
| `rust/crates/editr-engine/` | CLI and MCP server, Memory Atlas topology, memory organizer |
| `android/` | EditR for Android: Kotlin and Jetpack Compose, one `app` module (`net/` connection and keys, `data/` models and offline copy, `ui/` screens and the three styles) |
| `scripts/` | Build, verification, smoke tests, install, version bump, organizer evaluation, phone end-to-end test |
| `build/` | Build outputs and app backups (ignored) |

The app calls the bundled `editr-engine` helper for every vault operation. AI clients run the same helper with `editr-engine mcp`.

## Setup

Use Xcode with the macOS 26 SDK on Apple Silicon, and Rust 1.88 or newer.

```sh
make fetch
make verify
```

For macOS interface changes, follow the [design constitution and verification checklist](docs/macos-design.md).

## Everyday loop

| Task | Command |
| --- | --- |
| List tasks | `make` |
| Rust tests and SQL tests | `make test` |
| Format, then lint with warnings as errors | `make fmt`, `make lint` |
| MCP and Atlas smoke tests | `make smoke` |
| Release app build | `make app` |
| Everything, as CI and release would | `make verify` |
| Apple Intelligence organizer score | `make eval` or `make eval RUNS=5` |
| Install to /Applications | `make install` |
| Android unit tests and debug APK | `make android` |
| Install the Android app on a phone connected by USB | `make android-install` |
| Phone connection end to end, without a phone (quit EditR first) | `scripts/companion-e2e.sh` |
| Linked Macs and AIs reading both, with one Mac (quit EditR first) | `scripts/mac-link-e2e.sh` |
| Redraw the Mac and Android icons from the logo's shapes | `swift scripts/make-icons.swift` |

Open `macos/EditR.xcodeproj` and run the EditR scheme to debug the app.

## Rules that keep the vault safe

- Test the engine against a temporary vault: set `EDITR_SUPPORT_DIR` to a temporary directory. Without it, every command syncs the owner's real vault.
- Never create `.git` or `.sqlite` files in a vault folder. Index and history live in `~/Library/Application Support/EditR/VaultData/<uuid>/`.
- Keep read-only locking disabled for cloud-synced folders.
- `enable_menu_bar_utility` stays off by default, so closing the last window quits the app.
- `editr-engine mcp` writes only JSON-RPC to stdout. Diagnostics go to stderr.
- Swift 6 strict concurrency with zero warnings. Use native Liquid Glass styling and SF Symbols.
- Keep `macos/EditR/Views/` flat.
- Phone keys, devices and the Mac's companion identity live in Application Support (`Companion/`), never in a vault. Nothing a phone sends is trusted as an instruction: permission answers must carry the phone's answer-key signature.

## Android

Install JDK 17 or later (`brew install openjdk@21`) and the Android SDK command-line tools in `~/Library/Android/sdk`, with `platform-tools`, `platforms;android-37.2` and `build-tools;37.0.0`. `android/local.properties` points Gradle at the SDK and is not committed. `make verify` builds and tests the app when the SDK is present and skips it otherwise.

The phone talks only to the app's companion server (`macos/EditR/App/Companion.swift`), never to the vault. The server runs every read and write through the engine as the client `device:<id>`, so access levels and `.editrignore` apply as for MCP clients. Keep it that way: no reply built from vault files by hand. The protocol is JSON over a WebSocket; a new method needs a handler there, a call in `AppModel.kt`, and a check in `scripts/companion-e2e/PhoneClient.java` when it changes what a phone may see or do.

## Changing the organizer

Apple Intelligence decides what each fact means in `MemoryOrganizerService.swift`. The engine decides where it goes and how it is written in `rust/crates/editr-engine/src/organize.rs`. Deterministic behaviour belongs in the engine, with a test in `rust/crates/editr-engine/tests/organize.rs`.

Model output varies between runs. After changing prompts or guards, run `make eval RUNS=5`, which needs Apple Intelligence. Add a fixture under `scripts/organizer-eval/fixtures/` and a check in `score.py` for each new behaviour.

## Branches and releases

- `main` is always releasable. Work on a branch such as `feature/organize-inbox`, then open a pull request. CI runs the engine checks.
- Record user-facing changes under the top section of `CHANGELOG.md`.
- To release:

```sh
scripts/bump-version.sh 0.2.3
make verify
make install
git commit -am "Release 0.2.3"
git tag v0.2.3
git push --follow-tags
```

Restart AI clients after installing so they load the new helper.

On your own Mac, run `scripts/make-signing-identity.sh` once. It adds a self-signed "EditR Local Signing" certificate to the login keychain, and `make app` then signs EditR with it, so macOS keeps Screen Recording and Accessibility across installs. Without it, builds are ad-hoc signed and macOS asks again after each install. The certificate holds no personal details and its key stays in the keychain.

## Computer Use regression tests

Run `CARGO_NET_OFFLINE=true GRADLE_FLAGS=--offline make verify` with the required SDKs, toolchains, Gradle wrapper and dependencies already cached. For just the Mac regression tests, use `scripts/swift-regressions.sh` after building the engine. The tests exercise cancellation, pending approvals, rapid replacements, malformed replies, action limits and target matching.

For a local visual benchmark, run `EDITR_VISUAL_CASES=500 scripts/swift-regressions.sh`. This selects the benchmark instead of the normal suite. Each image has nine synthetic controls with varying layout, appearance, font size and pixel scale. It scores the centre predicted by OCR against the requested rectangle. Set `EDITR_TEST_LOADED_FAST=1` as well to evaluate an already loaded Holo Fast on the same generated inputs through LM Studio on localhost. Neither benchmark posts events or captures the desktop. Report model and OCR scores separately. These measure targeting only. Application stability and complete workflows need separate testing.
