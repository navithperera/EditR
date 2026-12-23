# Developing EditR

## Layout

| Path | Contents |
| --- | --- |
| `macos/EditR/` | SwiftUI app: `App/` state, `Bridge/` engine client, `Intelligence/` Apple Intelligence organizer, `Views/` (flat), `Watcher/` |
| `rust/crates/editr-core/` | Vault storage, index, shadow Git, review queue, relocation, vault templates in `resources/` |
| `rust/crates/editr-engine/` | CLI and MCP server, Memory Atlas topology, memory organizer |
| `rust/crates/editr-channel/` | The engine's local channel to the app on Windows: named pipes open only to the signed-in user |
| `windows/` | EditR for Windows: Tauri 2 app, Svelte 5 and TypeScript in `src/` (`lib/` engine bridge, theme and state, `components/`, `screens/`, `sheets/`), Rust shell in `src-tauri/` (engine calls, settings, Mica, tray, window, and `companion/` for phones and linked computers) |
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

### Windows

Use Windows 10 or 11 (x64), Rust 1.88 or newer through rustup (MSVC toolchain), the Visual Studio C++ Build Tools, Git for Windows and Python 3. SQLite is compiled in on Windows, so there's nothing else to install for the engine. Dictation runs Parakeet on the ONNX Runtime the app downloads, so it needs nothing more to build. Work on Windows happens on `feature/windows`; [docs/windows-parity.md](docs/windows-parity.md) is the checklist.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\verify-windows.ps1
```

`verify-windows.ps1` is `make verify` for Windows: Rust tests, fmt, Clippy with warnings as errors, the SQL resource tests, a release build, and the MCP and Atlas smoke tests against a frozen copy of `editr-engine.exe`, all in a temporary support folder. Then the app: `npm ci`, `svelte-check` with warnings as errors, the Vitest tests, fmt, Clippy and tests for `windows/src-tauri`, a release build without the installer, and a check that the engine beside the app is byte for byte the one tested. The app checks need Node.js 20 or newer. CI runs it on `windows-latest`.

To include the interactive Computer Use checks and Direct stand-in tests, use an unlocked Windows test desktop. They create temporary sample windows, briefly register Ctrl+Alt+Esc and never capture the desktop. Use only the locally built fake_ai example for EDITR_TEST_DIRECT_FAKE. From the repository root, run the following in a fresh PowerShell session. Without the opt-in variable, CI runs only the noninteractive checks for this feature.

```powershell
$base = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$env:EDITR_SUPPORT_DIR = Join-Path $base 'support'
$env:EDITR_HOOKS_HOME = Join-Path $base 'home'
cargo build --manifest-path rust\Cargo.toml --locked -p editr-engine --bin editr-engine
$env:EDITR_PREVIEW_TEST_ENGINE = (Resolve-Path rust\target\debug\editr-engine.exe).Path
cargo build --manifest-path windows\src-tauri\Cargo.toml --locked --example fake_ai
$env:EDITR_TEST_DIRECT_FAKE = (Resolve-Path windows\src-tauri\target\debug\examples\fake_ai.exe).Path
cargo test --manifest-path windows\src-tauri\Cargo.toml --locked --lib computer:: -- --test-threads=1
cargo test --manifest-path windows\src-tauri\Cargo.toml --locked --lib isolated_direct_turns
```

To work on the app, run it against a throwaway support folder so it never touches your own memories:

```powershell
cd windows
npm ci
npm run engine            # copies rust\target\release\editr-engine.exe where Tauri bundles it
$env:EDITR_SUPPORT_DIR = "$env:TEMP\editr-dev\support"
$env:EDITR_HOOKS_HOME = "$env:TEMP\editr-dev\home"
npm run tauri dev
```

- With `EDITR_SUPPORT_DIR` set, the dev app runs beside an installed EditR instead of handing over to it. Don't run `scripts\verify-windows.ps1` while it's open: the script reinstalls `node_modules` under the running Vite server.

- To try chats, Reorganize and DreamR without spending real AI usage, put copies of `windows\src-tauri\target\debug\examples\fake_ai.exe` named `claude.exe`, `codex.exe` and `agy.exe` in a folder at the front of `PATH` before `npm run tauri dev` (build it with `cargo build --example fake_ai`). They answer chats, councils, reorganize and dream prompts with made-up text, and the Rust tests use them the same way. Set `EDITR_HOOKS_HOME` to a temporary folder too, so turning permission hooks on doesn't touch your real Claude Code, Codex or Antigravity settings.
- Run `powershell -ExecutionPolicy Bypass -File scripts/windows-ocr-fixture.ps1` from the root to measure Windows OCR on 500 synthetic targets. The fixture renders nine buttons per JPEG offscreen using seed 6513. Use a temporary support folder and a Windows OCR language pack. The script reports misses and wrong controls separately, and never injects input.
- From the repository root, test Windows Models with `cargo test --manifest-path windows/src-tauri/Cargo.toml --locked --lib ai::studio -- --nocapture`. In `windows`, run `npm test -- models` for the picker. Rust uses disposable files and a loopback server on an ephemeral port. For a window check, use a fixture on 127.0.0.1:1234 only if the port is free, with the temporary support and model folders above. Cancel download prompts and leave real model files alone.
- The on-device models (Phi-4-mini, the ONNX Runtime GenAI and DirectML runtime, multilingual-e5-small and Parakeet) live in `%LOCALAPPDATA%\EditR\Models`, outside any vault and support folder, so test copies share one download; `EDITR_MODELS_DIR` points elsewhere. Download them from Settings › On-Device AI, or from a terminal with `cargo run --example models -- phi` (or `runtime`, `embedder`, `whisper`) in `windows\src-tauri`. Every file's URL, size and SHA-256 is pinned in `src-tauri/src/local/download.rs` and `runtime_files.rs`; a new version means new pins. The organizer is tested with a stand-in model (`tests/organizer.rs`), so `cargo test` never needs the 3.4 GB download.
- The first time the dev app lets phones connect, Windows asks whether it may use the network; choose Allow for private networks. Tests listen on 127.0.0.1 only, so they never ask. Each support folder gets its own CNG key (named after a hash of the folder), so a test PC key never replaces the real one.
- Keep `@tauri-apps/api` and the `@tauri-apps/plugin-*` packages on the same minor version as the `tauri` and `tauri-plugin-*` crates in `src-tauri/Cargo.lock` (pinned with `~`); `tauri build` refuses a mismatch.
- Run tools through `npm run`, not `npx`, so nothing is downloaded behind your back.
- Runes live in `.svelte.ts` files. Icons are Fluent UI System Icons imported in `src/lib/icons.ts`; `npm run icons` redraws the app and tray icons from `src-tauri/icons/logo.svg`.
- The installer (`npm run tauri build`) downloads Tauri's NSIS tools the first time. Git checks files out with LF everywhere (`.gitattributes`), except `.bat`, `.cmd` and `.ps1`.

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
| Copy of the Release app with its own preferences, for trying it with sample data | `scripts/fixture-app.sh <empty folder>`, then open it with `EDITR_SUPPORT_DIR` set to a temporary folder |
| Linked Macs and AIs reading both, with one Mac (quit EditR first) | `scripts/mac-link-e2e.sh` |
| Redraw the Mac and Android icons from the logo's shapes | `swift scripts/make-icons.swift` |

Open `macos/EditR.xcodeproj` and run the EditR scheme to debug the app.

## Rules that keep the vault safe

- Test the engine against a temporary vault: set `EDITR_SUPPORT_DIR` to a temporary directory. Without it, every command syncs the owner's real vault.
- Never create `.git` or `.sqlite` files in a vault folder. Index and history live in `~/Library/Application Support/EditR/VaultData/<uuid>/` (`%APPDATA%\EditR\VaultData\<uuid>\` on Windows).
- Vault paths are `/`-separated in everything the engine stores or returns, on Windows too, so one vault and one phone protocol work on both. Note names must be valid on both systems.
- Keep read-only locking disabled for cloud-synced folders.
- `enable_menu_bar_utility` stays off by default, so closing the last window quits the app.
- `editr-engine mcp` writes only JSON-RPC to stdout. Diagnostics go to stderr.
- Swift 6 strict concurrency with zero warnings. Use native Liquid Glass styling and SF Symbols.
- Keep `macos/EditR/Views/` flat.
- Phone keys, devices and the Mac's companion identity live in Application Support (`Companion/`), never in a vault. On Windows they live in `%APPDATA%\EditR\Companion\`, and the PC's private key is a CNG key that can't be exported. Nothing a phone sends is trusted as an instruction: permission answers must carry the phone's answer-key signature.

## Android

Install JDK 17 or later (`brew install openjdk@21`) and the Android SDK command-line tools in `~/Library/Android/sdk`, with `platform-tools`, `platforms;android-37.2` and `build-tools;37.0.0`. `android/local.properties` points Gradle at the SDK and is not committed. `make verify` builds and tests the app when the SDK is present and skips it otherwise.

The phone talks only to the app's companion server (`macos/EditR/App/Companion.swift`), never to the vault. The server runs every read and write through the engine as the client `device:<id>`, so access levels and `.editrignore` apply as for MCP clients. Keep it that way: no reply built from vault files by hand. The protocol is JSON over a WebSocket; a new method needs a handler there, a call in `AppModel.kt`, and a check in `scripts/companion-e2e/PhoneClient.java` when it changes what a phone may see or do. The Windows server is `windows/src-tauri/src/companion/`; give a new method a handler there too, and a check in `windows/src-tauri/tests/companion_e2e.rs`.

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

## Gemma

`macos/Helpers/editr-gemma.swift` runs Gemma in a process of its own, built by `scripts/build-gemma.sh` in the same Xcode phase as `editr-engine`. It alone has library validation off, so keep it small, keep its sandbox, and keep the SHA-256 pins in it and in `macos/EditR/Intelligence/Gemma.swift` in step. Its prompts are the ones the model was trained on.

`EDITR_TEST_GEMMA=1 scripts/swift-regressions.sh` checks the real model through the app's code on made-up screens, in place of the normal suite. It needs macOS 27 and Gemma downloaded, and fails if Gemma chooses a wrong control. The normal suite never uses the downloaded copy.

## Computer Use regression tests

Run `CARGO_NET_OFFLINE=true GRADLE_FLAGS=--offline make verify` with the required SDKs, toolchains, Gradle wrapper and dependencies already cached. For just the Mac regression tests, use `scripts/swift-regressions.sh` after building the engine. The tests exercise cancellation, pending approvals, rapid replacements, malformed replies, action limits and target matching.

For a local visual benchmark, run `EDITR_VISUAL_CASES=500 scripts/swift-regressions.sh`. This selects the benchmark instead of the normal suite. Each image has nine synthetic controls with varying layout, appearance, font size and pixel scale. It scores the centre predicted by OCR against the requested rectangle. Set `EDITR_TEST_LOADED_FAST=1` as well to evaluate an already loaded Holo 3.1 0.8B on the same generated inputs through LM Studio on localhost. Neither benchmark posts events or captures the desktop. Report model and OCR scores separately. These measure targeting only. Application stability and complete workflows need separate testing.
