# EditR: notes for coding agents

Read `CONTRIBUTING.md` for layout, tasks and release steps.

- Before saying work is done, run `make verify`. It needs a Mac. On Linux run `scripts/verify-all.sh --portable`, and say that the Mac check is still to do. After organizer changes, also run `make eval` (Mac only).
- Run `editr-engine` only with `EDITR_SUPPORT_DIR` set to a temporary directory. Otherwise it reads and writes the owner's real memory vault.
- Never read, copy or commit the owner's memories. They live outside this repository.
- Deterministic filing rules belong in `rust/crates/editr-engine/src/organize.rs`, with a test. Model prompts belong in `macos/EditR/Intelligence/MemoryOrganizerService.swift`.
- Keep the guardrails in CONTRIBUTING.md: no `.git` or `.sqlite` in vaults, JSON-RPC only on MCP stdout, zero Swift warnings, flat `Views/`.
- `make install` replaces `/Applications/EditR.app`. Ask first if the app is running.
