#!/bin/bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
xcodebuild -project "$root/macos/EditR.xcodeproj" -scheme EditR -configuration Release -destination 'generic/platform=macOS' ${CARGO_NET_OFFLINE:+CARGO_NET_OFFLINE="$CARGO_NET_OFFLINE"} -derivedDataPath "$root/build/Xcode" build

# With the identity from scripts/make-signing-identity.sh, every build has the same signature, so
# macOS keeps Screen Recording and Accessibility for EditR across installs. Without it (CI, other
# Macs) the build stays ad-hoc signed, as Xcode made it. Only the app is re-signed: the helper
# needs no permissions, and verify-all.sh checks it is byte for byte the one it smoke-tested.
identity="EditR Local Signing"
app="$root/build/Xcode/Build/Products/Release/EditR.app"
if [[ ${EDITR_AD_HOC_ONLY:-0} != 1 ]] && security find-certificate -c "$identity" >/dev/null 2>&1; then
  /usr/bin/codesign --force --sign "$identity" --preserve-metadata=entitlements,flags,runtime "$app"
  echo "Signed EditR.app with $identity."
fi
