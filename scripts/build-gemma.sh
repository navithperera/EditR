#!/bin/bash
# Build the editr-gemma helper, which runs Gemma for Computer Use, and install it beside
# editr-engine. Xcode's script phase calls this. The environment is minimal so Xcode's own
# compiler settings don't leak in.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
source="$root/macos/Helpers"
if [[ -n "${TARGET_BUILD_DIR:-}" ]]; then
  destination="$TARGET_BUILD_DIR/$CONTENTS_FOLDER_PATH/Helpers"
else
  destination="${1:-$root/build/Helpers}"
fi
mkdir -p "$destination"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$source/editr-gemma.swift" "$work/main.swift"
env -i HOME="$HOME" PATH=/usr/bin:/bin:/usr/sbin:/sbin TMPDIR="${TMPDIR:-/tmp}" \
  DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}" \
  xcrun --sdk macosx swiftc -O -swift-version 6 -warnings-as-errors -target arm64-apple-macos26.0 "$work/main.swift" -o "$work/editr-gemma"
/usr/bin/codesign --force --options runtime --entitlements "$source/editr-gemma.entitlements" --sign - "$work/editr-gemma"
install -m 755 "$work/editr-gemma" "$destination/editr-gemma"
