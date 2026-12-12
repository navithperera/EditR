#!/bin/bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
exec xcodebuild -project "$root/macos/EditR.xcodeproj" -scheme EditR -configuration Release -destination 'generic/platform=macOS' ${CARGO_NET_OFFLINE:+CARGO_NET_OFFLINE="$CARGO_NET_OFFLINE"} -derivedDataPath "$root/build/Xcode" build
