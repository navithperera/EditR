#!/bin/bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export EDITR_SUPPORT_DIR="$work/support"
export EDITR_HOOKS_HOME="$work/fixture-home"
export CODEX_HOME="$EDITR_HOOKS_HOME/.codex"
mkdir -p "$CODEX_HOME"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
# Never this Mac's own copy of Gemma, unless EDITR_TEST_GEMMA=1 asks for the real model.
[[ -n "${EDITR_TEST_GEMMA:-}" ]] || export EDITR_LITERT_DIR="$work/litert"
"$root/scripts/build-gemma.sh" "$work" 2>/dev/null
export EDITR_GEMMA_HELPER="$work/editr-gemma"
xcrun swiftc -j "${EDITR_SWIFT_JOBS:-1}" -swift-version 6 -warnings-as-errors -target arm64-apple-macos26.0 \
  -D EDITR_REGRESSION "$root"/macos/EditR/*/*.swift "$root/scripts/SwiftRegressions.swift" "$root/scripts/AskRegressions.swift" -o "$work/tests"
if [[ -n "${EDITR_TEST_GEMMA:-}" ]]; then
  # The real model, in the real home folder. This check reads and writes nothing else there.
  "$work/tests" "$root/rust/target/aarch64-apple-darwin/release/editr-engine" "$work"
  exit
fi
# Foundation resolves the account home independently of provider-specific overrides.
HOME="$EDITR_HOOKS_HOME" CFFIXED_USER_HOME="$EDITR_HOOKS_HOME" "$work/tests" "$root/rust/target/aarch64-apple-darwin/release/editr-engine" "$work"
