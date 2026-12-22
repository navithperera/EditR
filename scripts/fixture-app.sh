#!/bin/bash
# Copies the built Release app under its own bundle ID, so a test run keeps its preferences apart
# from the installed EditR's. EDITR_SUPPORT_DIR and HOME alone don't: macOS finds preferences by
# bundle ID and account.
#
#   scripts/fixture-app.sh <empty folder>    prints the copy's path
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
copy="$1/EditR.app"
cp -R "$root/build/Xcode/Build/Products/Release/EditR.app" "$copy"
/usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier com.editr.app.fixture" "$copy/Contents/Info.plist"
/usr/bin/codesign --force --sign - "$copy" 2>/dev/null
[ "$(defaults read "$copy/Contents/Info" CFBundleIdentifier)" = com.editr.app.fixture ]
echo "$copy"
