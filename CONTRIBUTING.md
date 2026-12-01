# Developing EditR

## Layout

| Path | Contents |
| --- | --- |
| `macos/EditR/` | SwiftUI app: `App/` state, `Bridge/` engine client, `Intelligence/` Apple Intelligence organizer, `Views/` (flat), `Watcher/` |
| `rust/crates/editr-core/` | Vault storage, index, shadow Git, review queue, relocation, vault templates in `resources/` |
| `rust/crates/editr-engine/` | CLI and MCP server, Memory Atlas topology, memory organizer |
| `scripts/` | Build, verification, smoke tests, install, version bump, organizer evaluation |
| `build/` | Build outputs and app backups (ignored) |

The app calls the bundled `editr-engine` helper for every vault operation. AI clients run the same helper with `editr-engine mcp`.

## Setup

Use Xcode with the macOS 26 SDK on Apple Silicon, and Rust 1.88 or newer.

```sh
make fetch
make verify
```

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

Open `macos/EditR.xcodeproj` and run the EditR scheme to debug the app.

## Rules that keep the vault safe

- Test the engine against a temporary vault: set `EDITR_SUPPORT_DIR` to a temporary directory. Without it, every command syncs the owner's real vault.
- Never create `.git` or `.sqlite` files in a vault folder. Index and history live in `~/Library/Application Support/EditR/VaultData/<uuid>/`.
- Keep read-only locking disabled for cloud-synced folders.
- `enable_menu_bar_utility` stays off by default, so closing the last window quits the app.
- `editr-engine mcp` writes only JSON-RPC to stdout. Diagnostics go to stderr.
- Swift 6 strict concurrency with zero warnings. Use native Liquid Glass styling and SF Symbols.
- Keep `macos/EditR/Views/` flat.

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
