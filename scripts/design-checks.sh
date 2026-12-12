#!/bin/bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
work="$root/build/design"
mkdir -p "$work"
export TMPDIR="$work/"
export EDITR_SUPPORT_DIR="$work/support"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
xcrun swiftc -j 6 -swift-version 6 -warnings-as-errors -target arm64-apple-macos26.0 \
  -D EDITR_REGRESSION "$root"/macos/EditR/*/*.swift "$root/scripts/DesignChecks.swift" -o "$work/DesignChecks"
"$work/DesignChecks" "$@"
