#!/bin/bash
# Install the verified Release build to /Applications/EditR.app.
# Swaps bundles by rename so AI clients' running MCP helpers keep working until they restart,
# and keeps the previous version in build/ as a backup.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
app="$root/build/Xcode/Build/Products/Release/EditR.app"
target=/Applications/EditR.app
test -d "$app" || { echo "Build first: make app" >&2; exit 1; }
if pgrep -f "$target/Contents/MacOS/EditR" >/dev/null; then
  echo "Quit EditR before installing." >&2
  exit 1
fi
/usr/bin/codesign --verify --deep --strict "$app"
# A unique staging directory avoids merging with an interrupted install.
stage=$(mktemp -d "$target.installing.XXXXXX")
ditto "$app" "$stage/EditR.app"
/usr/bin/codesign --verify --deep --strict "$stage/EditR.app"
cmp "$app/Contents/MacOS/EditR" "$stage/EditR.app/Contents/MacOS/EditR"
cmp "$app/Contents/Helpers/editr-engine" "$stage/EditR.app/Contents/Helpers/editr-engine"
backup=""
if [[ -d "$target" ]]; then
  old=$(/usr/bin/plutil -extract CFBundleShortVersionString raw "$target/Contents/Info.plist" 2>/dev/null || echo previous)
  backup="$root/build/EditR-$old-backup.app"
  if [[ -e "$backup" || -L "$backup" ]]; then
    backup="$(mktemp -d "$root/build/EditR-$old-backup.XXXXXX")/EditR.app"
  fi
  mv "$target" "$backup"
  echo "Previous version kept at $backup"
fi
if ! mv "$stage/EditR.app" "$target"; then
  if [[ -n "$backup" && ! -e "$target" ]]; then mv "$backup" "$target"; fi
  exit 1
fi
rmdir "$stage"
version=$(/usr/bin/plutil -extract CFBundleShortVersionString raw "$target/Contents/Info.plist")
echo "Installed EditR $version. Restart AI clients to load the new MCP helper."
