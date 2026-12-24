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
xcrun swiftc -j "${EDITR_SWIFT_JOBS:-1}" -swift-version 6 -warnings-as-errors -target arm64-apple-macos26.0 \
  -D EDITR_REGRESSION "$root"/macos/EditR/*/*.swift "$root/scripts/SwiftRegressions.swift" "$root/scripts/AskRegressions.swift" -o "$work/tests"
# Foundation resolves the account home independently of provider-specific overrides.
HOME="$EDITR_HOOKS_HOME" CFFIXED_USER_HOME="$EDITR_HOOKS_HOME" "$work/tests" "$root/rust/target/aarch64-apple-darwin/release/editr-engine" "$work"
