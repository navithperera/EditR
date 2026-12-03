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
ditto "$app" "$target.installing"
if [[ -d "$target" ]]; then
  old=$(/usr/bin/plutil -extract CFBundleShortVersionString raw "$target/Contents/Info.plist" 2>/dev/null || echo previous)
  rm -rf "$root/build/EditR-$old-backup.app"
  mv "$target" "$root/build/EditR-$old-backup.app"
  # Keep the backup out of Launch Services, or the Dock may show its icon for EditR.
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -u "$root/build/EditR-$old-backup.app" || true
  echo "Previous version kept at build/EditR-$old-backup.app"
fi
mv "$target.installing" "$target"
# ditto keeps the build's dates, so without this Finder and the Dock keep a cached icon.
touch "$target"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$target"
# The Dock keeps its own copy of app icons; drop it so it draws EditR's current one.
rm -f "$(getconf DARWIN_USER_CACHE_DIR)com.apple.dock.iconcache"
killall Dock 2>/dev/null || true
cmp "$app/Contents/Helpers/editr-engine" "$target/Contents/Helpers/editr-engine"
version=$(/usr/bin/plutil -extract CFBundleShortVersionString raw "$target/Contents/Info.plist")
echo "Installed EditR $version. Restart AI clients to load the new MCP helper."
