#!/bin/bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
work="$root/build/design"
mkdir -p "$work"
export TMPDIR="$work/"
fixture=$(mktemp -d)
trap 'rm -rf "$fixture"' EXIT
export EDITR_SUPPORT_DIR="$fixture/support"
export EDITR_HOOKS_HOME="$fixture/home"
export CODEX_HOME="$EDITR_HOOKS_HOME/.codex"
mkdir -p "$CODEX_HOME"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
xcrun swiftc -j 6 -swift-version 6 -warnings-as-errors -target arm64-apple-macos26.0 \
  -D EDITR_REGRESSION "$root"/macos/EditR/*/*.swift "$root/scripts/DesignChecks.swift" -o "$work/DesignChecks"
HOME="$EDITR_HOOKS_HOME" CFFIXED_USER_HOME="$EDITR_HOOKS_HOME" "$work/DesignChecks" "$@"
